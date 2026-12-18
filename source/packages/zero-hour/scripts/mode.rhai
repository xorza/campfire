// A skirmish's start, as the original's `placeNetworkBuildingsForPlayer` places it: each player's
// faction building at its start place's marker of `start`, `Player_<n>_Start` of `place_<n>`,
// turned to its faction's `start_angle`, and each starting unit at the first room of rings 5 apart
// from its faction's `start_inner` through its `start_outer` about its place's marker of `rally`,
// `Player_<n>_Rally`, or on a map with none the building's point moved its faction's
// `start_offset` along +z, as `findPositionAround` takes it; a unit with no room on the rings is
// left out. A player's faction is the one its host picked, or one drawn of `drawn_factions`, as
// the original draws a slot's Random, which then counts as its pick, and its faction's sciences,
// its perks `perks`, as `Player::resetSciences` gives a player its template's `IntrinsicSciences`,
// and its faction's modifier, `faction_<faction>`, which its tech buildings test as `OCLUpdate`
// tests its player's side; a player slot whose host picked a rank starts at it, its points with
// it, as a map's script raises a player's rank. A player slot whose host picked the start `base`
// also gets its faction's base: each of its base buildings, whole, at the room nearest its start
// within 40 cells of the original's pathfind cell, 10, a cell clear of each body, and `base_count`
// of each of its base units at the room nearest its rally within 40, each left out with no room. A
// slot no player or bot held as the match started, and a player the map has no place left for,
// start with no unit. Every player starts with the skirmish's money, `start_money`, as the game gives
// each its starting cash. Each held player with no pick of a color last draws one no other player
// holds, which then counts as its pick, as the original's `populateRandomSideAndColor` draws a
// slot's Random color among those not taken; drawn last, it moves no other draw.
fn on_match_start(ctx) {
    let factions = ctx.params.drawn_factions;
    let starts = place_points(ctx, "start");
    let rallies = place_points(ctx, "rally");
    draw_places(ctx, starts);
    for player in ctx.players {
        ctx.add_resource(player, "money", ctx.params.start_money);
        if !player.is_held {
            continue;
        }
        let picked = ctx.chosen(player, "faction");
        let faction = if picked.is_empty() {
            let drawn = ctx.pick(factions);
            ctx.choose(player, "faction", drawn);
            drawn
        } else {
            picked[0]
        };
        for perk in ctx.params[`perks_${faction}`] {
            ctx.grant_perk(player, perk);
        }
        ctx.add_player_modifier(player, `faction_${faction}`);
        let rank = ctx.chosen(player, "rank");
        let raised = if rank.is_empty() { 0 } else { ctx.offers("rank").index_of(rank[0]) };
        if raised > 0 {
            ctx.add_player_levels(player, "rank", raised);
        }
        let place = start_place(ctx, player);
        let at = if place == () { () } else { starts[place] };
        if at == () {
            continue;
        }
        let building = ctx.params[`start_building_${faction}`];
        ctx.spawn_unit(building, player.team, at, player, ctx.params[`start_angle_${faction}`]);
        let rally = rallies[place];
        if rally == () {
            rally = at + vector(0, 0, ctx.params[`start_offset_${faction}`]);
        }
        let inner = ctx.params[`start_inner_${faction}`];
        let outer = ctx.params[`start_outer_${faction}`];
        for unit in ctx.params[`start_units_${faction}`] {
            let around = ctx.room_around(unit, rally, [inner, outer], 5);
            if around != () {
                ctx.spawn_unit(unit, player.team, around, player);
            }
        }
        let start = ctx.chosen(player, "start");
        if !start.is_empty() && start[0] == "base" {
            for building in ctx.params[`base_buildings_${faction}`] {
                spawn_near(ctx, player, building, at, 40);
            }
            for unit in ctx.params[`base_units_${faction}`] {
                for i in 0..ctx.params.base_count {
                    spawn_near(ctx, player, unit, rally, 40);
                }
            }
        }
    }
    draw_colors(ctx);
    start_map_scripts(ctx);
}

// A skirmish AI's money, which its script gives its own player as `doPlayerGiveMoney` adds it:
// granted to a bot alone, a player's own input of it ignored (03-game-scripting.md, A bot's money
// is the mode's to give).
fn on_input(ctx, player, name, value) {
    if name == "give" && player.is_bot && value > 0 {
        ctx.add_resource(player, "money", value);
    }
}

