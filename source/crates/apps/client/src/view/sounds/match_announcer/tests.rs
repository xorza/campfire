use std::num::NonZeroU32;
use std::sync::Arc;

use campfire_actions::{PublicTimer, PublicTimers, SlotTime};
use campfire_client_files::{Announcement, ClientFile, EffectsFile};
use campfire_common::PlayerSlot;
use campfire_names::TagNames;
use campfire_sim::StableId;
use campfire_values::{DeathKind, NameId, Names};

use super::*;
use crate::test_app;
use crate::view::drawing::DrawingOf;

#[test]
fn the_announcer_tells_the_highest_of_its_due_in_the_players_voice_once_a_tick() {
    // A speech of low power, a base's attack, and two voices of a launch.
    let effects = r#"
        step_s = 0.03125
        cap = 100

        [lists.all]
        sounds = ["lowpower", "base", "launch_a", "launch_b"]

        [sounds.lowpower]
        files = ["client/speech/lowpower.wav"]
        volume = 1.0
        class = "speech"
        heard_by = "everyone"

        [sounds.base]
        files = ["client/sounds/base.wav"]
        volume = 1.0
        range = { full = 10.0, silent = 20.0 }
        heard_by = "everyone"

        [sounds.launch_a]
        files = ["client/speech/launch_a.wav"]
        volume = 1.0
        class = "speech"
        heard_by = "everyone"

        [sounds.launch_b]
        files = ["client/speech/launch_b.wav"]
        volume = 1.0
        class = "speech"
        heard_by = "everyone"
    "#;
    let book = EffectBook::new(&EffectsFile::decode(effects.as_bytes()).unwrap());
    let mut tags = TagNames::default();
    let [victory, infantry] = ["victory", "infantry"].map(|tag| tags.names_mut().add(tag));
    let mut actions = Names::<ActionId>::default();
    let nuke = actions.add((PackageIndex::MODE, "power_nuke"));
    let mut names = MatchNames::default();
    names.set_tags(tags);
    names.set_table(Arc::new(actions));
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let voice = |value: &str, sounds: &[&str]| {
        BTreeMap::from([(
            name(value),
            sounds.iter().map(|&sound| name(sound)).collect(),
        )])
    };
    let told = |when, priority, voices| Announcement {
        when,
        priority: NonZeroU32::new(priority).unwrap(),
        pause_ms: 1000,
        expiry_ms: Some(100),
        voices,
    };
    // Low power of priority 2, a base's attack of 7, an infantry's loss of 1 in China's voice
    // alone, and an enemy's launch of 5; each quiet 1 s after it is told, 20 ticks at 20 a
    // second, and dropped after 100 ms, 2 ticks.
    let announcer = Announcer {
        choice: name("faction"),
        announcements: vec![
            told(AnnounceWhen::PowerShort, 2, voice("usa", &["lowpower"])),
            told(
                AnnounceWhen::Attacked {
                    tags: vec![name("victory")],
                },
                7,
                voice("usa", &["base"]),
            ),
            told(
                AnnounceWhen::Lost {
                    tags: vec![name("infantry")],
                },
                1,
                voice("china", &["base"]),
            ),
            told(
                AnnounceWhen::TimerUsed {
                    actions: vec![name("power_nuke")],
                    whose: Whose::Enemy,
                },
                5,
                voice("usa", &["launch_a", "launch_b"]),
            ),
        ],
    };
    let mut announcer = MatchAnnouncer::of(&announcer, &book, &names);
    assert_eq!(announcer.choice(), &name("faction"));
    assert!(!announcer.is_voiced());
    announcer.voice(name("usa"));
    assert!(announcer.is_voiced());
    let rate = MatchRate::new(NonZeroU32::new(20).unwrap());
    let mut dice = ViewDice::new(7);
    let sound = |name: &str| book.sound_id(&DeclaredName::new(name).unwrap());
    let mut hear = |announcer: &mut MatchAnnouncer, now, short, timers: &[PlayerTimers<'_>]| {
        let frame = AnnounceFrame {
            now: Tick::new(now),
            rate,
            short,
            speaks: true,
            speaking: false,
            timers: timers.iter().copied(),
        };
        announcer.hear(frame, &mut dice)
    };
    // An attack on a victory's building and low power at once: the attack first, flat
    // though its sound is of a place.
    announcer.attacked(TagSet::NONE.with(victory));
    assert_eq!(hear(&mut announcer, 1, true, &[]), sound("base"));
    // A second frame of the tick steps not; the tick after, the attack speaking, nothing is
    // told, and at tick 3 low power, due since tick 1, is dropped, its 2 ticks up.
    assert_eq!(hear(&mut announcer, 1, true, &[]), None);
    let speaking = AnnounceFrame {
        now: Tick::new(2),
        rate,
        short: true,
        speaks: true,
        speaking: true,
        timers: [].into_iter(),
    };
    assert_eq!(announcer.hear(speaking, &mut ViewDice::new(0)), None);
    assert_eq!(hear(&mut announcer, 3, true, &[]), None);
    // Due again at tick 4, it is told; at 23, quiet still, it is not, and at 24 it is again.
    assert_eq!(hear(&mut announcer, 4, true, &[]), sound("lowpower"));
    assert_eq!(hear(&mut announcer, 23, true, &[]), None);
    assert_eq!(hear(&mut announcer, 24, true, &[]), sound("lowpower"));
    // One that may not speak tells nothing and forgets what was due: the attack is not told once
    // it may.
    announcer.attacked(TagSet::NONE.with(victory));
    let silenced = AnnounceFrame {
        now: Tick::new(25),
        rate,
        short: false,
        speaks: false,
        speaking: false,
        timers: [].into_iter(),
    };
    assert_eq!(announcer.hear(silenced, &mut ViewDice::new(0)), None);
    assert_eq!(hear(&mut announcer, 26, false, &[]), None);
    // An infantry lost is told in no voice of the player's: nothing plays.
    announcer.lost = TagSet::NONE.with(infantry);
    assert_eq!(hear(&mut announcer, 30, false, &[]), None);
    // An enemy's nuke, first seen ready, then launched, is told in one of its two voices as
    // the dice draw it; an ally's is not.
    let timers = |ready_at| {
        PublicTimers::sorted(vec![PublicTimer {
            unit: StableId::of_player(PlayerSlot::new(9)),
            slot: 0,
            action: nuke,
            time: SlotTime {
                ready_at: Tick::new(ready_at),
                charges: None,
                toggle: false,
                waits_from: None,
            },
        }])
    };
    let (ready, launched) = (timers(0), timers(900));
    let of = |whose, timers| PlayerTimers {
        player: PlayerSlot::new(1),
        whose,
        timers,
    };
    assert_eq!(
        hear(&mut announcer, 40, false, &[of(Whose::Ally, &ready)]),
        None
    );
    assert_eq!(
        hear(&mut announcer, 41, false, &[of(Whose::Ally, &launched)]),
        None
    );
    assert_eq!(
        hear(&mut announcer, 42, false, &[of(Whose::Enemy, &ready)]),
        None
    );
    // The dice drew once for each sound told before, of one voice each.
    let mut drawn = ViewDice::new(7);
    for _ in 0..3 {
        assert_eq!(drawn.below(NonZeroUsize::MIN), 0);
    }
    let two = NonZeroUsize::new(2).unwrap();
    let launch = [sound("launch_a"), sound("launch_b")][drawn.below(two)];
    assert_eq!(
        hear(&mut announcer, 43, false, &[of(Whose::Enemy, &launched)]),
        launch
    );
}

