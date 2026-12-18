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
// start with no unit; on a map that declares its players, a player of no faction is drawn none.
// Every player starts with the skirmish's money, `start_money`, as the game gives each its
// starting cash. Each held player with no pick of a color last draws one no other player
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
        if picked.is_empty() && !ctx.map.players.is_empty() {
            continue;
        }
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
// them once a frame, each tick a frame (09-zero-hour.md, A map's scripts run as its mode's): what
// they change is the mode's state, each script's and group's active flag, each script's next
// frame of evaluation, and each counter's value and whether it counts down, a timer, by place. A
// map of no script sets no timer.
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
    let counters = [];
    let timers = [];
    for at in 0..data.get("counters") {
        counters.push(0);
        timers.push(false);
    }
    ctx.state.map_active = active;
    ctx.state.map_next = next;
    ctx.state.map_groups = on;
    ctx.state.map_counters = counters;
    ctx.state.map_timers = timers;
    ctx.every("map_scripts", 1);
}

fn on_timer(ctx, name, data) {
    if name == "map_scripts" {
        run_map_scripts(ctx);
    }
}

// A frame of the map's scripts, as `ScriptEngine::update` runs it: each timer counts down to -1,
// then each script in order, as `executeScript` runs one: one active, of an active group that is
// no subroutine, of the level of `difficulty`, the option's place among easy, normal and hard,
// whose frame of evaluation came, sets its next one its delay on, then runs its actions when its
// conditions hold, and is done then if it runs once, else its actions for false. What a script
// changes, the next sees.
fn run_map_scripts(ctx) {
    let map = ctx.map;
    let data = map.data;
    let level = ctx.params.difficulty;
    let run = #{
        frame: ctx.state.map_frame,
        active: ctx.state.map_active,
        next: ctx.state.map_next,
        groups: ctx.state.map_groups,
        counters: ctx.state.map_counters,
        timers: ctx.state.map_timers,
    };
    for at in 0..run.counters.len() {
        if run.timers[at] && run.counters[at] >= 0 {
            run.counters[at] -= 1;
        }
    }
    let scripts = data.get("scripts");
    let groups = data.get("groups");
    for at in 0..scripts.len() {
        let script = scripts.at(at);
        let leveled = script.get("levels").at(level);
        if !run.active[at] || script.get("subroutine") || !leveled || run.frame < run.next[at] {
            continue;
        }
        let group = script.get("group");
        if group != () && (!run.groups[group] || groups.at(group).get("subroutine")) {
            continue;
        }
        let delay = script.get("delay_frames");
        if delay > 0 {
            run.next[at] = run.frame + delay;
        }
        if run.map_conditions_hold(ctx, map, script.get("conditions")) {
            run.run_map_actions(ctx, map, script.get("actions"));
            if script.get("one_shot") {
                run.active[at] = false;
            }
        } else {
            run.run_map_actions(ctx, map, script.get("actions_false"));
        }
    }
    ctx.state.map_frame = run.frame + 1;
    ctx.state.map_active = run.active;
    ctx.state.map_next = run.next;
    ctx.state.map_groups = run.groups;
    ctx.state.map_counters = run.counters;
    ctx.state.map_timers = run.timers;
}

