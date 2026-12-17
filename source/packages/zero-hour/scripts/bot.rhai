// Zero Hour's skirmish bot, which the imported mode names twice: `builder`, of `army` 0, and
// `attacker`. Each think, a bot learns the perks of its skill set it can; a bot with no site under
// way orders one of its faction's builders to build, while its player is short of power, the first
// of its faction's power plants it may start, and else the first building of its faction's base
// list it lacks and may start, at the nearest place round its start where the build passes, so the
// builder idles once its base is whole and builds a building again once one falls. Each bot sends
// its idle gatherers to the nearest node, and trains a gatherer while it holds fewer than
// `gatherers` for each drop-off. The attacker also trains its faction's army at each producer, the
// type it holds fewest of first; its idle units at home, within `guard` of its start, go at an
// enemy seen there while it holds fewer than `army` of them and more are coming, and once it holds
// `army`, or no more are coming, at the nearest enemy they see within `sight`, or at the nearest
// enemy start; its idle units out with the army go on so whatever its count: by attack-move, and
// within `reach` by an attack (09-zero-hour.md, A builder and an attacker;
// 04-capabilities/control.md, A bot gathers; 04-capabilities/control.md, An army attack-moves;
// 09-zero-hour.md, A bot builds power while short).
fn on_bot_think(ctx) {
    let me = ctx.player;
    let chosen = ctx.chosen(me, "faction");
    let home = start_point(ctx, me);
    if chosen.is_empty() || home == () {
        return;
    }
    let faction = chosen[0];
    learn(ctx, me, faction);
    build(ctx, me, faction, home);
    gather(ctx, faction);
    if ctx.params.army > 0 {
        let coming = train(ctx, faction);
        fight(ctx, me, faction, home, coming);
    }
}

