use campfire_actions::SlotTimes;
use campfire_sim::internals::SimWorldInternals;
use campfire_values::Named;

use super::*;

#[test]
fn a_modes_order_names_an_action_each_unit_takes_in_the_slot_that_holds_it() {
    let orders = r#"
fn strike(ctx, units) {
    ctx.order(units, #{ orders: #{ slot: #{ slot: "strike", target: "none" } } });
}

fn take_input(ctx, player, name, value) {
    if value == "strike" {
        strike(ctx, ctx.all_units_tagged("striker"));
    } else if value == "spawn" {
        for type in ["jabber", "walker"] {
            let made = ctx.spawn_unit(type, "a", ctx.map.markers("camp")[0].position, player);
            ctx.set_cooldown(made, "strike", 0);
            strike(ctx, [made]);
        }
    } else if value == "unknown" {
        ctx.order([], #{ orders: #{ slot: #{ slot: "lunge", target: "none" } } });
    }
}
"#;
    // A strike cools for 1000 ms, 10 ticks at 10 a second, and starts cooling as its unit comes.
    // A striker holds it in its slot 0, a jabber in its slot 1, after its jab, and a walker in
    // none.
    let mut set = mode_packages(&format!("{orders}{PICKING}"));
    let capabilities = "[\"stats\", \"combat\", \"navigation\", \"vision\", \"abilities\", \
                        \"progression\", \"production\", \"orders\"]";
    set.edit(MANIFEST, Edit::Set("capabilities", capabilities));
    set.edit(
        DATA,
        Edit::Append(
            "\n[tags.striker]\n\n[actions.jab]\ntargeting = \"none\"\n\n\
             [actions.strike]\ntargeting = \"none\"\ncooldown_ms = 1000\nstarts_cooling = true\n",
        ),
    );
    set.edit(
        UNITS,
        Edit::Append(
            "\n[units.striker]\ntags = [\"striker\"]\nslots = { spell = [\"strike\"] }\n\
             \n[units.jabber]\ntags = [\"striker\"]\nslots = { spell = [\"jab\", \"strike\"] }\n\
             \n[units.walker]\ntags = [\"striker\"]\n",
        ),
    );
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    let units = ["striker", "jabber", "walker"].map(|name| {
        let owner = Owner::new(PlayerSlot::new(0));
        let id = Spawn::named(&game, name, Vec3::ZERO)
            .parts(owner)
            .place(&mut game);
        game.unit_entity(id)
    });
    let ready = |game: &Match, unit| -> Vec<u64> {
        let times = game.get::<SlotTimes>(unit);
        times.map_or_else(Vec::new, |times| {
            times.iter().map(|time| time.ready_at.get()).collect()
        })
    };
    let cooling = [vec![10], vec![0, 10], vec![]];
    assert_eq!(units.map(|unit| ready(&game, unit)), cooling);
    for _ in 0..10 {
        Mode::tick_inputs(&mut game, &[]);
    }
    // Tick 10 reads the input and then the order it gave, and casts each strike, ready at 20.
    Mode::tick_inputs(&mut game, &[(0, input("probe", "strike"))]);
    let cast = [vec![20], vec![0, 20], vec![]];
    assert_eq!(units.map(|unit| ready(&game, unit)), cast);
    // A unit the call creates takes the cooldown the call set, where its strike would cool until
    // tick 21, and then its order, as it comes: it casts in tick 11. A walker, which holds no
    // strike, takes neither.
    Mode::tick_inputs(&mut game, &[(0, input("probe", "spawn"))]);
    let mut slots = game.query::<(&StableId, &SlotTimes)>();
    let made = (slots.iter(&game)).max_by_key(|&(&id, _)| id).unwrap().1;
    let made: Vec<u64> = made.iter().map(|time| time.ready_at.get()).collect();
    assert_eq!(made, [0, 21]);
    assert_eq!(Mode::failures(&mut game), []);
    Mode::tick_inputs(&mut game, &[(0, input("probe", "unknown"))]);
    let unknown = FailureKind::Api(ApiError::Unknown(ActionId::NAMES));
    assert_eq!(Mode::failures(&mut game), [unknown]);
}
