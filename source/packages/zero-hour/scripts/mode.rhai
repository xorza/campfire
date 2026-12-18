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
// frame of evaluation, each counter's value and whether it counts down, a timer, and each flag's
// value, by place, and how each player regards each, a row of the players' count a player, as the
// map's sides set it (campaign.md, A side's regard is its own); and the units the scripts keep,
// their ids, each team's together, the teams in order, where each team's start, at first those the
// map places on its teams the scripts name, and the id of each name's newest unit a script made,
// -1 for none (campaign.md, A team is one group of its prototype). A map of no script sets no
// timer.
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
    let flags = [];
    for at in 0..data.get("flags") {
        flags.push(false);
    }
    let regards = [];
    let rows = data.get("regards");
    if rows != () {
        for row in 0..rows.len() {
            for at in 0..rows.len() {
                regards.push(rows.at(row).at(at));
            }
        }
    }
    ctx.state.map_counters = counters;
    ctx.state.map_timers = timers;
    ctx.state.map_flags = flags;
    ctx.state.map_regards = regards;
    let ids = [];
    let starts = [0];
    let teams = data.get("teams") ?? [];
    for team in 0..teams.len() {
        let places = teams.at(team).get("units");
        for at in 0..places.len() {
            let unit = ctx.map.unit(places.at(at)).unit;
            if unit != () {
                ids.push(unit.id);
            }
        }
        starts.push(ids.len());
    }
    let holders = [];
    holders.pad(data.get("names") ?? 0, -1);
    ctx.state.map_unit_ids = ids;
    ctx.state.map_team_starts = starts;
    ctx.state.map_name_holders = holders;
    ctx.every("map_scripts", 1);
}

fn on_timer(ctx, name, data) {
    if name == "map_scripts" {
        run_map_scripts(ctx);
    }
}

// A frame of the map's scripts, as `ScriptEngine::update` runs it: each timer counts down to -1,
// then each script in order that is no subroutine, of an active group that is no subroutine, as
// `run_map_script` runs it. What a script changes, the next sees.
fn run_map_scripts(ctx) {
    let map = ctx.map;
    let data = map.data;
    let run = #{
        frame: ctx.state.map_frame,
        active: ctx.state.map_active,
        next: ctx.state.map_next,
        groups: ctx.state.map_groups,
        counters: ctx.state.map_counters,
        timers: ctx.state.map_timers,
        flags: ctx.state.map_flags,
        regards: ctx.state.map_regards,
        ids: (),
        starts: (),
        holders: (),
        kept_changed: false,
        fresh: #{},
        ways: (),
        way_at: (),
    };
    for at in 0..run.counters.len() {
        if run.timers[at] && run.counters[at] >= 0 {
            run.counters[at] -= 1;
        }
    }
    let scripts = data.get("scripts");
    let groups = data.get("groups");
    for at in 0..scripts.len() {
        // Of the checks `run_map_script` makes, the one that ends most scripts, ahead of its call.
        if !run.active[at] {
            continue;
        }
        let script = scripts.at(at);
        let group = script.get("group");
        if script.get("subroutine") {
            continue;
        }
        if group != () && (!run.groups[group] || groups.at(group).get("subroutine")) {
            continue;
        }
        run.run_map_script(ctx, map, scripts, at, 0);
    }
    ctx.state.map_frame = run.frame + 1;
    ctx.state.map_active = run.active;
    ctx.state.map_next = run.next;
    ctx.state.map_groups = run.groups;
    ctx.state.map_counters = run.counters;
    ctx.state.map_timers = run.timers;
    ctx.state.map_flags = run.flags;
    ctx.state.map_regards = run.regards;
    // The kept units, as many as the map's teams the scripts name place, are written back only
    // by a frame that read and changed them (`map_kept`).
    if run.kept_changed {
        ctx.state.map_unit_ids = run.ids;
        ctx.state.map_team_starts = run.starts;
        ctx.state.map_name_holders = run.holders;
    }
}