// Orders each perk of its skill set its player lacks, in the set's order, by an order of no units,
// each think its player holds a point: the set at its player slot's place among its faction's sets,
// as a bot's think draws from no stream. The server drops a learn its player may not make yet, as
// `AIPlayer::doUpgradesAndSkills` skips a science it cannot buy (09-zero-hour.md, A bot buys its
// skill set).
fn learn(ctx, me, faction) {
    let sets = ctx.params[`skill_sets_${faction}`];
    if sets.is_empty() || me.perk_points == 0 {
        return;
    }
    let set = ctx.params[sets[me.player_slot % sets.len()]];
    for perk in set {
        if !me.has_perk(perk) {
            ctx.order([], #{ progression: #{ learn_perk: #{ perk: perk } } });
        }
    }
}

// Sends each idle gatherer to gather at the nearest node, and orders one more gatherer while the
// bot holds fewer than `gatherers` for each of its drop-offs.
fn gather(ctx, faction) {
    let kinds = ctx.params[`gatherers_${faction}`];
    let held = 0;
    for kind in kinds {
        for unit in ctx.own_units(kind) {
            held += 1;
            if ctx.is_idle(unit) {
                let slot = #{ slot: `gather_${kind}`, target: #{ unit: "all:node" } };
                ctx.order([unit], #{ orders: #{ slot: slot } });
            }
        }
    }
    let drop_offs = 0;
    for building in ctx.params[`drop_offs_${faction}`] {
        drop_offs += ctx.own_units(building).len();
    }
    if held >= drop_offs * ctx.params.gatherers {
        return;
    }
    let producers = ctx.own_units(ctx.params[`start_building_${faction}`]);
    for building in ctx.params[`base_buildings_${faction}`] {
        producers += ctx.own_units(building);
    }
    for producer in producers {
        for kind in kinds {
            if ctx.can_start(producer, `train_${kind}`) {
                let slot = #{ slot: `train_${kind}`, target: "none" };
                ctx.order([producer], #{ orders: #{ slot: slot } });
                return;
            }
        }
    }
}

// Orders a builder to build a power plant while its player takes more power than it gives, as
// `AISkirmishPlayer::processBaseBuilding` builds one first while short, else the first base building
// the bot lacks, each one it may start, unless a site of its base is under way, which its builder
// builds on.
fn build(ctx, me, faction, home) {
    let buildings = ctx.params[`base_buildings_${faction}`];
    for building in buildings {
        for unit in ctx.own_units(building) {
            if unit.site_progress != () {
                return;
            }
        }
    }
    let builders = [];
    for builder in ctx.params[`start_units_${faction}`] {
        builders += ctx.own_units(builder);
    }
    let near = #{ near: [home.x, home.z], gap: ctx.params.place_gap, steps: ctx.params.place_steps };
    let short = me.power_used > me.power_given;
    let wanted = if short { ctx.params[`power_plants_${faction}`] } else { buildings };
    for building in wanted {
        if !short && !ctx.own_units(building).is_empty() {
            continue;
        }
        let action = `build_${building}`;
        for builder in builders {
            if ctx.can_start(builder, action) {
                let target = #{ point: #{ at: near, angle: 0 } };
                ctx.order([builder], #{ orders: #{ build: #{ slot: action, target: target } } });
                return;
            }
        }
    }
}

// Orders each producer to train the army type it may start that the bot holds fewest of; whether
// more of the army is coming: a producer trains or may start a train.
fn train(ctx, faction) {
    let coming = false;
    let army = ctx.params[`army_units_${faction}`];
    let producers = ctx.own_units(ctx.params[`start_building_${faction}`]);
    for building in ctx.params[`base_buildings_${faction}`] {
        producers += ctx.own_units(building);
    }
    // The units of each army type a producer may train, counted once a think, as an order trains
    // none before the think ends.
    let counts = #{};
    for producer in producers {
        let pick = ();
        let fewest = 0;
        for unit in army {
            if ctx.can_start(producer, `train_${unit}`) {
                if !(unit in counts) {
                    counts[unit] = ctx.own_units(unit).len();
                }
                let held = counts[unit];
                if pick == () || held < fewest {
                    pick = unit;
                    fewest = held;
                }
            }
        }
        if pick != () {
            let slot = #{ slot: `train_${pick}`, target: "none" };
            ctx.order([producer], #{ orders: #{ slot: slot } });
        }
        coming = coming || pick != () || !producer.queue.is_empty();
    }
    coming
}

// Sends the army's idle units at a target. A unit beyond `guard` of its start is out with the army
// and goes on, as OpenRA's squad attacks on as it loses units: at the nearest hostile the first of
// those sees within `sight`, or at the nearest enemy start. A unit at home waits for the army:
// while the bot holds fewer than `army` of it and more are coming, it goes only at an enemy seen
// within `guard` of its start; then it goes as those out do. A unit that walks or fights goes on
// as it is.
fn fight(ctx, me, faction, home, coming) {
    let army = [];
    for unit in ctx.params[`army_units_${faction}`] {
        army += ctx.own_units(unit);
    }
    let at_home = [];
    let out = [];
    for unit in army {
        if !ctx.is_idle(unit) {
            continue;
        }
        if unit.position.is_within(home, ctx.params.guard) {
            at_home.push(unit);
        } else {
            out.push(unit);
        }
    }
    if !out.is_empty() {
        attack(ctx, out, nearest_target(ctx, me, home, out[0]));
    }
    if at_home.is_empty() {
        return;
    }
    if army.len() < ctx.params.army && coming {
        let seen = ctx.find_visible(at_home[0], home, ctx.params.guard, "hostiles");
        if !seen.is_empty() {
            attack(ctx, at_home, seen[0].position);
        }
    } else {
        attack(ctx, at_home, nearest_target(ctx, me, home, at_home[0]));
    }
}

// The nearest hostile `from` sees within `sight`, or else the nearest enemy start; `()` with none.
fn nearest_target(ctx, me, home, from) {
    let seen = ctx.nearest_visible(from, ctx.params.sight, "hostiles");
    if seen == () { nearest_enemy_start(ctx, me, home) } else { seen.position }
}

// Sends `units` at `target`: those within `reach` of it attack the nearest enemy, as the scan
// passes over a structure, and the others attack-move there. Nothing with no target.
fn attack(ctx, units, target) {
    if target == () {
        return;
    }
    let close = [];
    let far = [];
    for unit in units {
        if unit.position.is_within(target, ctx.params.reach) {
            close.push(unit);
        } else {
            far.push(unit);
        }
    }
    if !close.is_empty() {
        ctx.order(close, #{ orders: #{ attack: #{ target: "hostiles" } } });
    }
    if !far.is_empty() {
        ctx.order(far, #{ orders: #{ attack_move: #{ to: [target.x, target.z] } } });
    }
}

// The start of the enemy player placed nearest `from`; `()` with none.
fn nearest_enemy_start(ctx, me, from) {
    let enemies = ctx.enemies(me.team);
    let nearest = ();
    for player in ctx.players {
        if !player.is_held || !enemies.contains(player.team) {
            continue;
        }
        let start = start_point(ctx, player);
        if start != () && (nearest == () || from.distance_to(start) < from.distance_to(nearest)) {
            nearest = start;
        }
    }
    nearest
}

// The point of `player`'s start, the marker of `start` of the start place it picked or was given;
// `()` of a player with none.
fn start_point(ctx, player) {
    let chosen = ctx.chosen(player, "start_place");
    if chosen.is_empty() {
        return ();
    }
    let place = ctx.offers("start_place").index_of(chosen[0]);
    for marker in ctx.map.markers("start") {
        if marker.params.place == place {
            return marker.position;
        }
    }
    ()
}