// Whether any of `conditions`' lists holds whole, as `evaluateConditions` reads them, of the
// frame's run `this`: an empty list holds none.
fn map_conditions_hold(ctx, map, conditions) {
    for any in 0..conditions.len() {
        let all = conditions.at(any);
        if all.len() == 0 {
            continue;
        }
        let holds = true;
        for at in 0..all.len() {
            if !this.map_condition(ctx, map, all.at(at)) {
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

// Whether `condition` holds, of the frame's run `this`; a kind the mode does not run never holds.
fn map_condition(ctx, map, condition) {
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
        // A timer that counts down and is below 1; one stopped or never set has not expired
        // (`evaluateTimer`).
        "timer_expired" => {
            let counter = params.at(0);
            this.timers[counter] && this.counters[counter] < 1
        }
        // (`evaluateCounter`)
        "counter" => {
            let value = this.counters[params.at(0)];
            let than = params.at(2);
            switch params.at(1) {
                "<" => value < than,
                "<=" => value <= than,
                "==" => value == than,
                ">=" => value >= than,
                ">" => value > than,
                _ => value != than,
            }
        }
        // A player holds no object but projectiles, mines and inert ones; a name of no player
        // names one destroyed (`evaluateAllDestroyed`, `Team::hasAnyObjects`).
        "player_all_destroyed" => {
            let at = params.at(0).get("player");
            at == () || !holds_objects(ctx.players[at])
        }
        _ => false,
    }
}

// Runs each of `actions` in order, of the frame's run `this`; a kind the mode does not run does
// nothing.
fn run_map_actions(ctx, map, actions) {
    let sounds = map.data.get("sounds");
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
            // A timer of frames, or of seconds as the import counts their frames (`setTimer`).
            "set_timer" | "set_millisecond_timer" => {
                this.set_map_timer(params.at(0), params.at(1));
            }
            "set_random_timer" => {
                this.set_map_timer(params.at(0), map_draw(ctx, params.at(1), params.at(2)));
            }
            // Whole seconds, as `GameLogicRandomValue` takes integers, each 30 frames
            // (09-zero-hour.md, A draw is the script's stream).
            "set_random_msec_timer" => {
                let seconds = map_draw(ctx, params.at(1), params.at(2));
                this.set_map_timer(params.at(0), seconds * 30);
            }
            // (`pauseTimer`)
            "stop_timer" => {
                this.timers[params.at(0)] = false;
            }
            // A timer of time left counts down again (`restartTimer`).
            "restart_timer" => {
                let counter = params.at(0);
                if this.counters[counter] > 0 {
                    this.timers[counter] = true;
                }
            }
            // (`setCounter`)
            "set_counter" => {
                this.counters[params.at(0)] = params.at(1);
            }
            // (`addCounter`, `subCounter`)
            "increment_counter" => {
                this.counters[params.at(1)] += params.at(0);
            }
            "decrement_counter" => {
                this.counters[params.at(1)] -= params.at(0);
            }
            // The script and the group of its name (`enableScript`, `disableScript`).
            "enable_script" => {
                this.enable_map_script(params.at(0), true);
            }
            "disable_script" => {
                this.enable_map_script(params.at(0), false);
            }
            // (`setFade`)
            "camera_fade_add" => {
                map_fade(ctx, FadeBlend::Add, params);
            }
            "camera_fade_subtract" => {
                map_fade(ctx, FadeBlend::Subtract, params);
            }
            "camera_fade_multiply" => {
                map_fade(ctx, FadeBlend::Multiply, params);
            }
            "camera_fade_saturate" => {
                map_fade(ctx, FadeBlend::Saturate, params);
            }
            // A sound the package made, heard by everyone as the original plays it to each
            // local player (`doPlaySoundEffect`).
            "play_sound_effect" => {
                let sound = sounds.at(params.at(0)).get("sound");
                if sound != () {
                    ctx.play_sound(sound);
                }
            }
            // Its volume in place of its own, of each play to come and those playing
            // (`doSoundOverrideVolume`).
            "audio_override_volume_type" => {
                let sound = sounds.at(params.at(0)).get("sound");
                if sound != () {
                    ctx.set_sound_volume(sound, params.at(1));
                }
            }
            // The person's team wins, as the local player's victory ends the original's mission
            // (`doVictory`); on a map of no person, nothing.
            "victory" => {
                let person = map_person(ctx);
                if person != () {
                    ctx.win(person.team);
                }
            }
            // The person's team loses: the first team that regards it as an enemy wins, of none a
            // draw, as the local player's defeat ends the original's mission (`doDefeat`)
            // (campaign.md, A mission's defeat is its enemy's win).
            "defeat" => {
                let person = map_person(ctx);
                if person != () {
                    map_lose(ctx, person.team);
                }
            }
        }
    }
}

// Sets the counter `counter` of the frame's run `this` to `frames`, counting down.
fn set_map_timer(counter, frames) {
    this.counters[counter] = frames;
    this.timers[counter] = true;
}

// Sets the script and the group `places` names, of the frame's run `this`, active or not.
fn enable_map_script(places, active) {
    let script = places.get("script");
    if script != () {
        this.active[script] = active;
    }
    let group = places.get("group");
    if group != () {
        this.groups[group] = active;
    }
}

// The player a person plays on a map that declares its players: the first of no bot, as the map's
// person's player slot is the session's one player's; `()` on a map whose host gives its players.
fn map_person(ctx) {
    if ctx.map.players.is_empty() {
        return ();
    }
    for player in ctx.players {
        if player.is_held && !player.is_bot {
            return player;
        }
    }
    ()
}

// Ends the match in the defeat of `team`: the first other team that regards it as hostile wins,
// and of none it is a draw.
fn map_lose(ctx, team) {
    for player in ctx.players {
        if player.team != team && ctx.relation(player.team, team) == Relation::Hostile {
            ctx.win(player.team);
            return;
        }
    }
    ctx.draw();
}

// Whether `player` holds an object that counts for it: a living unit but a projectile, a mine or
// an inert one (`Team::hasAnyObjects`).
fn holds_objects(player) {
    for unit in player.units {
        if !unit.has_tag("projectile") && !unit.has_tag("mine") && !unit.has_tag("inert") {
            return true;
        }
    }
    false
}

// A whole number from `least` to `most`, as `GameLogicRandomValue` draws one; `most` of none
// past `least`, drawing none.
fn map_draw(ctx, least, most) {
    if least < most { ctx.random_int(least, most) } else { most }
}

// The fade of `blend` that `params` give: its levels, then its rise, its hold and its fall in
// milliseconds.
fn map_fade(ctx, blend, params) {
    ctx.fade(blend, #{
        from: params.at(0),
        to: params.at(1),
        rise_ms: params.at(2),
        hold_ms: params.at(3),
        fall_ms: params.at(4),
    });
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