// Gives each held player with no color one no other player holds, each as likely.
fn draw_colors(ctx) {
    let colors = ctx.offers("color");
    for player in ctx.players {
        if !player.is_held || !ctx.chosen(player, "color").is_empty() {
            continue;
        }
        let free = [];
        for color in colors {
            if ctx.can_choose(player, "color", color) {
                free.push(color);
            }
        }
        if !free.is_empty() {
            ctx.choose(player, "color", ctx.pick(free));
        }
    }
}

// A unit of `unit_type` of `player` at the room nearest `point` within `steps` pathfind cells, a
// cell clear of each body; none with no room.
fn spawn_near(ctx, player, unit_type, point, steps) {
    let at = ctx.room_near(unit_type, point, 10, steps);
    if at != () {
        ctx.spawn_unit(unit_type, player.team, at, player);
    }
}

// Gives each held player with no pick of a start the map has a start no player picked, which then
// counts as its pick, as the original's `populateRandomStartPosition` does: the first, while no
// start is picked, any of them, each as likely; another the start whose distances to those held
// sum highest, so teams stand apart, but a player whose ally was given one the start nearest the
// first its team was given; a tie the first of them (09-zero-hour.md, A start of no pick is drawn);
// `starts` holds the point of each place's start.
fn draw_places(ctx, starts) {
    let places = ctx.offers("start_place");
    let held = [];
    let unplaced = [];
    for player in ctx.players {
        if !player.is_held {
            continue;
        }
        let place = start_place(ctx, player);
        if place == () || starts[place] == () {
            unplaced.push(player);
        } else {
            held.push(starts[place]);
        }
    }
    let homes = #{};
    for player in unplaced {
        let free = [];
        for place in 0..places.len() {
            if starts[place] != () && ctx.can_choose(player, "start_place", places[place]) {
                free.push(place);
            }
        }
        if free.is_empty() {
            continue;
        }
        let home = homes[player.team];
        let drawn = if held.is_empty() {
            ctx.pick(free)
        } else if home == () {
            farthest_place(starts, free, held)
        } else {
            nearest_place(starts, free, home)
        };
        ctx.choose(player, "start_place", places[drawn]);
        held.push(starts[drawn]);
        if home == () {
            homes[player.team] = starts[drawn];
        }
    }
}

// The place of `free` whose start's distances to the points `held` sum highest.
fn farthest_place(starts, free, held) {
    let farthest = ();
    let most = 0;
    for place in free {
        let sum = 0;
        for point in held {
            sum += starts[place].distance_to(point);
        }
        if farthest == () || sum > most {
            farthest = place;
            most = sum;
        }
    }
    farthest
}

// The place of `free` whose start is nearest the point `home`.
fn nearest_place(starts, free, home) {
    let nearest = ();
    let least = 0;
    for place in free {
        let away = starts[place].distance_to(home);
        if nearest == () || away < least {
            nearest = place;
            least = away;
        }
    }
    nearest
}

// The start place of `player`, from 0, its place among the choice's values; `()` before it has one.
fn start_place(ctx, player) {
    let chosen = ctx.chosen(player, "start_place");
    if chosen.is_empty() {
        ()
    } else {
        ctx.offers("start_place").index_of(chosen[0])
    }
}

// The point of each start place's marker of tag `tag`, `start` or `rally`, the places in their
// order; `()` of one the map has none of.
fn place_points(ctx, tag) {
    let points = ctx.offers("start_place").map(|place| ());
    for marker in ctx.map.markers(tag) {
        let place = marker.params.place;
        if place != () && place < points.len() {
            points[place] = marker.position;
        }
    }
    points
}

// The map's own scripts, as its data file holds them, run as the original's `ScriptEngine` runs
// them once a frame, each tick a frame (map-scripts.md, A map's scripts run as its mode's): what
// they change is the mode's state, each script's and group's active flag and each script's next
// frame of evaluation, by place. A map of no script sets no timer.
fn start_map_scripts(ctx) {
    let data = ctx.map.data;
    if data == () {
        return;
    }
    let scripts = data.get("scripts");
    let active = [];
    let next = [];
    for at in 0..scripts.len() {
        active.push(scripts.at(at).get("active"));
        next.push(0);
    }
    let groups = data.get("groups");
    let on = [];
    for at in 0..groups.len() {
        on.push(groups.at(at).get("active"));
    }
    ctx.state.map_active = active;
    ctx.state.map_next = next;
    ctx.state.map_groups = on;
    ctx.every("map_scripts", 1);
}

