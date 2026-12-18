use std::num::NonZeroU32;

use bevy::color::Color;
use campfire_actions::internals::TestAction;
use campfire_actions::{ActionKind, ActionRange, Actions, Aim, SlotTime};
use campfire_client_files::ColorsFile;
use campfire_names::MatchNames;
use campfire_sim::StableId;
use campfire_values::Team;

use super::*;
use crate::test_app;

#[test]
fn a_timer_reads_its_minutes_and_seconds_left_rounded_up_and_flashes_once_ready() {
    // At 30 ticks a second, ready at tick 3000, waiting since tick 100: at tick 160 it is
    // ready by 3060, 2900 ticks on, 96.67 s, which rounds up to 97 s, 1:37.
    let hz = NonZeroU64::new(30).unwrap();
    let timer = |ready_at: u64, waits_from: Option<u64>| PublicTimer {
        unit: StableId::of_player(PlayerSlot::new(0)),
        slot: 0,
        action: ActionId::new(0),
        time: SlotTime {
            ready_at: Tick::new(ready_at),
            charges: None,
            toggle: false,
            waits_from: waits_from.map(Tick::new),
        },
    };
    let waiting = TimerLook::of(&timer(3000, Some(100)), Tick::new(160), hz);
    let cooling = TimerLook {
        seconds: 97,
        ready: false,
        shown: true,
    };
    assert_eq!(waiting, cooling);
    let mut line = String::new();
    waiting.write("Scud Storm", &mut line);
    assert_eq!(line, "Scud Storm: 1:37");
    // Ready by tick 30: at tick 29 one tick is left, which rounds up to 1 s; from tick 30,
    // 1000 ms, it reads 0:00, shown through tick 44, 1467 ms, hidden from tick 45, 1500 ms,
    // through tick 59, and shown again from tick 60, 2000 ms.
    let ready = timer(30, None);
    let look = |tick| TimerLook::of(&ready, Tick::new(tick), hz);
    assert_eq!(look(29).seconds, 1);
    let at = |shown| TimerLook {
        seconds: 0,
        ready: true,
        shown,
    };
    assert_eq!(
        [30, 44, 45, 59, 60].map(look),
        [true, true, false, false, true].map(at)
    );
    line.clear();
    look(30).write("Scud Storm", &mut line);
    assert_eq!(line, "Scud Storm: 0:00");
}

#[test]
fn each_players_timers_show_in_the_order_of_their_slots_in_their_teams_colors_a_kept_one_once() {
    // A client holds no mode's teams, only the players' entities: player 1, of team 1, spawns
    // before player 0, of team 0, and its line still comes second. At tick 0 and 30 ticks a
    // second, 2910 ticks are 97 s, 1:37, 7200 are 240 s, 4:00, and 900 are 30 s, 0:30. Carpet
    // Bomb and Twin Bomb keep their player's cooldown under Carpet Bomb's: player 0's units
    // 11, 12 and 13 show its line once, of the first, 11.
    let mut app = test_app::view();
    app.insert_resource(MatchRate::new(NonZeroU32::new(30).unwrap()));
    let names = ["Scud Storm", "Particle Cannon", "Carpet Bomb", "Twin Bomb"];
    app.init_resource::<MatchNames>();
    let cast = || {
        TestAction::new(
            ActionKind::Cast,
            Aim::None,
            ActionRange::Global,
            Ticks::ZERO,
        )
    };
    let ids = names.map(|name| Actions::add(app.world_mut(), name, cast()));
    assert_eq!(ids, [0, 1, 2, 3].map(ActionId::new));
    let mut book = app.world().resource::<ActionBook>().clone();
    book.keep_on_player(ids[2], ids[2]);
    book.keep_on_player(ids[3], ids[2]);
    app.insert_resource(book);
    let names = names.map(String::from);
    app.insert_resource(names.into_iter().collect::<NameTexts<ActionId>>());
    app.add_plugins(PublicTimersPlugin);
    let timer = |unit: u32, action: u32, ready_at: u64| PublicTimer {
        unit: StableId::of_player(PlayerSlot::new(unit)),
        slot: 0,
        action: ActionId::new(action),
        time: SlotTime {
            ready_at: Tick::new(ready_at),
            charges: None,
            toggle: false,
            waits_from: None,
        },
    };
    let player = |slot: u32, team: u8, timers: Vec<PublicTimer>| {
        let player = Player::new(PlayerSlot::new(slot));
        (player, Team::new(team), PublicTimers::sorted(timers))
    };
    let world = app.world_mut();
    world.spawn(player(1, 1, vec![timer(20, 1, 7200)]));
    let carpets = vec![
        timer(10, 0, 2910),
        timer(11, 2, 900),
        timer(12, 3, 900),
        timer(13, 2, 900),
    ];
    world.spawn(player(0, 0, carpets));
    // The lines spawn with the first frame's commands and are written from the second.
    app.update();
    app.update();
    let lines = app.world().resource::<TimerLines>().lines.clone();
    let shown = lines.iter().map(|&line| {
        let line = app.world().entity(line);
        let text = line.get::<Text>().unwrap().0.clone();
        (text, line.get::<TextColor>().unwrap().0)
    });
    // Each line is in its player's color, which takes the teams' in turn until it is known.
    let colors = ColorsFile::default();
    let color = |player_slot: usize| {
        let [r, g, b] = colors.teams()[player_slot];
        Color::srgb_u8(r, g, b)
    };
    assert_eq!(
        shown.collect::<Vec<_>>(),
        [
            ("Scud Storm: 1:37".to_owned(), color(0)),
            ("Carpet Bomb: 0:30".to_owned(), color(0)),
            ("Particle Cannon: 4:00".to_owned(), color(1)),
        ]
    );
}
