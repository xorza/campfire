use campfire_abilities::AbilitiesRefusal;
use campfire_actions::SlotTimes;
use campfire_players::RefusedScriptedCommands;
use campfire_script::CapabilityRefusal;
use campfire_sim::internals::SimWorldInternals;

use super::*;

#[test]
fn a_mode_casts_an_action_at_once_past_its_cost_its_cooldown_and_its_tags() {
    let casts = r#"
fn take_input(ctx, player, name, value) {
    let x = ctx.all_units_tagged("striker")[0];
    let tower = ctx.all_units_tagged("tower")[0];
    let camp = ctx.map.markers("camp")[0].position;
    if value == "blast" {
        ctx.cast(x, "blast");
        ctx.cast(x, "blast");
    } else if value == "mark" {
        ctx.cast(x, "mark", camp);
    } else if value == "hunt" {
        ctx.cast(x, "hunt", tower);
        ctx.cast(x, "hunt", x);
    } else if value == "spawn" {
        for type in ["striker", "walker"] {
            ctx.cast(ctx.spawn_unit(type, "a", camp, player), "mark", camp);
        }
    } else if value == "stun" {
        ctx.add_modifier(x, "stunned");
        ctx.cast(x, "blast");
    } else if value == "many" {
        for at in 0..1025 {
            ctx.cast(x, "mark", camp);
        }
    } else if value == "at_point" {
        ctx.cast(x, "blast", camp);
    } else if value == "at_none" {
        ctx.cast(x, "mark");
    } else if value == "at_unit" {
        ctx.cast(x, "mark", tower);
    } else if value == "channels" {
        ctx.cast(x, "beam");
    } else if value == "unheld" {
        ctx.cast(tower, "blast");
    }
}
"#;
    // A blast costs the 30 mana its striker has none of, needs a tag it lacks, and cools for 1 s, 10
    // ticks at 10 a second; a mark lands at a point and a hunt on an enemy, with no cooldown. Each
    // makes a unit of its own.
    let mut set = mode_packages(&format!("{casts}{PICKING}"));
    set.edit(
        DATA,
        Edit::Append(
            r#"
[tags.striker]

[tags.armed]

[tags.stunned]
blocks = ["cast"]

[modifiers.armed]
tags = ["armed"]

[modifiers.stunned]
tags = ["stunned"]

[actions.blast]
targeting = "none"
cost = { mana = 30 }
cooldown_ms = 1000
when = "all:armed"
on_resolve = [{ spawn = { unit_type = "blasted" }, to = "source" }]

[actions.mark]
targeting = "point"
range = "1"
on_resolve = [{ spawn = { unit_type = "marked" } }]

[actions.hunt]
targeting = "hostiles"
range = "1"
on_resolve = [{ spawn = { unit_type = "hunted" } }]

[actions.beam]
targeting = "none"
channel = { duration_ms = 1000, tick_ms = 500 }
"#,
        ),
    );
    set.edit(
        UNITS,
        Edit::Append(
            "\n[units.striker]\ntags = [\"striker\"]\n\
             slots = { spell = [\"blast\", \"mark\", \"hunt\", \"beam\"] }\n\
             \n[units.walker]\n\n[units.blasted]\n\n[units.marked]\n\n[units.hunted]\n",
        ),
    );
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    let x = spawn_of(&mut game, "striker", Team::new(1));
    let x = game.unit_entity(x);
    let made = |game: &mut Match, value: &str| -> [usize; 3] {
        Mode::tick_inputs(game, &[(0, input("probe", value))]);
        ["blasted", "marked", "hunted"].map(|name| {
            let of_type = Units::type_named(game, name).unwrap();
            let mut types = game.query::<&UnitType>();
            types.iter(game).filter(|&&ty| ty == of_type).count()
        })
    };
    let ready = |game: &Match| game.get::<SlotTimes>(x).unwrap().slot(0).unwrap().ready_at;
    // Both blasts of the call of tick 0 land in it, and the cooldown starts again at its tick.
    assert_eq!(made(&mut game, "blast"), [2, 0, 0]);
    assert_eq!(ready(&game).get(), 10);
    // Cooling still, it blasts again in tick 1.
    assert_eq!(made(&mut game, "blast"), [4, 0, 0]);
    assert_eq!(ready(&game).get(), 11);
    // Past the mark's range of 1 m, and the hunt's, whose filter takes the enemy's tower alone.
    assert_eq!(made(&mut game, "mark"), [4, 1, 0]);
    assert_eq!(made(&mut game, "hunt"), [4, 1, 1]);
    // A unit the call creates casts as it comes; one that holds no such action does not.
    assert_eq!(made(&mut game, "spawn"), [4, 2, 1]);
    // A unit its tags keep from casting casts nothing, and its cooldown stands.
    assert_eq!(made(&mut game, "stun"), [4, 2, 1]);
    assert_eq!(ready(&game).get(), 11);
    assert_eq!(Mode::failures(&mut game), []);
    // Stunned, it marks nothing, but the 1025th cast is refused as the queue holds 1024.
    assert_eq!(made(&mut game, "many"), [4, 2, 1]);
    assert_eq!(game.resource::<RefusedScriptedCommands>().get(), 1);
    for (value, refusal) in [
        ("at_point", AbilitiesRefusal::OtherTarget),
        ("at_none", AbilitiesRefusal::OtherTarget),
        ("at_unit", AbilitiesRefusal::OtherTarget),
        ("channels", AbilitiesRefusal::NotAtOnce),
        ("unheld", AbilitiesRefusal::NotHeld),
    ] {
        assert_eq!(made(&mut game, value), [4, 2, 1], "{value}");
        let refused = FailureKind::Api(refusal.refused());
        assert_eq!(Mode::failures(&mut game), [refused], "{value}");
    }
}