fn on_timer(ctx, name, data) {
    if name == "map_scripts" {
        run_map_scripts(ctx);
    }
}

// A frame of the map's scripts, as `ScriptEngine::executeScript` runs each in order: one active,
// of an active group that is no subroutine, of the normal level, whose frame of evaluation came,
// sets its next one its delay on, then runs its actions when its conditions hold, and is done
// then if it runs once, else its actions for false.
fn run_map_scripts(ctx) {
    let frame = ctx.state.map_frame;
    let active = ctx.state.map_active;
    let next = ctx.state.map_next;
    let on = ctx.state.map_groups;
    let map = ctx.map;
    let data = map.data;
    let scripts = data.get("scripts");
    let groups = data.get("groups");
    for at in 0..scripts.len() {
        let script = scripts.at(at);
        if !active[at] || script.get("subroutine") || !script.get("normal") || frame < next[at] {
            continue;
        }
        let group = script.get("group");
        if group != () && (!on[group] || groups.at(group).get("subroutine")) {
            continue;
        }
        let delay = script.get("delay_frames");
        if delay > 0 {
            next[at] = frame + delay;
        }
        if map_conditions_hold(map, script.get("conditions")) {
            run_map_actions(ctx, map, script.get("actions"));
            if script.get("one_shot") {
                active[at] = false;
            }
        } else {
            run_map_actions(ctx, map, script.get("actions_false"));
        }
    }
    ctx.state.map_frame = frame + 1;
    ctx.state.map_active = active;
    ctx.state.map_next = next;
}

// Whether any of `conditions`' lists holds whole, as `evaluateConditions` reads them: an empty
// list holds none.
fn map_conditions_hold(map, conditions) {
    for any in 0..conditions.len() {
        let all = conditions.at(any);
        if all.len() == 0 {
            continue;
        }
        let holds = true;
        for at in 0..all.len() {
            if !map_condition(map, all.at(at)) {
                holds = false;
                break;
            }
        }
        if holds {
            return true;
        }
    }
    false
}

// Whether `condition` holds; a kind the mode does not run never holds.
fn map_condition(map, condition) {
    let params = condition.get("params");
    switch condition.get("kind") {
        "condition_true" => true,
        // A unit is destroyed once it dies, or is gone once the map placed it; a name of no unit
        // names none that existed (`evaluateNamedUnitDestroyed`).
        "named_destroyed" => {
            let place = params.at(0).get("unit");
            if place == () {
                false
            } else {
                let unit = map.unit(place).unit;
                unit == () || !unit.is_alive
            }
        }
        _ => false,
    }
}

// Runs each of `actions` in order; a kind the mode does not run does nothing.
fn run_map_actions(ctx, map, actions) {
    for at in 0..actions.len() {
        let action = actions.at(at);
        let params = action.get("params");
        switch action.get("kind") {
            // (`doNamedKill`)
            "named_kill" => {
                let unit = map_living(map, params.at(0));
                if unit != () {
                    ctx.kill(unit);
                }
            }
            // Of no source and no resistance (`doNamedDamage`).
            "named_damage" => {
                let unit = map_living(map, params.at(0));
                if unit != () {
                    ctx.damage(unit, "unresistable", params.at(1));
                }
            }
            // Gone with no death (`doNamedDelete`).
            "named_delete" => {
                let unit = map_living(map, params.at(0));
                if unit != () {
                    ctx.remove_unit(unit);
                }
            }
            // The money of its boxes, as the import counts them (`doSetWarehouseValue`).
            "warehouse_set_value" => {
                let unit = map_living(map, params.at(0));
                if unit != () {
                    ctx.set_node_amount(unit, params.at(1));
                }
            }
        }
    }
}

// The living unit `map` placed at the place `named` holds; `()` for one dead or gone, or a name of
// no unit.
fn map_living(map, named) {
    let place = named.get("unit");
    if place == () {
        return ();
    }
    let unit = map.unit(place).unit;
    if unit == () || !unit.is_alive { () } else { unit }
}