// Runs the script of place `at` of `scripts`, `depth` subroutine calls deep, of the frame's run
// `this`, as
// `executeScript` runs one: one active, of the level of `difficulty`, the option's place among
// easy, normal and hard, whose frame of evaluation came, sets its next one its delay on, then runs
// its actions in order when its conditions hold, and is done then if it runs once, else its
// actions for false; an action of a kind the mode does not run does nothing. A subroutine's call
// runs in the action, so the actions live here, each level of calls one of Rhai's.
fn run_map_script(ctx, map, scripts, at, depth) {
    let script = scripts.at(at);
    let leveled = script.get("levels").at(ctx.params.difficulty);
    if !this.active[at] || !leveled || this.frame < this.next[at] {
        return;
    }
    let delay = script.get("delay_frames");
    if delay > 0 {
        this.next[at] = this.frame + delay;
    }
    let holds = this.map_conditions_hold(ctx, map, script.get("conditions"));
    let actions = if holds { script.get("actions") } else { script.get("actions_false") };
    let sounds = map.data.get("sounds");
    for step in 0..actions.len() {
        let action = actions.at(step);
        let params = action.get("params");
        switch action.get("kind") {
            // (`doNamedKill`)
            "named_kill" => {
                let unit = this.map_living(ctx, map, params.at(0));
                if unit != () {
                    ctx.kill(unit);
                }
            }
            // Of no source and no resistance (`doNamedDamage`).
            "named_damage" => {
                let unit = this.map_living(ctx, map, params.at(0));
                if unit != () {
                    ctx.damage(unit, "unresistable", params.at(1));
                }
            }
            // Gone with no death (`doNamedDelete`).
            "named_delete" => {
                let unit = this.map_living(ctx, map, params.at(0));
                if unit != () {
                    ctx.remove_unit(unit);
                }
            }
            // The money of its boxes, as the import counts them (`doSetWarehouseValue`).
            "warehouse_set_value" => {
                let unit = this.map_living(ctx, map, params.at(0));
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
            // (`setFlag`)
            "set_flag" => {
                this.flags[params.at(0)] = params.at(1);
            }
            // The script and the group of its name (`enableScript`, `disableScript`).
            "enable_script" => {
                this.enable_map_script(params.at(0), true);
            }
            "disable_script" => {
                this.enable_map_script(params.at(0), false);
            }
            // The group of its name, a subroutine and active, runs its scripts that are none,
            // else the script of its name, a subroutine, runs; a call past sixteen deep does
            // nothing (`callSubroutine`) (campaign.md, A subroutine runs as the frame does, to a
            // depth).
            "call_subroutine" => {
                if depth < 16 {
                    let places = params.at(0);
                    let group = places.get("group");
                    let called = places.get("script");
                    if group != () {
                        let entry = map.data.get("groups").at(group);
                        if entry.get("subroutine") && this.groups[group] {
                            for sub in entry.get("start")..entry.get("end") {
                                if !scripts.at(sub).get("subroutine") {
                                    this.run_map_script(ctx, map, scripts, sub, depth + 1);
                                }
                            }
                        }
                    } else if called != () && scripts.at(called).get("subroutine") {
                        this.run_map_script(ctx, map, scripts, called, depth + 1);
                    }
                }
            }
            // (`NO_OP`)
            "no_op" => {}
            // At the waypoint (`createUnitOnTeamAt`).
            "create_named_on_team_at_waypoint" => {
                this.make_map_unit(ctx, map, params.at(0), params.at(1), params.at(2), params.at(3));
            }
            "create_unnamed_on_team_at_waypoint" => {
                this.make_map_unit(ctx, map, (), params.at(0), params.at(1), params.at(2));
            }
            "team_delete" => {
                this.delete_map_team(ctx, params.at(0));
            }
            "team_merge_into_team" => {
                this.merge_map_teams(ctx, params.at(0), params.at(1));
            }
            // To the waypoint, as one group (`doMoveToWaypoint`).
            "move_team_to" => {
                map_move(ctx, this.map_team_units(ctx, params.at(0)), this.map_waypoint(ctx, params.at(1)));
            }
            // (`doNamedMoveToWaypoint`)
            "move_named_unit_to" => {
                let unit = this.map_living(ctx, map, params.at(0));
                let units = if unit == () { [] } else { [unit] };
                map_move(ctx, units, this.map_waypoint(ctx, params.at(1)));
            }
            // From the path's waypoint nearest the team's middle, as one group, or each unit on its
            // own draws; exactly or not, alike (`doTeamFollowWaypoints`) (campaign.md, A path is
            // ordered whole).
            "team_follow_waypoints" | "team_follow_waypoints_exact" => {
                this.follow_map_team(ctx, params);
            }
            // From the path's waypoint nearest the unit (`doNamedFollowWaypoints`).
            "named_follow_waypoints" | "named_follow_waypoints_exact" => {
                let unit = this.map_living(ctx, map, params.at(0));
                if unit != () {
                    let way = this.map_path_start(ctx, params.at(1).get("path"), unit.position);
                    this.follow_map_path(ctx, [unit], way);
                }
            }
            // (`groupIdle`, `aiIdle`)
            "team_stop" | "named_stop" => {
                map_order(ctx, this.map_units_of(ctx, map, params.at(0)), "stop");
            }
            // Each seeks the nearest enemy anywhere until another order (`aiHunt`).
            "team_hunt" | "named_hunt" => {
                map_order(ctx, this.map_units_of(ctx, map, params.at(0)), "hunt");
            }
            // Its units stop, then leave it (`doTeamStop`).
            "team_stop_and_disband" => {
                map_order(ctx, this.map_team_units(ctx, params.at(0)), "stop");
                this.disband_map_team(ctx, params.at(0));
            }
            // Each unit of each player a person plays (`setUnitsShouldIdleOrResume`).
            "idle_all_units" => {
                for player in ctx.players {
                    if player.is_held && !player.is_bot {
                        map_order(ctx, player.units, "stop");
                    }
                }
            }
            // Each unit where it stands (`aiGuardPosition`).
            "team_guard" | "named_guard" => {
                for unit in this.map_units_of(ctx, map, params.at(0)) {
                    map_guard(ctx, [unit], unit.position);
                }
            }
            // As one group (`groupGuardPosition`).
            "team_guard_position" => {
                let at = this.map_waypoint(ctx, params.at(1));
                if at != () {
                    map_guard(ctx, this.map_team_units(ctx, params.at(0)), at);
                }
            }
            // Where the unit stands as the action runs (`groupGuardObject`) (campaign.md, A guard of
            // a unit keeps its place).
            "team_guard_object" => {
                let unit = this.map_living(ctx, map, params.at(1));
                if unit != () {
                    map_guard(ctx, this.map_team_units(ctx, params.at(0)), unit.position);
                }
            }
            // (`groupAttackObject`, `aiAttackObject`)
            "team_attack_named" | "named_attack_named" => {
                let units = this.map_units_of(ctx, map, params.at(0));
                map_attack(ctx, units, this.map_living(ctx, map, params.at(1)));
            }
            // The victim's unit nearest the attackers' middle (`groupAttackTeam`) (campaign.md, An
            // attack of a team takes its nearest unit).
            "team_attack_team" | "named_attack_team" => {
                let units = this.map_units_of(ctx, map, params.at(0));
                if !units.is_empty() {
                    let victims = this.map_team_units(ctx, params.at(1));
                    map_attack(ctx, units, map_nearest(victims, map_middle(units)));
                }
            }
            // A transport's or a building's, alike (`groupEnter`, `aiEnter`).
            "team_enter_named" | "named_enter_named" | "team_garrison_specific_building"
                | "named_garrison_specific_building" => {
                let into = this.map_living(ctx, map, params.at(1));
                if into != () {
                    let units = this.map_units_of(ctx, map, params.at(0));
                    map_order(ctx, units, #{ enter: #{ target: #{ id: into.id } } });
                }
            }
            // The unit out of the building it holds (`doUnitExitBuilding`).
            "named_exit_building" => {
                let id = this.map_holder_id(ctx, map, params.at(0));
                let container = if id == () { () } else { ctx.container_of(id) };
                if container != () {
                    map_order(ctx, [container], #{ exit: #{ rider: #{ id: id } } });
                }
            }
            // Each of its units out of what it rides (`doTeamExitAllBuildings`).
            "team_exit_all_buildings" => {
                for rider in this.map_team_riders(ctx, params.at(0)) {
                    map_order(ctx, [rider.container], #{ exit: #{ rider: #{ id: rider.id } } });
                }
            }
            // The nearest buildings its player may garrison, filled in turn
            // (`doTeamGarrisonNearestBuilding`, `doUnitGarrisonNearestBuilding`).
            "team_garrison_nearest_building" | "named_garrison_nearest_building" => {
                garrison_nearest(ctx, this.map_units_of(ctx, map, params.at(0)));
            }
            // Each along the path from its waypoint nearest it, as a panic runs it (`doTeamPanic`).
            "team_panic" => {
                let path = params.at(1).get("path");
                for unit in this.map_team_units(ctx, params.at(0)) {
                    let way = this.map_path_start(ctx, path, unit.position);
                    this.follow_map_path(ctx, [unit], way);
                }
            }
            // Every rider out (`aiEvacuate`, `groupEvacuate`).
            "named_exit_all" | "team_exit_all" | "exit_specific_building" => {
                map_order(ctx, this.map_units_of(ctx, map, params.at(0)), "evacuate");
            }
            // How the first player regards the second, then the two teams' relation of both
            // regards, of two players of the map (`updatePlayerRelationTowardPlayer`) (campaign.md,
            // A side's regard is its own).
            "player_relates_player" => {
                let a = params.at(0).get("player");
                let b = params.at(1).get("player");
                if a != () && b != () && a != b {
                    this.relate_map_players(ctx, a, b, params.at(2));
                }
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
    if holds && script.get("one_shot") {
        this.active[at] = false;
    }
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
        // A unit is destroyed once it dies, or is gone once the map placed it or a script made
        // it; a name of no unit names none that existed (`evaluateNamedUnitDestroyed`).
        "named_destroyed" => {
            let named = params.at(0);
            let unit = this.map_holder(ctx, map, named);
            if unit != () {
                !this.map_fresh(unit.id) && !unit.is_alive
            } else {
                named.get("unit") != () || this.map_named_made(ctx, named)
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
        // (`evaluateFlag`)
        "flag" => this.flags[params.at(0)] == params.at(1),
        // A unit that lives (`evaluateNamedUnitExists`).
        "named_not_destroyed" => this.map_holds(ctx, map, params.at(0)),
        // A living unit of the player's (`evaluateNamedOwnedByPlayer`).
        "named_owned_by_player" => {
            let unit = this.map_living(ctx, map, params.at(0));
            let at = params.at(1).get("player");
            if unit == () || at == () {
                false
            } else {
                let owner = unit.owner;
                owner != () && owner == ctx.players[at]
            }
        }
        // A living unit whose last damage the player's side dealt (`evaluateNamedAttackedByPlayer`)
        // (04-capabilities/combat.md, A unit keeps whose damage was last).
        "named_attacked_by_player" => {
            let unit = this.map_living(ctx, map, params.at(0));
            let at = params.at(1).get("player");
            if unit == () || at == () {
                false
            } else {
                let by = unit.last_damaged_by;
                by != () && by == ctx.players[at]
            }
        }
        _ => false,
    }
}

// Sets how the player of place `a` regards the player of place `b`, `regard` the original's
// `Relationship` number, of the frame's run `this`, then the relation of their teams: hostile when
// either regards the other an enemy, friendly when either an ally and neither an enemy, and
// neutral else (campaign.md, A pair's relation is either side's, an enemy's first).
fn relate_map_players(ctx, a, b, regard) {
    let count = ctx.map.players.len();
    this.regards[a * count + b] = regard;
    let other = this.regards[b * count + a];
    let relation = if regard == 0 || other == 0 {
        Relation::Hostile
    } else if regard == 2 || other == 2 {
        Relation::Friendly
    } else {
        Relation::Neutral
    };
    let teams = [ctx.players[a].team, ctx.players[b].team];
    if teams[0] != teams[1] {
        ctx.set_relation(teams[0], teams[1], relation);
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

// The living unit that holds the name `named` gives, of the frame's run `this`, as `map_holder`
// finds it; `()` for one dead or gone, a name of no unit, or a unit made this frame, which spawns
// as the call ends and is read from the next (campaign.md, A made unit acts from the next frame).
fn map_living(ctx, map, named) {
    let unit = this.map_holder(ctx, map, named);
    if unit == () || this.map_fresh(unit.id) || !unit.is_alive { () } else { unit }
}

// Whether a living unit holds the name `named` gives, of the frame's run `this`, one made this
// frame among them.
fn map_holds(ctx, map, named) {
    let unit = this.map_holder(ctx, map, named);
    unit != () && (this.map_fresh(unit.id) || unit.is_alive)
}

// Whether the unit of the id `id` was made this frame, of the frame's run `this`.
fn map_fresh(id) {
    `${id}` in this.fresh
}

// The unit of the id `id`, of the frame's run `this`, living or dead: one made this frame as its
// spawn gave it, else as the match holds it; `()` once gone.
fn map_unit(ctx, id) {
    let made = this.fresh[`${id}`];
    if made != () { made } else { ctx.unit(id) }
}

// The unit that holds the name `named` gives, of the frame's run `this`, living or dead, as
// `getUnitNamed` finds it: the newest a script made of the name, else the one `map` placed of it;
// `()` for a name of no unit, or a unit gone (campaign.md, A name is its newest unit's).
fn map_holder(ctx, map, named) {
    let id = this.map_holder_id(ctx, map, named);
    if id == () { () } else { this.map_unit(ctx, id) }
}

// The id of the unit that holds the name `named` gives, of the frame's run `this`, as
// `map_holder` finds it, out of the world or not; `()` for a name of no unit.
fn map_holder_id(ctx, map, named) {
    this.map_kept(ctx);
    let made = this.holders[named.get("name")];
    if made >= 0 {
        return made;
    }
    let place = named.get("unit");
    if place == () { () } else { map.unit(place).id }
}

// Whether a script made a unit of the name `named` gives, of the frame's run `this`.
fn map_named_made(ctx, named) {
    this.map_kept(ctx);
    this.holders[named.get("name")] >= 0
}

// Reads into the frame's run `this`, once a frame and only a frame that asks, the kept units from
// the mode's state: their ids, each team's together, the teams in order, where each team's start,
// and the id of each name's newest unit a script made, -1 for none, so a frame that names none
// reads none, and no read walks a list but its own team's.
fn map_kept(ctx) {
    if this.ids == () {
        this.ids = ctx.state.map_unit_ids;
        this.starts = ctx.state.map_team_starts;
        this.holders = ctx.state.map_name_holders;
    }
}

// Moves each team's start past `team` by `by`, of the frame's run `this`.
fn map_shift_starts(team, by) {
    for at in (team + 1)..this.starts.len() {
        this.starts[at] += by;
    }
}

// The living units of the team `named` names, of the frame's run `this`, but those made this
// frame and those inside a container, out of the world, which stay its; none for a name of no
// team. Its units gone it drops, as they are no team's.
fn map_team_units(ctx, named) {
    this.map_kept(ctx);
    let team = named.get("team");
    if team == () {
        return [];
    }
    let units = [];
    let at = this.starts[team];
    while at < this.starts[team + 1] {
        let id = this.ids[at];
        if this.map_fresh(id) {
            at += 1;
            continue;
        }
        let unit = ctx.unit(id);
        if unit == () {
            if ctx.container_of(id) == () {
                this.ids.remove(at);
                this.map_shift_starts(team, -1);
                this.kept_changed = true;
            } else {
                at += 1;
            }
            continue;
        }
        if unit.is_alive {
            units.push(unit);
        }
        at += 1;
    }
    units
}

// Each unit of the team `named` names that rides inside a container, of the frame's run `this`,
// with the container: `#{ id, container }`; none for a name of no team.
fn map_team_riders(ctx, named) {
    this.map_kept(ctx);
    let team = named.get("team");
    if team == () {
        return [];
    }
    let riders = [];
    for at in this.starts[team]..this.starts[team + 1] {
        let id = this.ids[at];
        if !this.map_fresh(id) && ctx.unit(id) == () {
            let container = ctx.container_of(id);
            if container != () {
                riders.push(#{ id: id, container: container });
            }
        }
    }
    riders
}

// Takes the units of the team `team` off it, of the frame's run `this`, but those `kept`, as they
// join their player's own.
fn map_leave_team(team, kept) {
    let start = this.starts[team];
    let len = this.starts[team + 1] - start;
    if len == 0 {
        return;
    }
    this.ids.splice(start, len, kept);
    this.map_shift_starts(team, kept.len() - len);
    this.kept_changed = true;
}

// Makes a unit of the frame's run `this`, as `createUnitOnTeamAt` makes one: of the type `of_type`
// names on the team `team` names, of the name `named` names unless `()`, at the waypoint `way`
// names, its team's player's, or of no player for a team of the neutral side; none while a living
// unit holds the name, of a type, a team or a waypoint the map has none of, or past the 16,384
// units the run keeps. It stands at the room nearest the point within 8 cells of 10, as the
// original's stand where they are put and push apart (campaign.md, A made unit takes the room
// nearest its point).
fn make_map_unit(ctx, map, named, of_type, team_named, way) {
    this.map_kept(ctx);
    let unit_type = of_type.get("unit_type");
    let team = team_named.get("team");
    let at = this.map_waypoint(ctx, way);
    if unit_type == () || team == () || at == () || this.ids.len() >= 16384 {
        return;
    }
    if named != () && this.map_holds(ctx, map, named) {
        return;
    }
    let entry = map.data.get("teams").at(team);
    let player = entry.get("player");
    let room = ctx.room_near(unit_type, at, 10, 8);
    if room == () {
        return;
    }
    let unit = if player == () {
        ctx.spawn_unit(unit_type, entry.get("team"), room)
    } else {
        ctx.spawn_unit(unit_type, entry.get("team"), room, ctx.players[player])
    };
    this.ids.insert(this.starts[team + 1], unit.id);
    this.map_shift_starts(team, 1);
    if named != () {
        this.holders[named.get("name")] = unit.id;
    }
    this.fresh[`${unit.id}`] = unit;
    this.kept_changed = true;
}

// Its living units gone, with no death, of the team `named` names, of the frame's run `this`, and
// off the team at once, so no later action of the frame takes them again (`Team::deleteTeam`); one
// made this frame, which has not spawned, stays.
fn delete_map_team(ctx, named) {
    let team = named.get("team");
    if team == () {
        return;
    }
    for unit in this.map_team_units(ctx, named) {
        ctx.remove_unit(unit);
    }
    let made = [];
    for at in this.starts[team]..this.starts[team + 1] {
        if this.map_fresh(this.ids[at]) {
            made.push(this.ids[at]);
        }
    }
    this.map_leave_team(team, made);
}

// Its units join the team `into` names, of the frame's run `this`, each of its own player still,
// those of the team `from` names (`doMergeTeamIntoTeam`) (campaign.md, A merge keeps each unit's
// player).
fn merge_map_teams(ctx, from, into) {
    this.map_kept(ctx);
    let from = from.get("team");
    let into = into.get("team");
    if from == () || into == () || from == into {
        return;
    }
    let start = this.starts[from];
    let len = this.starts[from + 1] - start;
    if len == 0 {
        return;
    }
    let moved = this.ids.extract(start, len);
    this.map_leave_team(from, []);
    this.ids.splice(this.starts[into + 1], 0, moved);
    this.map_shift_starts(into, len);
}

// Takes the units of the team `named` names off it, of the frame's run `this`, as they join their
// player's own (`doTeamStop`).
fn disband_map_team(ctx, named) {
    this.map_kept(ctx);
    let team = named.get("team");
    if team != () {
        this.map_leave_team(team, []);
    }
}

// Orders the units of the team `params` names, of the frame's run `this`, along the path it names
// from its waypoint nearest their middle, as one group when it says so, else each on its own
// draws.
fn follow_map_team(ctx, params) {
    let units = this.map_team_units(ctx, params.at(0));
    if units.is_empty() {
        return;
    }
    let way = this.map_path_start(ctx, params.at(1).get("path"), map_middle(units));
    if params.at(2) {
        this.follow_map_path(ctx, units, way);
    } else {
        for unit in units {
            this.follow_map_path(ctx, [unit], way);
        }
    }
}

// The living units the param `named` names, of the frame's run `this`: a team's, or a named unit
// alone; none for a name of no unit or no team.
fn map_units_of(ctx, map, named) {
    if named.get("team") != () {
        return this.map_team_units(ctx, named);
    }
    let unit = this.map_living(ctx, map, named);
    if unit == () { [] } else { [unit] }
}

// Orders `units` into the buildings their first's player may garrison, nearest to it first, as
// `canPlayerGarrison` lets a player into a structure whose entry gives it its riders' side, its
// own or a neutral one that holds none: each building the infantry in turn while its room left
// holds the next, a unit it cannot take passed over, as `doTeamGarrisonNearestBuilding` passes
// over one not of `INFANTRY` or of `NO_GARRISON`; a leader of `MONEY_HACKER` takes its player's
// internet centers in their place.
fn garrison_nearest(ctx, units) {
    if units.is_empty() {
        return;
    }
    let leader = units[0];
    let far = ctx.map.min.distance_to(ctx.map.max);
    let found = [];
    if leader.has_tag("money_hacker") {
        for building in ctx.find(leader, leader.position, far, "allies:internet_center") {
            if building.owner == leader.owner {
                found.push(building);
            }
        }
    } else {
        for building in ctx.find(leader, leader.position, far, "allies:structure") {
            if building.owner == leader.owner && building.is_garrison {
                found.push(building);
            }
        }
        for building in ctx.find(leader, leader.position, far, "neutrals:structure") {
            if building.is_garrison && building.passengers.is_empty() {
                found.push(building);
            }
        }
    }
    let near = [];
    for building in found {
        near.push(#{ unit: building, to: leader.position.distance_to(building.position) });
    }
    near.sort(|a, b| if a.to < b.to { -1 } else if a.to > b.to { 1 } else { 0 });
    let next = 0;
    for building in near {
        let left = building.unit.room;
        while left != () && left > 0 {
            if next >= units.len() {
                return;
            }
            let unit = units[next];
            next += 1;
            let takes = building.unit.room_of(unit);
            if unit.has_tag("infantry") && !unit.has_tag("no_garrison") && takes != () {
                if takes > left {
                    next -= 1;
                    break;
                }
                map_order(ctx, [unit], #{ enter: #{ target: #{ id: building.unit.id } } });
                left -= takes;
            }
        }
    }
}

// Orders `units` the orders `orders`; nothing for no unit.
fn map_order(ctx, units, orders) {
    if !units.is_empty() {
        ctx.order(units, #{ orders: orders });
    }
}

// Orders `units` to guard `point`, as one group, taking every target.
fn map_guard(ctx, units, point) {
    map_order(ctx, units, #{ guard: #{ at: [point.x, point.z], targets: "all" } });
}

// Orders `units` to attack `target`; nothing for no target.
fn map_attack(ctx, units, target) {
    if target != () {
        map_order(ctx, units, #{ attack: #{ target: #{ id: target.id } } });
    }
}

// The unit of `units` nearest `point` on the ground plane, the first of a tie; `()` of none.
fn map_nearest(units, point) {
    let best = ();
    let least = 0;
    for unit in units {
        let x = unit.position.x - point.x;
        let z = unit.position.z - point.z;
        let distance = x * x + z * z;
        if best == () || distance < least {
            best = unit;
            least = distance;
        }
    }
    best
}

// Orders `units` to walk to `point`, as one group; nothing for no unit or no point.
fn map_move(ctx, units, point) {
    if !units.is_empty() && point != () {
        ctx.order(units, #{ orders: #{ move: #{ to: [point.x, point.z] } } });
    }
}

// The point of the waypoint `named` names, of the frame's run `this`; `()` for a name of none.
fn map_waypoint(ctx, named) {
    let at = named.get("waypoint");
    if at == () {
        return ();
    }
    this.map_ways(ctx);
    this.ways[at].position
}

// Reads the map's waypoints into the frame's run `this` once a frame, in order, and the place of
// each by its marker's name.
fn map_ways(ctx) {
    if this.ways != () {
        return;
    }
    this.ways = ctx.map.markers("waypoint");
    this.way_at = #{};
    for at in 0..this.ways.len() {
        this.way_at[this.ways[at].name] = at;
    }
}

// The waypoint of the path `label` nearest `from` on the ground plane, the first of a tie, as
// `getClosestWaypointOnPath` finds it, of the frame's run `this`; `()` for a path of none.
fn map_path_start(ctx, label, from) {
    this.map_ways(ctx);
    let best = ();
    let least = 0;
    for way in this.ways {
        let labels = way.params["labels"] ?? [];
        if labels.contains(label) {
            let x = way.position.x - from.x;
            let z = way.position.z - from.z;
            let distance = x * x + z * z;
            if best == () || distance < least {
                best = way;
                least = distance;
            }
        }
    }
    best
}

// Orders `units` along a path from the waypoint `way`, of the frame's run `this`: to it, then on to
// a link of each waypoint, drawn among those but the one back to the waypoint it came from, as
// `AIFollowWaypointPathState` takes one, until a waypoint of no other link; at most 64 waypoints,
// as the skirmish AI's follow, nothing for no waypoint (campaign.md, A path is ordered whole).
fn follow_map_path(ctx, units, way) {
    if way == () {
        return;
    }
    ctx.order(units, #{ orders: #{ move: #{ to: [way.position.x, way.position.z] } } });
    let prior = "";
    let at = way;
    for step in 1..64 {
        let links = [];
        for link in at.params["links"] ?? [] {
            if link != prior && link in this.way_at {
                links.push(link);
            }
        }
        if links.is_empty() {
            return;
        }
        prior = at.name;
        at = this.ways[this.way_at[links[map_draw(ctx, 0, links.len() - 1)]]];
        ctx.order(units, #{ orders: #{ waypoint: #{ to: [at.position.x, at.position.z] } } });
    }
}

// The middle of `units`' positions on the ground plane, as `Team::getEstimateTeamPosition` and
// the follow's center take it.
fn map_middle(units) {
    let x = num(0);
    let z = num(0);
    for unit in units {
        x += unit.position.x;
        z += unit.position.z;
    }
    vector(x / units.len(), 0, z / units.len())
}