#[test]
fn a_death_of_the_players_unit_is_lost_but_one_its_own_damage_killed() {
    // The client plays player slot 1: its infantry killed by another, its vehicle by its own
    // damage, a unit of no demise, and another player's unit.
    let mut app = test_app::view();
    test_app::play(&mut app);
    let book = EffectBook::new(&EffectsFile::decode(b"step_s = 0.03125\ncap = 100\n").unwrap());
    let announcer = Announcer {
        choice: DeclaredName::new("faction").unwrap(),
        announcements: Vec::new(),
    };
    app.insert_resource(MatchAnnouncer::of(
        &announcer,
        &book,
        &MatchNames::default(),
    ));
    app.add_observer(MatchAnnouncer::lose);
    let tag = |at| TagSet::NONE.with(Tag::new(at));
    let demise = |by_itself| Demise {
        kind: DeathKind::at(0),
        way: None,
        by_itself,
    };
    let world = app.world_mut();
    let mut unit = |slot, tags, demise: Option<Demise>| {
        let owner = Owner::new(PlayerSlot::new(slot));
        let tags = UnitTags {
            tags,
            ..UnitTags::default()
        };
        let mut unit = world.spawn((owner, tags));
        if let Some(demise) = demise {
            unit.insert(demise);
        }
        unit.id()
    };
    let units = [
        unit(1, tag(1), Some(demise(false))),
        unit(1, tag(2), Some(demise(true))),
        unit(1, tag(3), None),
        unit(0, tag(4), Some(demise(false))),
    ];
    for unit in units {
        world.spawn(DrawingOf(unit));
        world.entity_mut(unit).insert(Dead);
    }
    // One that reaches the client dead, before its drawing, died unseen.
    let owner = Owner::new(PlayerSlot::new(1));
    let tags = UnitTags {
        tags: tag(5),
        ..UnitTags::default()
    };
    world.spawn((owner, tags, Dead));
    let lost = world.resource::<MatchAnnouncer>().lost;
    assert_eq!(lost, tag(1).union(tag(3)));
}
