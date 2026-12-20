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
    if !ctx.map.players.is_empty() {
        hold_solo_bonuses(ctx, true);
    }
    start_map_units(ctx);
    start_map_scripts(ctx);
}

// Gives each unit the map places what its params say: the modifiers of its flags, the life its own
// most health adds (campaign.md, A map's object holds its own most health), its own sight and
// watch (campaign.md, A map's object sees by its own range), the levels it gains on a track, and, a tick
// on, once its stats give its most, its life, a share of that most (campaign.md, A placed unit's
// state is its params).
fn start_map_units(ctx) {
    let wounded = false;
    for placed in ctx.map.units {
        let params = placed.params;
        if params.is_empty() {
            continue;
        }
        let unit = placed.unit;
        for modifier in params.get("modifiers") ?? [] {
            ctx.add_modifier(unit, modifier);
        }
        let gain = params.get("life_gain");
        if gain != () {
            ctx.add_modifier(unit, "placed_life", #{ life_gain: gain });
        }
        let sight = params.get("sight");
        if sight != () {
            ctx.set_sight(unit, sight);
        }
        let watch = params.get("watch");
        if watch != () {
            ctx.set_watch(unit, watch);
        }
        if params.get("life") != () {
            wounded = true;
        }
        let track = params.get("track");
        if track != () {
            ctx.add_levels(unit, track, params.get("levels"));
        }
        let stance = params.get("stance");
        if stance != () && takes_mood(unit.owner) {
            ctx.set_stance(unit.id, stance);
        }
    }
    if wounded {
        ctx.after("placed_lives", 0);
    }
}

// Sets each placed unit of a `life` param that is still about to that share of its most, as
// `ActiveBody::setInitialHealth` takes it of the most `setMaxHealth` set before.
fn set_placed_lives(ctx) {
    for placed in ctx.map.units {
        let life = placed.params.get("life");
        let unit = placed.unit;
        if life != () && unit != () {
            ctx.set_pool(unit, "life", unit.pool_max("life") * life);
        }
    }
}

// Whether the units of `player`, `()` for none, hold a mood: a computer's, as a person's units have
// none (`AIUpdateInterface::getMoodMatrixValue`) (campaign.md, A unit's mood is a stance).
fn takes_mood(player) {
    player == () || !player.is_held || player.is_bot
}

// Gives each player of a map that declares its players the modifier of the map's difficulty, a
// person's or an AI's, or takes it, as `Object::setReceivingDifficultyBonus` gives and takes each
// object its player's (campaign.md, A difficulty's bonuses are a player's modifier).
fn hold_solo_bonuses(ctx, held) {
    let level = ["easy", "normal", "hard"][ctx.params.difficulty];
    for player in ctx.players {
        let side = if player.is_held && !player.is_bot { "person" } else { "ai" };
        if held {
            ctx.add_player_modifier(player, `solo_${side}_${level}`);
            continue;
        }
        for side in ["person", "ai"] {
            ctx.remove_player_modifier(player, `solo_${side}_${level}`);
        }
    }
}

// Gives `unit` the modifier `modifier`, or takes it, so it holds it once while `held` says so.
fn hold_modifier(ctx, unit, modifier, held) {
    let holds = unit.modifier(modifier);
    if held && holds == () {
        ctx.add_modifier(unit, modifier);
    } else if !held && holds != () {
        ctx.remove_modifier(holds);
    }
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
// as `map_kept` reads them, at first those the map places on its teams the scripts name, and each
// name's newest unit a script made, none (campaign.md, A team is its prototype's newest
// instance); and whether each type of the file's lists is in its own, none at first (campaign.md,
// A list of types is filled as its scripts run). A map of no script sets no timer.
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
    ctx.state.map_sleeping = [];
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
    ctx.state.map_teams_apart = [];
    ctx.state.map_override_pairs = [];
    ctx.state.map_override_regards = [];
    // Of each team, the instance the load makes: a singleton's, inactive, as `initTeam` makes it,
    // and one of placed units or a player's own, active, whose creation's script runs, as the
    // load's `setActive` sets it created.
    let ids = [];
    let starts = [0];
    let slots = [0];
    let states = [];
    let players = [];
    let teams = data.get("teams") ?? [];
    for team in 0..teams.len() {
        let entry = teams.at(team);
        players.push(entry.get("player") ?? -1);
        let places = entry.get("units");
        for at in 0..places.len() {
            let unit = ctx.map.unit(places.at(at)).unit;
            if unit != () {
                ids.push(unit.id);
            }
        }
        if places.len() > 0 || entry.get("kept") == true {
            starts.push(ids.len());
            states.push(1 | 2);
        } else if entry.get("singleton") == true {
            starts.push(ids.len());
            states.push(0);
        }
        slots.push(states.len());
    }
    let holders = [];
    holders.pad(data.get("names") ?? 0, -1);
    let listed = [];
    let lists = data.get("lists") ?? [];
    for at in 0..lists.len() {
        listed.pad(listed.len() + lists.at(at).get("types").len(), false);
    }
    let ai = data.get("ai");
    if ai != () {
        start_map_ai(ctx, ai, data.get("teams"));
    }
    ctx.state.map_unit_ids = ids;
    ctx.state.map_team_starts = starts;
    ctx.state.map_team_slots = slots;
    ctx.state.map_team_states = states;
    ctx.state.map_teams_created = states.contains(3);
    ctx.state.map_team_players = players;
    ctx.state.map_name_holders = holders;
    ctx.state.map_listed = listed;
    let ends = [];
    ends.pad(data.get("sounds").len(), 0);
    ctx.state.map_sound_ends = ends;
    let camera = data.get("camera");
    if camera != () {
        ctx.move_camera(camera_table(camera));
    }
    // A map of players plays only the music its scripts set (`doMusicTrackChange`), and shows its
    // sky only while they draw it (`W3DDisplay::reset`).
    if rows != () {
        ctx.stop_music(0);
        ctx.set_stage(#{ sky: false });
    }
    ctx.every("map_scripts", 1);
}

fn on_timer(ctx, name, data) {
    if name == "map_scripts" {
        run_map_scripts(ctx);
    } else if name == "placed_lives" {
        set_placed_lives(ctx);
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
        sleeping: ctx.state.map_sleeping,
        groups: ctx.state.map_groups,
        counters: ctx.state.map_counters,
        timers: ctx.state.map_timers,
        flags: ctx.state.map_flags,
        regards: ctx.state.map_regards,
        apart: (),
        pairs: (),
        overrides: (),
        overridden: false,
        ids: (),
        own: (),
        others: #{},
        starts: (),
        slots: (),
        states: (),
        team_players: (),
        holders: (),
        conds: [],
        nexts: [],
        calling: (),
        kept_changed: false,
        fresh: #{},
        unhurt: #{},
        ways: (),
        way_at: (),
        areas: (),
        lists: #{},
        listed: (),
        ends: ctx.state.map_sound_ends,
        music: ctx.state.map_music,
        music_from: ctx.state.map_music_from,
        camera_ends: (),
        runs: [],
        runs_held: !ctx.state.map_runs.is_empty(),
        unit: (),
        busy: #{},
        tunnelers: #{},
        tunnelers_held: !ctx.state.map_tunnel_guards.is_empty(),
        queue: (),
    };
    if run.runs_held {
        run.runs = map_sequences(ctx);
    }
    if run.tunnelers_held {
        run.tunnelers = map_tunnelers(ctx);
    }
    let scripts = data.get("scripts");
    if ctx.state.map_teams_created {
        run.create_map_teams(ctx, map, scripts);
    }
    if ctx.state.map_frozen {
        map_freeze(ctx);
    }
    if ctx.state.map_deliveries.len() > 0 {
        run.deliver_map_teams(ctx);
    }
    if run.frame % 15 == 0 && !run.tunnelers.is_empty() {
        run.guard_map_tunnels(ctx);
    }
    for at in 0..run.counters.len() {
        if run.timers[at] && run.counters[at] >= 0 {
            run.counters[at] -= 1;
        }
    }
    let groups = data.get("groups");
    for at in 0..scripts.len() {
        // Of the checks `run_map_script` makes, those that end most scripts, ahead of its call.
        if !run.active[at] || run.frame < run.next[at] {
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
        run.run_map_script(ctx, map, scripts, at, 0, ());
    }
    if run.ids != () {
        run.update_map_teams(ctx);
    }
    if !run.runs.is_empty() {
        run.run_map_sequences(ctx, map, scripts);
    }
    // A side's `AIPlayer` updates after the scripts of its frame, when it is due, as its state
    // keeps the frame one past; the instances its recruits leave empty go at the next frame's end.
    let due = ctx.state.map_ai_due;
    if run.queue != () || due > 0 && run.frame >= due - 1 {
        run.run_map_teams(ctx, map, scripts);
    }
    run.keep_map_runs(ctx);
    ctx.state.map_frame = run.frame + 1;
    ctx.state.map_active = run.active;
    ctx.state.map_next = run.next;
    ctx.state.map_sleeping = run.sleeping;
    ctx.state.map_groups = run.groups;
    ctx.state.map_counters = run.counters;
    ctx.state.map_timers = run.timers;
    ctx.state.map_flags = run.flags;
    ctx.state.map_regards = run.regards;
    if run.overridden {
        ctx.state.map_teams_apart = run.apart;
        ctx.state.map_override_pairs = run.pairs;
        ctx.state.map_override_regards = run.overrides;
    }
    ctx.state.map_sound_ends = run.ends;
    ctx.state.map_music = run.music;
    ctx.state.map_music_from = run.music_from;
    if run.camera_ends != () {
        ctx.state.map_camera_ends = run.camera_ends;
    }
    // The kept units, as many as the map's teams the scripts name place, are written back only
    // by a frame that read and changed them (`map_kept`).
    if run.kept_changed {
        ctx.state.map_teams_created = run.states.some(|state| (state & 2) != 0);
        ctx.state.map_unit_ids = run.ids;
        ctx.state.map_team_starts = run.starts;
        ctx.state.map_team_slots = run.slots;
        ctx.state.map_team_states = run.states;
        ctx.state.map_team_players = run.team_players;
        ctx.state.map_name_holders = run.holders;
    }
    if run.listed != () {
        ctx.state.map_listed = run.listed;
    }
    if data.get("ai") != () {
        learn_map_skills(ctx);
    }
    let ai = data.get("ai");
    if ai != () && ai.get("bases") != () {
        run_map_bases(ctx, ai, run.frame);
    }
}

// Of each computer side whose points changed since it last looked, each perk of its skill set it
// lacks, in the set's order, learned as it may, as `AIPlayer::doUpgradesAndSkills` buys its
// sciences each frame: from the set a script selected, else the first, as a side of no skirmish
// takes, none of a set its faction lacks (campaign.md, A side buys its skill set).
fn learn_map_skills(ctx) {
    let points = ctx.state.map_ai_points;
    let changed = false;
    for at in 0..points.len() {
        let player = ctx.players[at];
        if !player.is_bot {
            continue;
        }
        let held = player.perk_points;
        if held == points[at] {
            continue;
        }
        points[at] = held;
        changed = true;
        let chosen = ctx.chosen(player, "faction");
        if held == 0 || chosen.is_empty() {
            continue;
        }
        let sets = ctx.params[`skill_sets_${chosen[0]}`] ?? [];
        let pick = ctx.state.map_ai_skillsets[at];
        // An out of the original's five takes the first (`doUpgradesAndSkills`).
        if pick < 0 || pick > 4 {
            pick = 0;
        }
        if pick >= sets.len() {
            continue;
        }
        for perk in ctx.params[sets[pick]] {
            if !player.has_perk(perk) {
                ctx.learn_perk(player, perk);
            }
        }
    }
    if changed {
        ctx.state.map_ai_points = points;
    }
}

// What the map's computer sides play by, of `ai` and the map's `teams`, `()` for none, as
// `AIPlayer::newMap` leaves it: their build lists, as `start_map_bases` keeps them; each side's
// units' construction barred, as `AIPlayer` bars it, which a script allows, its delay before it
// fills its orders none and its team timer 2 frames, as the original's, both to run once it may,
// and its seconds between teams `TeamSeconds`, whole; and each team's production priority its
// own, and its conditions' next read due at once (campaign.md, A side builds and recruits its
// teams; campaign.md, A side builds the team its conditions call for).
fn start_map_ai(ctx, ai, teams) {
    let entries = ai.get("bases");
    if entries != () {
        start_map_bases(ctx, entries);
    }
    let count = ctx.players.len();
    let on = [];
    on.pad(count, false);
    ctx.state.map_units_on = on;
    let next = [];
    next.pad(count, 0);
    ctx.state.map_ai_next = next;
    let timer = [];
    timer.pad(count, 2);
    ctx.state.map_ai_timer = timer;
    let seconds = [];
    seconds.pad(count, ai.get("values").get("team_s").floor());
    ctx.state.map_ai_seconds = seconds;
    let priority = [];
    let count = if teams == () { 0 } else { teams.len() };
    for team in 0..count {
        let of = teams.at(team).get("ai");
        priority.push(if of == () { 0 } else { of.get("priority") });
    }
    ctx.state.map_ai_priority = priority;
    let skillsets = [];
    skillsets.pad(ctx.players.len(), 0);
    ctx.state.map_ai_skillsets = skillsets;
    let points = [];
    points.pad(ctx.players.len(), -1);
    ctx.state.map_ai_points = points;
    let checks = [];
    checks.pad(count, 0);
    ctx.state.map_ai_checks = checks;
}

// The memory of the build lists' `entries`, as `AIPlayer::newMap` leaves them: each entry's
// building, the unit of its place standing at the start, else none; its builds left, -1 for no
// end; the frame its building fell at, the frame it was ordered at and its builder, none; each
// side's construction allowed, and its base pass due and ready at frame 1, as its `AIPlayer`'s
// `m_structureTimer` of 2 readies it and its `m_buildDelay` of 0 runs it then. The mode plays each
// side of a list a bot holds, a mission's computer side, whose bot has no start to play from
// (campaign.md, A side builds by its build list).
fn start_map_bases(ctx, entries) {
    let memory = [];
    let played = [];
    for at in 0..entries.len() {
        let entry = entries.at(at);
        let player = entry.get("player");
        if !played.contains(player) && ctx.players[player].is_bot {
            played.push(player);
            ctx.play_player(ctx.players[player]);
        }
        let place = entry.get("unit");
        let unit = if place != () { ctx.map.unit(place).unit };
        memory.push(if unit != () { unit.id } else { -1 });
        memory.push(entry.get("builds") ?? -1);
        memory.push(-1);
        memory.push(-1);
        memory.push(-1);
    }
    ctx.state.map_bases = memory;
    let off = [];
    off.pad(ctx.players.len(), false);
    ctx.state.map_bases_off = off;
    let next = [];
    next.pad(ctx.players.len(), 1);
    ctx.state.map_base_next = next;
    ctx.state.map_base_ready = next;
}

// Runs the base pass of the side of `owner`, one the mode plays, at the next frame of the map's
// scripts it is ready at, as `AIPlayer::onStructureProduced` sets `m_buildDelay` to 0; and, as
// `onUnitProduced` of a dozer sets `m_structureTimer` to 1 too, of `readies`, at the next frame,
// ready then. Of a side whose base is barred, its frames left from the frame it is allowed again
// (campaign.md, A side builds by its build list).
fn map_base_soon(ctx, owner, readies) {
    let next = ctx.state.map_base_next;
    if owner == () || !owner.is_bot || owner.player_slot >= next.len() {
        return;
    }
    let player = owner.player_slot;
    let ready = ctx.state.map_base_ready;
    let from = if ctx.state.map_bases_off[player] { 0 } else { ctx.state.map_frame };
    if readies {
        ready[player] = min(ready[player], from);
        ctx.state.map_base_ready = ready;
    }
    next[player] = min(next[player], max(ready[player], from));
    ctx.state.map_base_next = next;
}

// Bars `player`'s side from building its base or allows it again, by `barred`, of the frame's run
// `this`, as `Player::setCanBuildBase`: its base pass and its readiness run only while it may, as
// `AIPlayer::doBaseBuilding` counts them down, so each is kept as the frame it comes at while it
// may, and as the frames it has left while not (campaign.md, A side builds by its build list).
fn map_bases_paused(ctx, player, barred) {
    let off = ctx.state.map_bases_off;
    if player >= off.len() || off[player] == barred {
        return;
    }
    off[player] = barred;
    ctx.state.map_bases_off = off;
    let next = ctx.state.map_base_next;
    let ready = ctx.state.map_base_ready;
    if barred {
        next[player] = max(next[player] - this.frame, 0);
        ready[player] = max(ready[player] - this.frame, 0);
    } else {
        next[player] = this.frame + next[player];
        ready[player] = this.frame + ready[player];
    }
    ctx.state.map_base_next = next;
    ctx.state.map_base_ready = ready;
}

// A pass of the bases of the map's sides the mode plays that may build theirs and whose pass is
// due at `frame`, of the build lists of `ai`, as each side's `AIPlayer` builds its base
// (`doBaseBuilding`, `processBaseBuilding`) (campaign.md, A side builds by its build list). Each
// entry of a side's list holds its building while its player owns it, else one of its type or of
// its hole's within a build's reach of its point that no entry holds, as an entry holds what it
// built and the GLA hole its building left; an entry that held one and holds none waits the
// rebuild delay. Then a site whose builder fell or stands idle is resumed by another
// (`aiResumeConstruction`), and the first entry with builds left and no building is built by its
// nearest idle builder that may build it, at the nearest place round its point where the build
// passes its placement, once a pass, as `buildStructureWithDozer` takes `findDozer`'s; an entry
// ordered waits 30 s for its site. A side that built is ready again, and due, after
// `StructureSeconds`, cut by `StructuresWealthyRate` or `StructuresPoorRate` by its money, a frame at
// least; any other, due 2 s on.
fn run_map_bases(ctx, ai, frame) {
    let off = ctx.state.map_bases_off;
    let next = ctx.state.map_base_next;
    let due = [];
    for player in 0..next.len() {
        due.push(!off[player] && frame >= next[player] && ctx.players[player].is_bot);
    }
    if !due.contains(true) {
        return;
    }
    let entries = ai.get("bases");
    let memory = ctx.state.map_bases;
    let delay = ai.get("values").get("rebuild_delay_s") * 30;
    // The original wiggles a place within 10 cells of 10 (`buildStructureWithDozer`); an entry
    // takes a building within the corners of that grid.
    let gap = 10;
    let steps = 5;
    let reach = 80;
    let owned = #{};
    let busy = #{};
    for at in 0..entries.len() {
        let builder = memory[at * 5 + 4];
        if builder >= 0 && due[entries.at(at).get("player")] {
            let unit = ctx.unit(builder);
            if unit != () && unit.is_alive && !ctx.is_idle(unit) {
                busy[`${builder}`] = true;
            }
        }
    }
    // Each entry keeps the building it holds while its player owns it; one that lost it notes
    // when.
    let held = #{};
    let needing = [];
    for at in 0..entries.len() {
        let player = entries.at(at).get("player");
        if !due[player] {
            continue;
        }
        let me = ctx.players[player];
        let key = `${player}`;
        if !(key in owned) {
            owned[key] = map_units_by_type(me.units);
        }
        let base = at * 5;
        let unit = if memory[base] >= 0 { ctx.unit(memory[base]) };
        if unit != () && unit.is_alive && unit.owner == me {
            held[`${unit.id}`] = true;
        } else {
            if memory[base] >= 0 {
                memory[base] = -1;
                memory[base + 2] = frame;
            }
            needing.push(at);
        }
    }
    // An entry with none takes a building of its type or its hole's within reach of its point
    // that no entry holds, the nearest pair first, as the original ties each building to the entry
    // that built it.
    let pairs = [];
    for at in needing {
        let entry = entries.at(at);
        let mine = owned[`${entry.get("player")}`];
        let point = ground_point(entry.get("point"));
        let hole = entry.get("hole");
        for unit_type in [entry.get("unit_type"), hole] {
            if unit_type == () {
                continue;
            }
            for unit in mine[unit_type] ?? [] {
                let x = unit.position.x - point.x;
                let z = unit.position.z - point.z;
                let distance = x * x + z * z;
                if distance <= reach * reach && !(`${unit.id}` in held) {
                    pairs.push(#{ distance: distance, at: at, unit: unit.id });
                }
            }
        }
    }
    pairs.sort(|a, b| if a.distance < b.distance { -1 } else if a.distance > b.distance { 1 }
        else if a.at != b.at { a.at - b.at } else { a.unit - b.unit });
    for pair in pairs {
        let base = pair.at * 5;
        if memory[base] < 0 && !(`${pair.unit}` in held) {
            held[`${pair.unit}`] = true;
            memory[base] = pair.unit;
            memory[base + 2] = -1;
        }
    }
    let built = #{};
    for at in 0..entries.len() {
        let entry = entries.at(at);
        let player = entry.get("player");
        let key = `${player}`;
        if !(key in owned) {
            continue;
        }
        let mine = owned[key];
        let base = at * 5;
        let unit_type = entry.get("unit_type");
        let action = `build_${unit_type}`;
        if memory[base] >= 0 {
            memory[base + 3] = -1;
            let unit = ctx.unit(memory[base]);
            let builder = memory[base + 4];
            if unit.site_progress != () && !(`${builder}` in busy) {
                let worker = map_base_builder(ctx, mine, action, unit.position, busy);
                if worker != () {
                    map_send(ctx, [worker], #{ build: #{ slot: action, target: #{ site: #{ id: unit.id } } } });
                    memory[base + 4] = worker.id;
                    busy[`${worker.id}`] = true;
                }
            }
            continue;
        }
        if key in built || memory[base + 1] == 0 {
            continue;
        }
        if memory[base + 2] >= 0 && frame < memory[base + 2] + delay {
            continue;
        }
        if memory[base + 3] >= 0 && frame < memory[base + 3] + 900 {
            continue;
        }
        let point = ground_point(entry.get("point"));
        let worker = map_base_builder(ctx, mine, action, point, busy);
        if worker == () {
            continue;
        }
        let near = #{ near: [point.x, point.z], gap: gap, steps: steps };
        let target = #{ point: #{ at: near, angle: entry.get("angle") } };
        map_send(ctx, [worker], #{ build: #{ slot: action, target: target } });
        memory[base + 2] = -1;
        memory[base + 3] = frame;
        memory[base + 4] = worker.id;
        if memory[base + 1] > 0 {
            memory[base + 1] -= 1;
        }
        busy[`${worker.id}`] = true;
        built[key] = true;
    }
    ctx.state.map_bases = memory;
    let values = ai.get("values");
    let ready = ctx.state.map_base_ready;
    for player in 0..due.len() {
        if !due[player] {
            continue;
        }
        if `${player}` in built {
            let frames = (values.get("structure_s") * 30).floor();
            let money = ctx.players[player].resource("money");
            if money < values.get("poor") {
                frames = (frames / values.get("structures_poor_rate")).floor();
            } else if money > values.get("wealthy") {
                frames = (frames / values.get("structures_wealthy_rate")).floor();
            }
            ready[player] = frame + max(frames, 1);
            next[player] = ready[player];
        } else {
            next[player] = frame + 60;
        }
    }
    ctx.state.map_base_ready = ready;
    ctx.state.map_base_next = next;
}

// `units` by their unit types.
fn map_units_by_type(units) {
    let by = #{};
    for unit in units {
        let unit_type = unit.unit_type;
        if unit_type in by {
            by[unit_type].push(unit);
        } else {
            by[unit_type] = [unit];
        }
    }
    by
}

// The builder of the player's units `mine`, by type, to start `action` at `point`, as
// `AIPlayer::findDozer` takes one: the nearest idle one that may start it and is not `busy` at
// another entry's build; `()` of none.
fn map_base_builder(ctx, mine, action, point, busy) {
    let best = ();
    let least = 0;
    for units in mine.values() {
        for unit in units {
            if `${unit.id}` in busy || !ctx.is_idle(unit) || !ctx.can_start(unit, action) {
                continue;
            }
            let x = unit.position.x - point.x;
            let z = unit.position.z - point.z;
            let distance = x * x + z * z;
            if best == () || distance < least {
                best = unit;
                least = distance;
            }
        }
    }
    best
}

// A unit a train made, `unit` of `producer`, which an order of a computer side's team may take, as
// `AIPlayer::onUnitProduced` hands it out: kept for the next pass of the teams, while any is
// queued, which runs while the queue holds a team, so none is kept past it; none of a producer
// gone, as no order trains there any more. Its side's pass runs at the next frame, and its base
// pass too once a dozer comes out.
fn on_unit_trained(ctx, unit, producer) {
    map_own_made(ctx, unit);
    if producer == () {
        return;
    }
    if unit.has_tag("dozer") {
        map_base_soon(ctx, producer.owner, true);
    }
    map_ai_soon(ctx, producer.owner);
    if ctx.state.map_ai_queue.is_empty() {
        return;
    }
    let trained = ctx.state.map_ai_trained;
    trained.push(unit.id);
    trained.push(producer.id);
    ctx.state.map_ai_trained = trained;
}

// A building `unit` completed, whose side's pass runs at the next frame, and its base pass at the
// next it is ready at, as `AIPlayer::onStructureProduced` cuts both delays.
fn on_site_complete(ctx, unit) {
    map_own_made(ctx, unit);
    map_base_soon(ctx, unit.owner, false);
    map_ai_soon(ctx, unit.owner);
}

// Gives `unit`, which its player made, its player's own team's set of target priorities and, of a
// computer's, its mood, as the unit starts on that team (`Player::getDefaultTeam`) and
// `Object::setTeam` takes its prototype's, before a team it joins later gives it its own: nothing
// in a match of no map's teams, or of no own team of its player.
fn map_own_made(ctx, unit) {
    let players = ctx.state.map_team_players;
    let owner = unit.owner;
    if players.is_empty() || owner == () {
        return;
    }
    let teams = ctx.map.data.get("teams");
    for team in 0..teams.len() {
        let entry = teams.at(team);
        if entry.get("kept") != true || players[team] != owner.player_slot {
            continue;
        }
        let sets = ctx.state.map_priority_sets;
        if team < sets.len() && sets[team] > 0 {
            ctx.give_target_priorities(unit.id, sets[team] - 1);
        }
        if takes_mood(owner) {
            ctx.set_stance(unit.id, entry.get("stance") ?? "normal");
        }
        return;
    }
}

// Runs the pass of the side of `owner`, one the mode plays, at the next frame of the map's scripts,
// as `onUnitProduced` and `onStructureProduced` set `m_teamDelay` to 0: of a side that may not
// build its units, at the first frame it may.
fn map_ai_soon(ctx, owner) {
    let on = ctx.state.map_units_on;
    if owner == () || !owner.is_bot || owner.player_slot >= on.len() {
        return;
    }
    let player = owner.player_slot;
    let frame = ctx.state.map_frame;
    let next = ctx.state.map_ai_next;
    next[player] = if on[player] { frame } else { 0 };
    ctx.state.map_ai_next = next;
    if on[player] {
        map_ai_due_by(ctx, frame);
    }
}

// Brings the frame the sides' pass is next due at to `frame`, when it is due later or at none, as
// the mode's state keeps it one past, 0 for none.
fn map_ai_due_by(ctx, frame) {
    let due = ctx.state.map_ai_due;
    if due == 0 || frame + 1 < due {
        ctx.state.map_ai_due = frame + 1;
    }
}

// Lets `player`'s side build its units or not, of the frame's run `this`, by `on`, as
// `Player::setCanBuildUnits`: its delay before it next fills its orders and its team timer run only
// while it may, as `AIPlayer::doTeamBuilding` counts them down, so each is kept as the frame it
// ends at while it may, and as the frames it has left while not, where a frame it ends at counts
// that frame (campaign.md, A side builds the team its conditions call for).
fn map_ai_paused(ctx, player, on) {
    let held = ctx.state.map_units_on;
    if player >= held.len() || held[player] == on {
        return;
    }
    held[player] = on;
    ctx.state.map_units_on = held;
    let next = ctx.state.map_ai_next;
    let timer = ctx.state.map_ai_timer;
    if on {
        next[player] = this.frame + max(next[player], 1) - 1;
        timer[player] = this.frame + timer[player] - 1;
        map_ai_due_by(ctx, this.frame);
    } else {
        next[player] = next[player] - this.frame + 1;
        timer[player] = timer[player] - this.frame + 1;
    }
    ctx.state.map_ai_next = next;
    ctx.state.map_ai_timer = timer;
}

// The teams the map's computer sides build and recruit, of `flat`, as `map_queue_flat` keeps them:
// each its instance, the frame it was queued at, whether it is ready, whether a script built it,
// whether it reinforces its instance, the unit it reinforces it by, -1 for none yet, and its
// orders, each its member's place among its team's, whether it is required, how many it needs and
// has, the factory training one, -1 for none, and the frame that factory was ordered at.
fn map_queue_read(flat) {
    let queue = [];
    let at = 0;
    while at < flat.len() {
        let count = flat[at + 6];
        let orders = [];
        for each in 0..count {
            let order = at + 7 + each * 6;
            orders.push(#{
                member: flat[order], required: flat[order + 1] != 0, need: flat[order + 2],
                done: flat[order + 3], factory: flat[order + 4], given: flat[order + 5],
            });
        }
        queue.push(#{
            instance: flat[at], made: flat[at + 1], ready: flat[at + 2] != 0,
            first: flat[at + 3] != 0, reinforces: flat[at + 4] != 0, unit: flat[at + 5],
            orders: orders, acting: false,
        });
        at += 7 + count * 6;
    }
    queue
}

// The queue `queue` as the mode's state keeps it, a list of integers `map_queue_read` reads.
fn map_queue_flat(queue) {
    let flat = [];
    for record in queue {
        flat.push(record.instance);
        flat.push(record.made);
        flat.push(if record.ready { 1 } else { 0 });
        flat.push(if record.first { 1 } else { 0 });
        flat.push(if record.reinforces { 1 } else { 0 });
        flat.push(record.unit);
        flat.push(record.orders.len());
        for order in record.orders {
            flat.push(order.member);
            flat.push(if order.required { 1 } else { 0 });
            flat.push(order.need);
            flat.push(order.done);
            flat.push(order.factory);
            flat.push(order.given);
        }
    }
    flat
}

// A pass of the teams the map's computer sides build and recruit, of the frame's run `this`, after
// its scripts, as each side's `AIPlayer::update` runs it: each unit a train made for a team joins
// it (`onUnitProduced`); a ready team is set active once its members idle, or 60 s after it was
// queued (`checkReadyTeams`); one built past its time is ready once its least is built and none
// trains, else its units go to its player's own team, and one all built is ready
// (`checkQueuedTeams`); and every 5 s of a side that may build its units, at once after a
// script's build and as its team timer ends, each order recruits what it can and trains the next
// of the rest, and a side whose timer ended picks a team to build (`doTeamBuilding`) (campaign.md,
// A side builds and recruits its teams; campaign.md, A side builds the team its conditions call
// for). It runs again at the next frame while a team is queued, else at the first frame a side's
// delay or timer ends.
fn run_map_teams(ctx, map, scripts) {
    this.map_kept(ctx);
    this.queue = this.queue ?? [];
    let trained = ctx.state.map_ai_trained;
    if !trained.is_empty() {
        ctx.state.map_ai_trained = [];
        let at = 0;
        while at + 1 < trained.len() {
            this.map_team_trained(ctx, map, trained[at], trained[at + 1]);
            at += 2;
        }
    }
    this.map_ready_teams(ctx, map, scripts);
    this.map_queued_teams(ctx, map, scripts);
    let on = ctx.state.map_units_on;
    for player in 0..on.len() {
        if !on[player] {
            continue;
        }
        // A timer that ends readies its side, whose delay ends with it.
        let timer = ctx.state.map_ai_timer[player];
        if timer != this.frame && this.frame < ctx.state.map_ai_next[player] {
            continue;
        }
        this.map_queue_units(ctx, map, player);
        if timer <= this.frame && this.map_select_team(ctx, map, scripts, player) {
            this.map_queue_units(ctx, map, player);
        }
        let next = ctx.state.map_ai_next;
        next[player] = this.frame + 150;
        ctx.state.map_ai_next = next;
    }
    ctx.state.map_ai_queue = map_queue_flat(this.queue);
    let due = -1;
    if !this.queue.is_empty() {
        due = this.frame + 1;
    } else {
        let next = ctx.state.map_ai_next;
        let timer = ctx.state.map_ai_timer;
        for player in 0..on.len() {
            if !on[player] {
                continue;
            }
            for frame in [next[player], timer[player]] {
                if frame > this.frame && (due < 0 || frame < due) {
                    due = frame;
                }
            }
        }
    }
    ctx.state.map_ai_due = due + 1;
}

// Gives the unit of the id `id` the factory of the id `factory` trained to the first order of a
// team being built that awaits its type there, of the frame's run `this`, and sends it to the
// team's home; a reinforcement's is the unit it reinforces its team by (`onUnitProduced`).
fn map_team_trained(ctx, map, id, factory) {
    let unit = ctx.unit(id);
    if unit == () {
        return;
    }
    let teams = map.data.get("teams");
    for at in 0..this.queue.len() {
        let record = this.queue[at];
        if record.ready {
            continue;
        }
        let team = this.map_team_of(record.instance);
        let members = teams.at(team).get("members");
        for each in 0..record.orders.len() {
            let order = record.orders[each];
            if order.factory != factory || order.done >= order.need
                || members.at(order.member).get("unit_type") != unit.unit_type {
                continue;
            }
            this.queue[at].orders[each].done += 1;
            this.queue[at].orders[each].factory = -1;
            if record.reinforces {
                this.queue[at].unit = id;
            }
            this.map_take(ctx, team, record.instance, id);
            this.map_move(ctx, [unit], this.map_team_home(ctx, teams.at(team)));
            return;
        }
    }
}

// Starts each ready team, of the frame's run `this`, once each living member idles, any of them
// for a team whose conditions act, or 60 s after it was queued: a reinforcement's unit joins its
// team, and another team is set active (`checkReadyTeams`).
fn map_ready_teams(ctx, map, scripts) {
    let teams = map.data.get("teams");
    let kept = [];
    for record in this.queue {
        if !record.ready {
            kept.push(record);
            continue;
        }
        let all = true;
        let any = false;
        let joins = ();
        if record.reinforces {
            joins = if record.unit < 0 { () } else { ctx.unit(record.unit) };
            if joins != () && joins.is_alive {
                all = this.map_idles(ctx, joins.id, joins);
                any = all;
            }
        } else {
            for at in this.starts[record.instance]..this.starts[record.instance + 1] {
                let id = this.ids[at];
                let unit = ctx.unit(id);
                if unit == () || !unit.is_alive {
                    continue;
                }
                if this.map_idles(ctx, id, unit) {
                    any = true;
                } else {
                    all = false;
                }
            }
        }
        if any && this.map_acts(scripts, teams.at(this.map_team_of(record.instance))) != () {
            all = true;
        }
        if !all && record.made + 1800 >= this.frame {
            kept.push(record);
            continue;
        }
        if !record.reinforces {
            this.map_activate(record.instance);
        } else if joins != () && joins.is_alive {
            this.map_rejoin(ctx, record.instance, joins);
        }
    }
    this.queue = kept;
}

// The script whose actions a team of `entry` runs as it is built and while its members idle, of
// `scripts`, one that has actions; `()` for none (`m_executeActions`).
fn map_acts(scripts, entry) {
    let ai = entry.get("ai");
    if ai == () || ai.get("acts") != true || ai.get("condition") == () {
        return ();
    }
    let script = scripts.at(ai.get("condition"));
    if script.get("actions").len() == 0 { () } else { script }
}

// Runs the actions of the script of place `at` of `scripts` for the instance `instance` as its
// calling team, of the frame's run `this`, whatever its conditions, as
// `ScriptEngine::friend_executeAction` does for a team its side builds.
fn map_act_for(ctx, map, scripts, at, instance) {
    let calling = this.calling;
    this.calling = instance;
    for step in 0..scripts.at(at).get("actions").len() {
        this.run_map_script(ctx, map, scripts, at, 1, step);
    }
    this.calling = calling;
}

// Sends `unit`, a reinforcement of the instance `instance`, to its team, of the frame's run `this`,
// as `AIUpdateInterface::joinTeam` does: to attack what the first other member of the instance
// that lives and is not held attacks, else to where it stands.
fn map_rejoin(ctx, instance, unit) {
    for at in this.starts[instance]..this.starts[instance + 1] {
        let other = ctx.unit(this.ids[at]);
        if other == () || other.id == unit.id || !other.is_alive || other.has_tag("held") {
            continue;
        }
        let target = other.attack_target;
        if target != () {
            this.map_attack(ctx, [unit], target);
        } else {
            this.map_move(ctx, [unit], other.position);
        }
        return;
    }
}

// Readies each team being built, of the frame's run `this`, that is built, or past the frames its
// build may take with its least built, each required unit counted once a factory trains it, and
// none training; one past them short of its least gives its units to its player's own team and is
// dropped, but a singleton's (`checkQueuedTeams`, `TeamInQueue::disband`). Each team left building
// whose conditions act runs their actions while any member idles.
fn map_queued_teams(ctx, map, scripts) {
    let teams = map.data.get("teams");
    let kept = [];
    let gone = [];
    for record in this.queue {
        if record.ready {
            kept.push(record);
            continue;
        }
        let least = true;
        let training = false;
        let all = true;
        for order in record.orders {
            let count = order.done + if order.factory >= 0 { 1 } else { 0 };
            if order.required && order.need > count {
                least = false;
            }
            if order.factory >= 0 {
                training = true;
            }
            if order.need > order.done {
                all = false;
            }
        }
        let team = this.map_team_of(record.instance);
        let frames = teams.at(team).get("ai").get("idle_frames");
        if frames != () && this.frame > record.made + frames {
            if !least {
                gone.push(record.instance);
                continue;
            }
            if !training {
                record.ready = true;
            }
        } else if all {
            record.ready = true;
        }
        record.acting = !record.ready && teams.at(team).get("ai").get("acts") == true;
        kept.push(record);
    }
    this.queue = kept;
    // The last instance first, so each one's place holds as another goes.
    gone.sort(|a, b| b - a);
    for instance in gone {
        this.map_disband(ctx, instance);
        let team = this.map_team_of(instance);
        if teams.at(team).get("singleton") != true {
            this.map_remove_instance(team, instance);
        }
    }
    // Each marked team once, found by its mark, as the actions may queue, move or drop the others.
    loop {
        let at = 0;
        while at < this.queue.len() && !this.queue[at].acting {
            at += 1;
        }
        if at == this.queue.len() {
            break;
        }
        this.queue[at].acting = false;
        let instance = this.queue[at].instance;
        let script = teams.at(this.map_team_of(instance)).get("ai").get("condition");
        if script == () {
            continue;
        }
        for place in this.starts[instance]..this.starts[instance + 1] {
            let unit = ctx.unit(this.ids[place]);
            if unit != () && unit.is_alive && this.map_idles(ctx, unit.id, unit) {
                this.map_act_for(ctx, map, scripts, script, instance);
                break;
            }
        }
    }
}

// The orders of the teams of `player` being built, of the frame's run `this`, in the queue's
// order: each recruits what it awaits round its team's home, else round its side's base, which its
// recruits walk to, and trains the next of the rest at its side's factory; one training lets its
// factory go once the factory falls, changes hands or holds no train of its type (`queueUnits`,
// `WorkOrder::validateFactory`).
fn map_queue_units(ctx, map, player) {
    let teams = map.data.get("teams");
    let reach = map.data.get("ai").get("values").get("recruit_radius");
    for at in 0..this.queue.len() {
        let record = this.queue[at];
        let team = this.map_team_of(record.instance);
        let entry = teams.at(team);
        if record.ready || this.map_team_player(ctx, team) != player {
            continue;
        }
        let anchor = this.map_team_home(ctx, entry) ?? this.map_base_center(map, player);
        let members = entry.get("members");
        for each in 0..record.orders.len() {
            let order = record.orders[each];
            let unit_type = members.at(order.member).get("unit_type");
            while order.factory < 0 && order.done < order.need {
                let unit = this.map_recruit(ctx, map, team, unit_type, anchor, reach);
                if unit == () {
                    break;
                }
                order.done += 1;
                this.map_take(ctx, team, record.instance, unit.id);
                this.map_gather(ctx, unit, anchor);
            }
            if order.factory < 0 && order.done < order.need {
                let factory = this.map_factory(ctx, map, player, unit_type, record.first);
                if factory != () && map_train(ctx, factory, unit_type) {
                    order.factory = factory.id;
                    order.given = this.frame;
                }
            } else if order.factory >= 0 {
                let factory = ctx.unit(order.factory);
                // A train ordered the frame before may not have reached the queue yet.
                if factory == () || !factory.is_alive || factory.owner != ctx.players[player]
                    || (this.frame > order.given + 1 && !factory.queue.contains(unit_type)) {
                    order.factory = -1;
                }
            }
            this.queue[at].orders[each] = order;
        }
    }
}

// Queues a build of the team `named` names, of the frame's run `this`, first, as a script's
// `AIPlayer::buildSpecificAITeam` does: none of a side no bot holds, nor of a singleton whose
// instance holds a unit; its side's pass runs this frame.
fn build_map_team(ctx, map, scripts, named) {
    let team = named.get("team");
    if team == () {
        return;
    }
    let entry = map.data.get("teams").at(team);
    let player = this.map_team_player(ctx, team);
    if player == () || entry.get("ai") == () || !ctx.players[player].is_bot {
        return;
    }
    this.map_kept(ctx);
    if entry.get("singleton") == true && this.map_singleton_holds(team) {
        return;
    }
    if this.map_build_team(ctx, map, scripts, team, true) {
        let next = ctx.state.map_ai_next;
        next[player] = this.frame;
        ctx.state.map_ai_next = next;
    }
}

// Queues a build of the team `team` of its side, of the frame's run `this`, as
// `AIPlayer::buildSpecificAITeam` does, `first` for a script's, ahead of the queue, whose orders
// may train at a busy factory, else behind it: none of a side that may not build its units, or of
// a type no factory of its side's may train; else its orders, each type's least required, then the
// rest, each its types last first, on a new inactive instance, a singleton's own, for which the
// actions of its conditions run, of a team whose conditions act. Whether it queued one.
fn map_build_team(ctx, map, scripts, team, first) {
    let entry = map.data.get("teams").at(team);
    let player = this.map_team_player(ctx, team);
    let members = entry.get("members");
    let on = ctx.state.map_units_on;
    if members == () || player >= on.len() || !on[player] {
        return false;
    }
    if this.map_possible(ctx, map, team, false) == "no" {
        return false;
    }
    let count = members.len();
    let orders = [];
    for back in 0..count {
        let each = count - 1 - back;
        let need = members.at(each).get("least");
        orders.push(#{ member: each, required: true, need: need, done: 0, factory: -1, given: -1 });
    }
    for back in 0..count {
        let each = count - 1 - back;
        let need = members.at(each).get("most") - members.at(each).get("least");
        if need > 0 {
            orders.push(#{
                member: each, required: false, need: need, done: 0, factory: -1, given: -1,
            });
        }
    }
    let instance = this.map_inactive_instance(entry, team);
    let record = #{
        instance: instance, made: this.frame, ready: false, first: first, reinforces: false,
        unit: -1, orders: orders, acting: false,
    };
    this.queue = this.queue ?? [];
    if first {
        this.queue.insert(0, record);
    } else {
        this.queue.push(record);
    }
    let script = entry.get("ai").get("condition");
    if entry.get("ai").get("acts") == true && script != () {
        this.map_act_for(ctx, map, scripts, script, instance);
    }
    true
}

// Picks a team for `player`'s side to build, of the frame's run `this`, as
// `AIPlayer::selectTeamToBuild` does: of the teams it is a good idea to build, a team that
// reinforces itself above the highest priority among them takes a unit first; else one of those of
// the highest priority, drawn, is built, behind the queue, and the side's team timer starts again,
// at its seconds, cut by `TeamsPoorRate` while it holds less money than `Poor` and by
// `TeamsWealthyRate` while it holds more than `Wealthy`. Whether it picked one (campaign.md, A side
// builds the team its conditions call for).
fn map_select_team(ctx, map, scripts, player) {
    let teams = map.data.get("teams");
    let priority = ctx.state.map_ai_priority;
    let candidates = [];
    let high = ();
    for team in 0..teams.len() {
        if this.map_team_player(ctx, team) == player && this.map_good_team(ctx, map, scripts, team) {
            candidates.push(team);
            if high == () || priority[team] > high {
                high = priority[team];
            }
        }
    }
    if this.map_reinforce(ctx, map, player, high ?? -99999) {
        return true;
    }
    if high == () {
        return false;
    }
    let best = [];
    for team in candidates {
        if priority[team] == high {
            best.push(team);
        }
    }
    this.map_build_team(ctx, map, scripts, best[ctx.random_int(0, best.len() - 1)], false);
    let values = map.data.get("ai").get("values");
    let frames = ctx.state.map_ai_seconds[player] * 30;
    let money = ctx.players[player].resource("money");
    if money < values.get("poor") {
        frames = (frames / values.get("teams_poor_rate")).floor();
    } else if money > values.get("wealthy") {
        frames = (frames / values.get("teams_wealthy_rate")).floor();
    }
    let timer = ctx.state.map_ai_timer;
    timer[player] = this.frame + frames;
    ctx.state.map_ai_timer = timer;
    true
}

// Whether building the team `team` is a good idea for its side, of the frame's run `this`, as
// `AIPlayer::isAGoodIdeaToBuildTeam` finds it: its conditions let it be built, it holds fewer
// instances than its most, none is being built, and a factory of its side's may train each of its
// types, one of them idle, with the share `TeamResourcesToStart` of its cost in hand.
fn map_good_team(ctx, map, scripts, team) {
    let ai = map.data.get("teams").at(team).get("ai");
    if ai == () || !this.map_conditions_let(ctx, map, scripts, team, ai) {
        return false;
    }
    if this.slots[team + 1] - this.slots[team] >= ai.get("most_instances") {
        return false;
    }
    for record in this.queue {
        if !record.ready && this.map_team_of(record.instance) == team {
            return false;
        }
    }
    this.map_possible(ctx, map, team, true) == "yes"
}

// Whether the conditions of the team `team` of `ai` let its side build it, of the frame's run
// `this`, as `TeamPrototype::evaluateProductionCondition` reads them: false of no script, of one of
// another level, or before the frame its delay ends, which a read moves on by its delay, as its
// copy apart from its own runs keeps it; else whether its conditions hold, of no calling team.
fn map_conditions_let(ctx, map, scripts, team, ai) {
    let at = ai.get("condition");
    if at == () {
        return false;
    }
    let script = scripts.at(at);
    let checks = ctx.state.map_ai_checks;
    if !script.get("levels").at(ctx.params.difficulty) || this.frame < checks[team] {
        return false;
    }
    let delay = script.get("delay_frames");
    if delay > 0 {
        checks[team] = this.frame + delay;
        ctx.state.map_ai_checks = checks;
    }
    this.map_conditions_hold(ctx, map, script.get("conditions"))
}

// Whether the side of the team `team` may build it, of the frame's run `this`, as
// `AIPlayer::isPossibleToBuildTeam` finds it: "no" when a factory of its side's may train none of
// one of its types, or, to want `idle`, none of those idles; "money" when its side holds less than
// the share `TeamResourcesToStart` of its types' cost, each at the middle of its least and most;
// else "yes".
fn map_possible(ctx, map, team, idle) {
    let entry = map.data.get("teams").at(team);
    let player = this.map_team_player(ctx, team);
    let members = entry.get("members") ?? [];
    let any = false;
    let cost = 0;
    for each in 0..members.len() {
        let member = members.at(each);
        let unit_type = member.get("unit_type");
        if this.map_factory(ctx, map, player, unit_type, true) == () {
            return "no";
        }
        if this.map_factory(ctx, map, player, unit_type, false) != () {
            any = true;
        }
        let price = ctx.cost(`train_${unit_type}`, "money") ?? 0;
        cost += price * (member.get("least") + member.get("most")) / 2;
    }
    let share = map.data.get("ai").get("values").get("team_resources_to_start");
    if ctx.players[player].resource("money") < (share * cost).floor() {
        return "money";
    }
    if any || !idle { "yes" } else { "no" }
}

// Reinforces a team of `player`'s side that reinforces itself, of a priority above `least`, of the
// frame's run `this`, as `AIPlayer::selectTeamToReinforce` does: of each such team being built by
// none, the highest's, the last instance holding a unit, oldest first, short of the most of one of
// its types that an idle factory may train, by one of that type, recruited round its home, else
// its first unit, or trained, ahead of the queue. Whether it reinforced one.
fn map_reinforce(ctx, map, player, least) {
    let teams = map.data.get("teams");
    let priority = ctx.state.map_ai_priority;
    let found = ();
    let found_member = ();
    let high = least;
    for team in 0..teams.len() {
        let entry = teams.at(team);
        let ai = entry.get("ai");
        if this.map_team_player(ctx, team) != player || ai == () || ai.get("reinforces") != true
            || priority[team] <= high {
            continue;
        }
        let busy = false;
        for record in this.queue {
            if !record.ready && this.map_team_of(record.instance) == team {
                busy = true;
            }
        }
        if busy {
            continue;
        }
        let members = entry.get("members") ?? [];
        for instance in this.slots[team]..this.slots[team + 1] {
            let counts = #{};
            let any = false;
            for at in this.starts[instance]..this.starts[instance + 1] {
                let unit = ctx.unit(this.ids[at]);
                if unit != () && unit.is_alive {
                    any = true;
                    counts[unit.unit_type] = (counts[unit.unit_type] ?? 0) + 1;
                }
            }
            if !any {
                continue;
            }
            for each in 0..members.len() {
                let member = members.at(each);
                let unit_type = member.get("unit_type");
                if member.get("most") < 1 || (counts[unit_type] ?? 0) >= member.get("most") {
                    continue;
                }
                if this.map_factory(ctx, map, player, unit_type, false) != () {
                    found = instance;
                    found_member = each;
                    high = priority[team];
                }
            }
        }
    }
    if found == () {
        return false;
    }
    let team = this.map_team_of(found);
    let entry = teams.at(team);
    let unit_type = entry.get("members").at(found_member).get("unit_type");
    let order = #{
        member: found_member, required: true, need: 1, done: 0, factory: -1, given: -1,
    };
    let record = #{
        instance: found, made: this.frame, ready: false, first: false, reinforces: true, unit: -1,
        orders: [], acting: false,
    };
    let origin = this.map_team_home(ctx, entry);
    let first = ctx.unit(this.ids[this.starts[found]]);
    if first != () {
        origin = first.position;
    }
    let reach = map.data.get("ai").get("values").get("recruit_radius");
    let unit = this.map_recruit(ctx, map, team, unit_type, origin, reach);
    if unit != () {
        order.done = 1;
        this.map_take(ctx, team, found, unit.id);
        record.unit = unit.id;
        this.map_order(ctx, [unit], "stop");
    } else {
        let factory = this.map_factory(ctx, map, player, unit_type, false);
        if factory != () && map_train(ctx, factory, unit_type) {
            order.factory = factory.id;
            order.given = this.frame;
        }
    }
    record.orders.push(order);
    this.queue.insert(0, record);
    true
}

// Recruits an instance of the team `named` names, of the frame's run `this`, as
// `AIPlayer::recruitSpecificAITeam` does: none of a side no bot holds, nor of a singleton whose
// instance holds a unit; up to the most of each of its types, each within `radius` of its home,
// else of its side's base, the whole map below 1, sent there, on a new inactive instance, a
// singleton's own, ready at once, or dropped with none.
fn recruit_map_team(ctx, map, named, radius) {
    let team = named.get("team");
    if team == () {
        return;
    }
    let entry = map.data.get("teams").at(team);
    let player = this.map_team_player(ctx, team);
    let members = entry.get("members");
    if player == () || members == () || entry.get("ai") == () || !ctx.players[player].is_bot {
        return;
    }
    this.map_kept(ctx);
    if entry.get("singleton") == true && this.map_singleton_holds(team) {
        return;
    }
    let reach = if radius < 1 { 99999 } else { radius };
    let anchor = this.map_team_home(ctx, entry) ?? this.map_base_center(map, player);
    let instance = this.map_inactive_instance(entry, team);
    let recruited = 0;
    for each in 0..members.len() {
        let unit_type = members.at(each).get("unit_type");
        for count in 0..members.at(each).get("most") {
            let unit = this.map_recruit(ctx, map, team, unit_type, anchor, reach);
            if unit == () {
                break;
            }
            this.map_take(ctx, team, instance, unit.id);
            this.map_gather(ctx, unit, anchor);
            recruited += 1;
        }
    }
    if recruited > 0 {
        this.queue = this.queue ?? [];
        this.queue.insert(0, #{
            instance: instance, made: this.frame, ready: true, first: false, reinforces: false,
            unit: -1, orders: [], acting: false,
        });
    } else if entry.get("singleton") != true {
        this.map_remove_instance(team, instance);
    }
}

// Lets the instance of the team `named` names be recruited from, or not, of the frame's run
// `this`, whatever its team says, by `value` (`Team::setRecruitable`).
fn set_map_recruitable(ctx, named, value) {
    let instance = this.map_instance(ctx, named);
    if instance != () {
        let state = this.states[instance];
        this.states[instance] = state - (state & 48) + 16 + if value { 32 } else { 0 };
        this.kept_changed = true;
    }
}

// The unit of the type `unit_type` the team `team` recruits, of the frame's run `this`, as
// `Team::tryToRecruit` finds one: its player's, of no other team, or of an active one of a lower
// priority whose instance or team lets its units be recruited, neither unrecruitable itself nor
// held; of them, in the original's order of its objects, newest first, the first of no other team
// whatever its distance from `anchor`, else the first within `reach` of it, then each no farther;
// `()` for none. Of no `anchor`, each stands at no distance.
fn map_recruit(ctx, map, team, unit_type, anchor, reach) {
    let teams = map.data.get("teams");
    let entry = teams.at(team);
    let at = this.map_team_player(ctx, team);
    let priorities = ctx.state.map_ai_priority;
    let priority = priorities[team];
    let held = #{};
    let own = 0;
    for other in 0..teams.len() {
        let of = teams.at(other);
        if this.map_team_player(ctx, other) != at {
            continue;
        }
        if of.get("kept") == true {
            own = priorities[other];
            continue;
        }
        for instance in this.slots[other]..this.slots[other + 1] {
            for place in this.starts[instance]..this.starts[instance + 1] {
                held[`${this.ids[place]}`] = instance;
            }
        }
    }
    let found = [];
    for unit in ctx.players[at].units {
        if unit.unit_type != unit_type || !unit.is_alive || unit.has_tag("unrecruitable")
            || unit.has_tag("held") {
            continue;
        }
        let instance = held[`${unit.id}`];
        if instance == () {
            if own < priority {
                found.push(#{ unit: unit, own: true });
            }
            continue;
        }
        let state = this.states[instance];
        let other = this.map_team_of(instance);
        let of = teams.at(other).get("ai");
        if (state & 1) == 0 || of == () || priorities[other] >= priority {
            continue;
        }
        let recruitable = if (state & 16) != 0 { (state & 32) != 0 } else { of.get("recruitable") == true };
        if recruitable {
            found.push(#{ unit: unit, own: false });
        }
    }
    found.sort(|a, b| b.unit.id - a.unit.id);
    let pick = ();
    let least = reach * reach;
    for each in found {
        let distance = 0;
        if anchor != () {
            let x = each.unit.position.x - anchor.x;
            let z = each.unit.position.z - anchor.z;
            distance = x * x + z * z;
        }
        if each.own && pick == () {
            pick = each.unit;
            least = distance;
        }
        if distance <= least {
            pick = each.unit;
            least = distance;
        }
    }
    pick
}

// Puts the unit of the id `id` on the instance `instance` of the team `team`, of the frame's run
// `this`, off the instance that held it, which its units then left this frame, and on the team's
// side.
fn map_take(ctx, team, instance, id) {
    let at = this.ids.index_of(id);
    if at >= 0 {
        let from = 0;
        while this.starts[from + 1] <= at {
            from += 1;
        }
        this.ids.remove(at);
        this.map_shift_starts(from, -1);
        this.states[from] = this.states[from] | 4;
    }
    this.ids.insert(this.starts[instance + 1], id);
    this.map_shift_starts(instance, 1);
    this.map_prioritize(ctx, team, [id]);
    this.map_moods(ctx, team, [id]);
    this.others[`${id}`] = true;
    this.kept_changed = true;
    this.map_overrides(ctx);
    if !this.apart.is_empty() {
        let side = this.map_side(ctx, team);
        let unit = ctx.unit(id);
        if unit != () && unit.team != side {
            ctx.capture(id, unit.owner, side);
        }
    }
}

// Sends `unit`, a team's recruit, to `anchor`, else stops it, as `queueUnits` gathers one.
fn map_gather(ctx, unit, anchor) {
    if anchor != () {
        this.map_move(ctx, [unit], anchor);
    } else {
        this.map_order(ctx, [unit], "stop");
    }
}

// The factory of `player`'s build list to train `unit_type`, of the frame's run `this`, as
// `AIPlayer::findFactory` finds one: a building of the list its player owns, no site, that may
// start the train whatever its cost, as `isPossibleToMakeUnit` counts none, the first idle, else,
// when `busy_ok`, the last busy; `()` of none. One a team's order trains at is busy
// (04-capabilities/production.md, A computer side's team waits for its money).
fn map_factory(ctx, map, player, unit_type, busy_ok) {
    let entries = map.data.get("ai").get("bases");
    let me = ctx.players[player];
    if entries == () || !me.is_bot {
        return ();
    }
    let memory = ctx.state.map_bases;
    let action = `train_${unit_type}`;
    let busy = ();
    for at in 0..entries.len() {
        if entries.at(at).get("player") != player || memory[at * 5] < 0 {
            continue;
        }
        let factory = ctx.unit(memory[at * 5]);
        if factory == () || !factory.is_alive || factory.owner != me
            || factory.site_progress != () || !ctx.can_start_unpaid(factory, action) {
            continue;
        }
        if factory.queue.is_empty() && !this.map_trains_at(factory.id) {
            return factory;
        }
        if busy_ok {
            busy = factory;
        }
    }
    busy
}

// Orders `factory` to train a unit of `unit_type` once its side affords it, as `startTraining`'s
// `queueCreateUnit` queues one only then, so an order short of money tries again: whether it
// ordered it.
fn map_train(ctx, factory, unit_type) {
    let action = `train_${unit_type}`;
    if !ctx.can_start(factory, action) {
        return false;
    }
    map_send(ctx, [factory], #{ slot: #{ slot: action, target: "none" } });
    true
}

// Whether an order of a team being built trains at the factory of the id `id`, of the frame's run
// `this`.
fn map_trains_at(id) {
    if this.queue == () {
        return false;
    }
    for record in this.queue {
        for order in record.orders {
            if order.factory == id {
                return true;
            }
        }
    }
    false
}

// The point of the home of the team of `entry`, its waypoint's; `()` for none.
fn map_team_home(ctx, entry) {
    let ai = entry.get("ai");
    let home = if ai == () { () } else { ai.get("home") };
    if home == () { () } else { this.map_waypoint(ctx, #{ waypoint: home }) }
}

// The middle of the entries of `player`'s build list, as `AIPlayer::computeCenterAndRadiusOfBase`
// finds it; `()` for none.
fn map_base_center(map, player) {
    let entries = map.data.get("ai").get("bases");
    if entries == () {
        return ();
    }
    let x = num(0);
    let z = num(0);
    let count = 0;
    for at in 0..entries.len() {
        let entry = entries.at(at);
        if entry.get("player") == player {
            x += entry.get("point").at(0);
            z += entry.get("point").at(1);
            count += 1;
        }
    }
    if count == 0 { () } else { vector(x / count, 0, z / count) }
}

// The instance of the team `team` of `entry` a build or a recruit fills, of the frame's run
// `this`, as `createInactiveTeam` gives it: a singleton's own, else a new inactive one.
fn map_inactive_instance(entry, team) {
    let first = this.slots[team];
    if entry.get("singleton") == true && first < this.slots[team + 1] {
        first
    } else {
        this.map_new_instance(team)
    }
}

// Whether the instance of the singleton team `team` holds a unit, of the frame's run `this`
// (`Team::hasAnyObjects`).
fn map_singleton_holds(team) {
    let first = this.slots[team];
    first < this.slots[team + 1] && this.starts[first] < this.starts[first + 1]
}

// The start of a frame of the map's scripts that follows one that set an instance created, of
// the frame's run `this`, as `updateTeamStates` ended the frame before: each instance created
// then runs its team's creation's script as the calling team, in order, one created by such a
// script at the next frame's start. It runs here, not at the end of the frame before, so the
// units it reads have spawned, as the original's are made at once (campaign.md, A team is its
// prototype's newest instance).
fn create_map_teams(ctx, map, scripts) {
    this.map_kept(ctx);
    ctx.state.map_teams_created = false;
    let teams = map.data.get("teams");
    for at in 0..this.states.len() {
        if (this.states[at] & 2) != 0 {
            this.states[at] += 6;
            this.kept_changed = true;
        }
    }
    for team in 0..(this.slots.len() - 1) {
        let instance = this.slots[team];
        while instance < this.slots[team + 1] {
            if (this.states[instance] & 8) == 0 {
                instance += 1;
                continue;
            }
            this.states[instance] -= 8;
            let script = teams.at(team).get("on_create");
            if script != () {
                this.calling = instance;
                for sub in this.map_called(map, scripts, script) {
                    this.run_map_script(ctx, map, scripts, sub, 1, ());
                }
                instance = this.calling;
                this.calling = ();
            }
            instance += 1;
        }
    }
}

// The end of a frame of the map's scripts that read its teams, of the frame's run `this`, as
// `updateTeamStates` ends one: each instance its units left this frame that stays empty is
// dropped, but those `map_drop_empty` keeps.
fn update_map_teams(ctx) {
    for team in 0..(this.slots.len() - 1) {
        let instance = this.slots[team];
        while instance < this.slots[team + 1] {
            if (this.states[instance] & 4) != 0 {
                this.states[instance] -= 4;
                if this.map_drop_empty(ctx, team, instance) {
                    continue;
                }
            }
            instance += 1;
        }
    }
}

// Runs the script of place `at` of `scripts`, `depth` subroutine calls deep, of the frame's run
// `this`, as `executeScript` runs one: one active, of the level of `difficulty`, the option's
// place among easy, normal and hard, whose frame of evaluation came, sets its next one its delay
// on, then, for each instance of its condition team, runs its actions in order when its
// conditions hold, and is done then if it runs once, else its actions for false; an action of a
// kind the mode does not run does nothing. Of a script that runs after a script, its action of
// place `step` alone, whatever its checks and its conditions, as `run_map_sequence` runs it, else
// `()`. A subroutine's call runs in the action, so the actions live here, each level of calls one
// of Rhai's.
fn run_map_script(ctx, map, scripts, at, depth, step) {
    let script = scripts.at(at);
    let team = ();
    let held = false;
    if step == () {
        let leveled = script.get("levels").at(ctx.params.difficulty);
        if !this.active[at] || !leveled || this.frame < this.next[at] {
            return;
        }
        let delay = script.get("delay_frames");
        if delay > 0 {
            this.next[at] = this.frame + delay;
        }
        // Once for each instance of its condition team, newest first, as each of them, else once
        // of none (campaign.md, A team is its prototype's newest instance). A script of none,
        // which most are, keeps no condition team unless a caller's is held.
        team = script.get("team");
        held = team != () || !this.conds.is_empty();
    }
    if held {
        let instance = ();
        if team != () {
            this.map_kept(ctx);
            this.map_prune(ctx, team);
            if this.slots[team] < this.slots[team + 1] {
                instance = this.slots[team];
            }
        }
        this.conds.push(instance);
        this.nexts.push(if instance == () { () } else { instance + 1 });
    }
    loop {
        let holds = step != () || this.map_conditions_hold(ctx, map, script.get("conditions"));
        if step == () && !holds && script.get("sleeps") == true {
            this.map_sleep(at, script.get("conditions"));
        }
        let actions = if holds { script.get("actions") } else { script.get("actions_false") };
        for place in 0..actions.len() {
            if step != () && place != step {
                continue;
            }
            let action = actions.at(place);
            let params = action.get("params");
            switch action.get("kind") {
                // A kill is a damage an indestructible unit does not take (`doNamedKill`).
                "named_kill" => {
                    let unit = this.map_living(ctx, map, params.at(0));
                    if unit != () && !this.map_unhurt(unit) {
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
                // Frames, as the import converts the seconds, onto the counter, counting down or
                // not (`adjustTimer`).
                "add_to_msec_timer" => {
                    this.counters[params.at(1)] += params.at(0);
                    this.map_wake();
                }
                // (`pauseTimer`)
                "stop_timer" => {
                    this.timers[params.at(0)] = false;
                    this.map_wake();
                }
                // A timer of time left counts down again (`restartTimer`).
                "restart_timer" => {
                    let counter = params.at(0);
                    if this.counters[counter] > 0 {
                        this.timers[counter] = true;
                        this.map_wake();
                    }
                }
                // (`setCounter`)
                "set_counter" => {
                    this.counters[params.at(0)] = params.at(1);
                    this.map_wake();
                }
                // (`addCounter`, `subCounter`)
                "increment_counter" => {
                    this.counters[params.at(1)] += params.at(0);
                    this.map_wake();
                }
                "decrement_counter" => {
                    this.counters[params.at(1)] -= params.at(0);
                    this.map_wake();
                }
                // (`setFlag`)
                "set_flag" => {
                    this.flags[params.at(0)] = params.at(1);
                    this.map_wake();
                }
                // The script and the group of its name (`enableScript`, `disableScript`).
                "enable_script" => {
                    this.enable_map_script(params.at(0), true);
                }
                "disable_script" => {
                    this.enable_map_script(params.at(0), false);
                }
                // (`callSubroutine`)
                "call_subroutine" => {
                    if depth < 16 {
                        for sub in this.map_called(map, scripts, params.at(0)) {
                            this.run_map_script(ctx, map, scripts, sub, depth + 1, ());
                        }
                    }
                }
                // (`NO_OP`)
                "no_op" => {}
                // At the waypoint (`createUnitOnTeamAt`).
                "create_named_on_team_at_waypoint" => {
                    let at = this.map_waypoint(ctx, params.at(3));
                    this.make_map_unit(ctx, map, params.at(0), params.at(1), params.at(2), at, 0);
                }
                "create_unnamed_on_team_at_waypoint" => {
                    let at = this.map_waypoint(ctx, params.at(2));
                    this.make_map_unit(ctx, map, (), params.at(0), params.at(1), at, 0);
                }
                // At the point, turned (`doCreateObject`).
                // An unnamed unit (`doCreateObject`).
                "create_object" => {
                    let at = ground_point(params.at(2).get("point"));
                    this.make_map_unit(ctx, map, (), params.at(0), params.at(1), at, params.at(3));
                }
                "unit_spawn_named_location_orientation" => {
                    let at = ground_point(params.at(3).get("point"));
                    this.make_map_unit(ctx, map, params.at(0), params.at(1), params.at(2), at, params.at(4));
                }
                "create_reinforcement_team" => {
                    this.reinforce_map_team(ctx, map, params.at(0), params.at(1));
                }
                "team_delete" => {
                    this.delete_map_team(ctx, params.at(0));
                }
                "team_merge_into_team" => {
                    this.merge_map_teams(ctx, params.at(0), params.at(1));
                }
                // To the waypoint, as one group (`doMoveToWaypoint`).
                "move_team_to" => {
                    this.map_move(ctx, this.map_team_takers(ctx, params.at(0)), this.map_waypoint(ctx, params.at(1)));
                }
                // (`doNamedMoveToWaypoint`)
                "move_named_unit_to" => {
                    let units = this.map_takers(ctx, map, params.at(0));
                    this.map_move(ctx, units, this.map_waypoint(ctx, params.at(1)));
                }
                // From the path's waypoint nearest the team's middle, as one group, or each unit on its
                // own draws; exactly or not, alike (`doTeamFollowWaypoints`) (campaign.md, A path is
                // ordered whole).
                "team_follow_waypoints" | "team_follow_waypoints_exact" => {
                    this.follow_map_team(ctx, params);
                }
                // From the path's waypoint nearest the unit (`doNamedFollowWaypoints`).
                "named_follow_waypoints" | "named_follow_waypoints_exact" => {
                    for unit in this.map_takers(ctx, map, params.at(0)) {
                        let way = this.map_path_start(ctx, params.at(1).get("path"), this.map_at(unit));
                        this.follow_map_path(ctx, [unit], way);
                    }
                }
                // (`groupIdle`, `aiIdle`)
                "team_stop" | "named_stop" => {
                    this.map_order(ctx, this.map_takers(ctx, map, params.at(0)), "stop");
                }
                // A unit a mood may hold takes the mood's stance
                // (`ScriptActions::updateNamedSetAttitude`, `updateTeamSetAttitude`).
                "named_set_attitude" | "team_set_attitude" => {
                    let stance = params.at(1).get("stance");
                    for unit in this.map_takers(ctx, map, params.at(0)) {
                        let made = this.fresh[`${unit.id}`];
                        let player = if made == () {
                            unit.owner
                        } else if made.player == () {
                            ()
                        } else {
                            ctx.players[made.player]
                        };
                        if takes_mood(player) {
                            ctx.set_stance(unit.id, stance);
                        }
                    }
                }
                // Moved nowhere while it is held (`doNamedSetHeld`) (campaign.md, A hold is a modifier).
                "named_set_held" => {
                    for unit in this.map_takers(ctx, map, params.at(0)) {
                        this.map_hold(ctx, unit, "held", params.at(1));
                    }
                }
                // A train's engine leaves no station while it is held (`doNamedSetTrainHeld`)
                // (campaign.md, A held train is a modifier).
                "set_train_held" => {
                    for unit in this.map_takers(ctx, map, params.at(0)) {
                        this.map_hold(ctx, unit, "train_held", params.at(1));
                    }
                }
                // Its riders leave to its left for 1, to its right for 2, and as they do with no
                // side for another (`doNamedSetGarrisonEvacDisposition`) (campaign.md, A car's side
                // is a modifier).
                "named_set_evac_left_or_right" => {
                    let side = params.at(1);
                    for unit in this.map_takers(ctx, map, params.at(0)) {
                        this.map_hold(ctx, unit, "evac_left", side == 1);
                        this.map_hold(ctx, unit, "evac_right", side == 2);
                    }
                }
                // Each takes or loses the flag's modifier (`changeObjectPanelFlagForSingleObject`)
                // (campaign.md, A panel flag is a modifier).
                "unit_affect_object_panel_flags" | "team_affect_object_panel_flags" => {
                    let flag = params.at(1);
                    let modifier = flag.get("modifier");
                    if modifier != () {
                        let held = params.at(2) == flag.get("when");
                        for unit in this.map_takers(ctx, map, params.at(0)) {
                            this.map_hold(ctx, unit, modifier, held);
                            if modifier == "indestructible" {
                                this.unhurt[`${unit.id}`] = held;
                            }
                        }
                    }
                }
                // Each seeks the nearest enemy anywhere until another order (`aiHunt`).
                "team_hunt" | "named_hunt" => {
                    this.map_order(ctx, this.map_takers(ctx, map, params.at(0)), "hunt");
                }
                // Its units stop, then leave it (`doTeamStop`).
                "team_stop_and_disband" => {
                    this.map_order(ctx, this.map_team_takers(ctx, params.at(0)), "stop");
                    this.disband_map_team(ctx, params.at(0));
                }
                // Each unit of each player a person plays (`setUnitsShouldIdleOrResume`).
                "idle_all_units" => {
                    for player in ctx.players {
                        if player.is_held && !player.is_bot {
                            this.map_order(ctx, player.units, "stop");
                        }
                    }
                }
                // Each unit where it stands (`aiGuardPosition`).
                "team_guard" | "named_guard" => {
                    for unit in this.map_takers(ctx, map, params.at(0)) {
                        this.map_guard(ctx, [unit], this.map_at(unit));
                    }
                }
                // As one group (`groupGuardPosition`).
                "team_guard_position" => {
                    let at = this.map_waypoint(ctx, params.at(1));
                    if at != () {
                        this.map_guard(ctx, this.map_team_takers(ctx, params.at(0)), at);
                    }
                }
                // The whole of it, by as far as each unit guards (`groupGuardArea`)
                // (04-capabilities/control.md, A guard or a hunt may keep to a region).
                "team_guard_area" => {
                    let area = this.map_area(ctx, params.at(1));
                    if area != () {
                        let units = this.map_team_takers(ctx, params.at(0));
                        this.map_order(ctx, units, #{ guard_region: #{ region: area.name, targets: "all" } });
                    }
                }
                // Every enemy in it, the nearest first, until it holds none (`groupAttackArea`,
                // `aiAttackArea`).
                "team_attack_area" | "named_attack_area" => {
                    let area = this.map_area(ctx, params.at(1));
                    if area != () {
                        let units = this.map_takers(ctx, map, params.at(0));
                        this.map_order(ctx, units, #{ hunt_region: #{ region: area.name } });
                    }
                }
                // (`doObjectTypeListMaintenance`)
                "objectlist_addobjecttype" => {
                    this.map_list_type(ctx, params.at(0), true);
                }
                "objectlist_removeobjecttype" => {
                    this.map_list_type(ctx, params.at(0), false);
                }
                // Where the unit stands as the action runs (`groupGuardObject`) (campaign.md, A guard of
                // a unit keeps its place).
                "team_guard_object" => {
                    let unit = this.map_aim(ctx, map, params.at(1));
                    if unit != () {
                        this.map_guard(ctx, this.map_team_takers(ctx, params.at(0)), this.map_at(unit));
                    }
                }
                // (`groupAttackObject`, `aiAttackObject`)
                "team_attack_named" | "named_attack_named" => {
                    let units = this.map_takers(ctx, map, params.at(0));
                    this.map_attack(ctx, units, this.map_aim(ctx, map, params.at(1)));
                }
                // The victim's unit nearest the attackers' middle (`groupAttackTeam`) (campaign.md, An
                // attack of a team takes its nearest unit).
                "team_attack_team" | "named_attack_team" => {
                    let units = this.map_takers(ctx, map, params.at(0));
                    if !units.is_empty() {
                        let victims = this.map_team_takers(ctx, params.at(1));
                        this.map_attack(ctx, units, this.map_nearest(victims, this.map_middle(units)));
                    }
                }
                // A transport's or a building's, alike (`groupEnter`, `aiEnter`).
                "team_enter_named" | "named_enter_named" | "team_garrison_specific_building"
                    | "named_garrison_specific_building" => {
                    let into = this.map_aim(ctx, map, params.at(1));
                    if into != () {
                        let units = this.map_takers(ctx, map, params.at(0));
                        this.map_order(ctx, units, #{ enter: #{ target: #{ id: into.id } } });
                    }
                }
                // The unit out of the building it holds (`doUnitExitBuilding`).
                "named_exit_building" => {
                    let id = this.map_holder_id(ctx, map, params.at(0));
                    let container = if id == () { () } else { ctx.container_of(id) };
                    if container != () {
                        map_send(ctx, [container], #{ exit: #{ rider: #{ id: id } } });
                    }
                }
                // Each of its units out of what it rides (`doTeamExitAllBuildings`).
                "team_exit_all_buildings" => {
                    for rider in this.map_team_riders(ctx, params.at(0)) {
                        map_send(ctx, [rider.container], #{ exit: #{ rider: #{ id: rider.id } } });
                    }
                }
                // The nearest buildings its player may garrison, filled in turn
                // (`doTeamGarrisonNearestBuilding`, `doUnitGarrisonNearestBuilding`).
                "team_garrison_nearest_building" | "named_garrison_nearest_building" => {
                    this.garrison_nearest(ctx, this.map_units_of(ctx, map, params.at(0)));
                }
                // Each along the path from its waypoint nearest it, as a panic runs it (`doTeamPanic`),
                // or a wander (`doTeamWander`).
                "team_panic" | "team_wander" => {
                    let path = params.at(1).get("path");
                    for unit in this.map_team_takers(ctx, params.at(0)) {
                        let way = this.map_path_start(ctx, path, this.map_at(unit));
                        this.follow_map_path(ctx, [unit], way);
                    }
                }
                // Every rider out (`aiEvacuate`, `groupEvacuate`).
                "named_exit_all" | "team_exit_all" | "exit_specific_building" => {
                    map_send(ctx, this.map_takers(ctx, map, params.at(0)), "evacuate");
                }
                // Each about where it stands, until another order (`doTeamWanderInPlace`)
                // (04-capabilities/control.md, A wander may be ordered about a place).
                "team_wander_in_place" => {
                    this.map_order(ctx, this.map_team_takers(ctx, params.at(0)), "wander");
                }
                // Its members into its transports (`doTeamLoadTransports`).
                "team_load_transports" => {
                    this.load_map_transports(ctx, this.map_team_units(ctx, params.at(0)));
                }
                // Each waits in its player's tunnels for a foe of theirs (`doTeamGuardInTunnelNetwork`)
                // (campaign.md, A tunnel guard is the mode's standing order).
                "team_guard_in_tunnel_network" => {
                    let instance = this.map_instance(ctx, params.at(0));
                    if instance != () {
                        let units = this.map_instance_units(ctx, instance, true);
                        this.map_order(ctx, units, "stop");
                        this.guard_by_tunnels(instance, params.at(1));
                    }
                }
                // The script runs for the team or the unit after those that run for it, the team
                // stopped first (`doTeamStartSequentialScript`, `doUnitStartSequentialScript`)
                // (campaign.md, A script runs after a script).
                "team_execute_sequential_script" | "team_execute_sequential_script_looping" => {
                    let instance = this.map_instance(ctx, params.at(0));
                    if instance != () && params.at(1).get("script") != () {
                        this.map_order(ctx, this.map_instance_units(ctx, instance, true), "stop");
                        let loops = if params.len() > 2 { params.at(2) - 1 } else { 0 };
                        this.add_map_run(instance, -1, params.at(1).get("script"), loops);
                    }
                }
                "unit_execute_sequential_script" => {
                    let id = this.map_holder_id(ctx, map, params.at(0));
                    if id != () && params.at(1).get("script") != () {
                        this.add_map_run(-1, id, params.at(1).get("script"), 0);
                    }
                }
                // (`removeAllSequentialScripts`)
                "team_stop_sequential_script" => {
                    let instance = this.map_instance(ctx, params.at(0));
                    if instance != () {
                        this.stop_map_runs(instance, -1);
                    }
                }
                "unit_stop_sequential_script" => {
                    let id = this.map_holder_id(ctx, map, params.at(0));
                    if id != () {
                        this.stop_map_runs(-1, id);
                    }
                }
                // Each where it stands, and the team's script waits the frames
                // (`doTeamGuardForFramecount`, `setSequentialTimer`).
                "team_guard_for_framecount" => {
                    let instance = this.map_instance(ctx, params.at(0));
                    for unit in this.map_instance_units(ctx, instance, true) {
                        this.map_guard(ctx, [unit], this.map_at(unit));
                    }
                    let run = if instance == () { () } else { this.map_run_of(instance, -1) };
                    if run != () {
                        // The frame's pass of the scripts counts one of them where it is to come.
                        let passed = if this.runs[run].passed { 1 } else { 0 };
                        this.runs[run].wakes = this.frame + max(params.at(1), 0) + passed;
                    }
                }
                // Read by the pass of the scripts that run after a script, which waits on it
                // (`run_map_sequence`); nothing in another script.
                "team_wait_for_not_contained_all" => {}
                // How the first player regards the second, of two players of the map
                // (`updatePlayerRelationTowardPlayer`) (campaign.md, A side's regard is its own).
                "player_relates_player" => {
                    let a = params.at(0).get("player");
                    let b = params.at(1).get("player");
                    if a != () && b != () && a != b {
                        this.regards[a * ctx.map.players.len() + b] = params.at(2);
                        this.relate_map_parties(ctx, a, b);
                    }
                }
                // How a player or a team regards a team or a player, over how their players do, or
                // no more so (`Player::setTeamRelationship`, `Team::setOverridePlayerRelationship`,
                // `Team::setOverrideTeamRelationship`, `Player::removeTeamRelationship`)
                // (campaign.md, A map's team that regards apart is a team of its own).
                "player_set_override_relation_to_team"
                | "team_set_override_relation_to_player"
                | "team_set_override_relation_to_team" => {
                    this.override_map_relation(ctx, params.at(0), params.at(1), params.at(2));
                }
                "player_remove_override_relation_to_team" => {
                    this.override_map_relation(ctx, params.at(0), params.at(1), ());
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
                // A move, a turn, a zoom or a pitch, as the import makes a change of each; none of a
                // waypoint the map lacks (campaign.md, A scene's camera is converted to meters and
                // degrees).
                "camera" => {
                    let change = params.at(0);
                    if change.get("lost") == () {
                        this.map_camera(ctx, change, camera_table(change));
                    }
                }
                // Toward the unit, and on it for its hold (`rotateCameraTowardObject`).
                "camera_look_toward_object" => {
                    if this.map_holds(ctx, map, params.at(0)) {
                        let change = params.at(1);
                        let table = camera_table(change);
                        table["toward"] = this.map_holder(ctx, map, params.at(0)).id;
                        this.map_camera(ctx, change, table);
                    }
                }
                // (`setCameraLock`, `SET_CAMERA_LOCK_NONE`)
                "camera_follow_named" => {
                    if this.map_holds(ctx, map, params.at(0)) {
                        ctx.move_camera(#{ at: this.map_holder(ctx, map, params.at(0)).id });
                    }
                }
                "camera_stop_follow" => {
                    ctx.stop_camera();
                }
                // Over a second (`LETTER_BOX_FADE_TIME`).
                "camera_letterbox_begin" => {
                    ctx.set_stage(#{ letterbox: true, ms: 1000 });
                }
                "camera_letterbox_end" => {
                    ctx.set_stage(#{ letterbox: false, ms: 1000 });
                }
                // (`doBlackWhiteMode`)
                "camera_bw_mode_begin" => {
                    ctx.set_stage(#{ gray: true, ms: params.at(0) });
                }
                "camera_bw_mode_end" => {
                    ctx.set_stage(#{ gray: false, ms: params.at(0) });
                }
                "draw_skybox_begin" => {
                    ctx.set_stage(#{ sky: true });
                }
                "draw_skybox_end" => {
                    ctx.set_stage(#{ sky: false });
                }
                // Counts units and buildings made, lost and killed no more, or again, and the money
                // earned all along, as `ScoreKeeper` does (`enableScoring`).
                "disable_scoring" | "enable_scoring" => {
                    let counting = action.get("kind") == "enable_scoring";
                    for tally in ["units_built", "units_lost", "units_destroyed",
                                  "buildings_built", "buildings_lost", "buildings_destroyed"] {
                        ctx.set_tally_counting(tally, counting);
                    }
                }
                // (`setListInScoreScreen`)
                "player_exclude_from_score_screen" => {
                    let player = params.at(0).get("player");
                    if player != () {
                        ctx.set_score_shown(ctx.players[player], false);
                    }
                }
                // For the player's team, the whole map: its cells explored, shrouded but for those it
                // sees, or seen until an undo (`doRevealMapEntire`, `doShroudMapEntire`,
                // `doRevealMapEntirePermanently`).
                "map_reveal_all" | "map_shroud_all" | "map_reveal_all_perm"
                | "map_reveal_all_undo_perm" => {
                    let player = params.at(0).get("player");
                    if player != () {
                        let team = ctx.players[player].team;
                        switch action.get("kind") {
                            "map_reveal_all" => ctx.explore(team),
                            "map_shroud_all" => ctx.shroud(team),
                            "map_reveal_all_perm" => ctx.hold_reveal(team),
                            "map_reveal_all_undo_perm" => ctx.end_reveal(team),
                        }
                    }
                }
                // As the whole map, the cells round a waypoint, an undo by the place, the radius and
                // the player its name was given (`doRevealMapAtWaypoint`, `doShroudMapAtWaypoint`,
                // `doNamedMapReveal`, `undoNamedMapReveal`) (campaign.md, A reveal's name is resolved
                // by the import).
                "map_reveal_at_waypoint" | "map_shroud_at_waypoint"
                | "map_reveal_permanently_at_waypoint" | "map_undo_reveal_permanently_at_waypoint" => {
                    let at = this.map_waypoint(ctx, params.at(0));
                    let player = if at != () { params.at(2).get("player") };
                    if player != () {
                        let radius = params.at(1);
                        let team = ctx.players[player].team;
                        switch action.get("kind") {
                            "map_reveal_at_waypoint" => ctx.explore(at, radius, team),
                            "map_shroud_at_waypoint" => ctx.shroud(at, radius, team),
                            "map_reveal_permanently_at_waypoint" => {
                                ctx.hold_reveal(at, radius, team);
                            }
                            "map_undo_reveal_permanently_at_waypoint" => {
                                ctx.end_reveal(at, radius, team);
                            }
                        }
                    }
                }
                // (`setActiveBoundary`) (campaign.md, A border is its rectangle)
                // Every player loses the button, as the original's override is of no player, and a bot
                // only a train or a research, as the rest of an AI's orders ask no set (campaign.md,
                // A removed button bars what it orders).
                "commandbar_remove_button_objecttype" => {
                    let at = params.at(0).get("button");
                    map_bar_orders(ctx, map.data.get("buttons").at(at).get("orders"));
                }
                // The button takes the place of the one there (`doAddCommandBarButton`).
                "commandbar_add_button_objecttype_slot" => {
                    let at = params.at(0).get("button");
                    if at != () {
                        let button = map.data.get("buttons").at(at);
                        let replaced = button.get("replaced");
                        if replaced != () {
                            map_bar_orders(ctx, replaced);
                        }
                        map_allow_orders(ctx, button.get("orders"));
                    }
                }
                // Available, dimmed or hidden (`Player::setScienceAvailability`).
                "player_science_availability" => {
                    let player = params.at(0).get("player");
                    let perk = map.data.get("perks").at(params.at(1)).get("perk");
                    if player != () && perk != () {
                        let player = ctx.players[player];
                        switch params.at(2) {
                            0 => ctx.allow_perk(player, perk),
                            1 => ctx.bar_perk(player, perk, PerkBar::Dimmed),
                            2 => ctx.bar_perk(player, perk, PerkBar::Hidden),
                        }
                    }
                }
                // The button of its own set, at none (`doNamedUseCommandButtonAbility`,
                // `doTeamUseCommandButtonAbility`) (campaign.md, A press is its unit's order).
                "named_use_commandbutton_ability" | "team_use_commandbutton_ability" => {
                    let units = this.map_takers(ctx, map, params.at(0));
                    this.map_press(ctx, map, units, params.at(1), ());
                }
                // A button, or a power, at the unit (`doNamedUseCommandButtonAbilityOnNamed`,
                // `doTeamUseCommandButtonAbilityOnNamed`, `doNamedFireSpecialPowerAtNamed`).
                "named_use_commandbutton_ability_on_named"
                | "team_use_commandbutton_ability_on_named"
                | "named_fire_special_power_at_named" => {
                    let aim = this.map_aim(ctx, map, params.at(2));
                    if aim != () {
                        let units = this.map_takers(ctx, map, params.at(0));
                        this.map_press(ctx, map, units, params.at(1), #{ unit: aim });
                    }
                }
                // At the waypoint (`doNamedUseCommandButtonAbilityAtWaypoint`,
                // `doTeamUseCommandButtonAbilityAtWaypoint`, `doNamedFireSpecialPowerAtWaypoint`).
                "named_use_commandbutton_ability_at_waypoint"
                | "team_use_commandbutton_ability_at_waypoint"
                | "named_fire_special_power_at_waypoint" => {
                    let at = this.map_waypoint(ctx, params.at(2));
                    if at != () {
                        let units = this.map_takers(ctx, map, params.at(0));
                        this.map_press(ctx, map, units, params.at(1), #{ at: at });
                    }
                }
                // The countdown of a power its unit keeps, of seconds from now, or stopped and on
                // again (`doNamedSetSpecialPowerCountdown`, `doNamedStopSpecialPowerCountdown`)
                // (campaign.md, A stopped countdown is a modifier).
                "named_set_special_power_countdown" | "named_stop_special_power_countdown"
                | "named_start_special_power_countdown" => {
                    for unit in this.map_takers(ctx, map, params.at(0)) {
                        let order = this.map_press_of(map, unit, params.at(1));
                        if order == () || !order.get("power").get("own") {
                            continue;
                        }
                        if action.get("kind") == "named_set_special_power_countdown" {
                            let seconds = params.at(2);
                            let ms = if seconds > 0 { seconds * 1000 } else { 0 };
                            ctx.set_cooldown(unit, order.get("action"), ms);
                        } else {
                            let stopped = action.get("kind") == "named_stop_special_power_countdown";
                            this.map_hold(ctx, unit, "power_paused", stopped);
                        }
                    }
                }
                "map_switch_border" => {
                    let corners = params.at(0).get("corners");
                    if corners != () {
                        ctx.set_play_area(ground_point(corners.at(0)), ground_point(corners.at(1)));
                    }
                }
                // (`doSetBorderShroud`)
                "enable_border_shroud" => {
                    ctx.set_stage(#{ border: false });
                }
                "disable_border_shroud" => {
                    ctx.set_stage(#{ border: true });
                }
                // Wherever each looks (`doScreenShake`).
                "screen_shake" => {
                    ctx.shake(params.at(0));
                }
                "camera_add_shaker_at" => {
                    let at = this.map_waypoint(ctx, params.at(0));
                    if at != () {
                        ctx.tremble(at, #{
                            radius: params.at(3),
                            degrees: params.at(1),
                            ms: params.at(2),
                        });
                    }
                }
                // (`Object::doCommandFlash`)
                "named_flash" | "team_flash" => {
                    this.map_flash(ctx, map, params, "flash");
                }
                "named_flash_white" | "team_flash_white" => {
                    this.map_flash(ctx, map, params, "flash_white");
                }
                "disable_input" => {
                    ctx.set_stage(#{ input: false });
                }
                "enable_input" => {
                    ctx.set_stage(#{ input: true });
                }
                // (`setDrawIconUI`)
                "options_set_drawicon_ui_mode" => {
                    ctx.set_stage(#{ marks: params.at(0) });
                }
                // The frame's units stand still from its end, those made while it lasts from the
                // next frame, as the scripts run on (campaign.md, A frozen time holds every unit).
                "freeze_time" => {
                    if !ctx.state.map_frozen {
                        ctx.state.map_frozen = true;
                        map_freeze(ctx);
                    }
                }
                "unfreeze_time" => {
                    ctx.state.map_frozen = false;
                    for player in ctx.players {
                        for unit in player.units {
                            let frozen = unit.modifier("frozen");
                            if frozen != () {
                                ctx.remove_modifier(frozen);
                            }
                        }
                    }
                }
                // A sound the package made, heard by everyone as the original plays it to each
                // local player (`doPlaySoundEffect`).
                "play_sound_effect" => {
                    let sound = map.data.get("sounds").at(params.at(0)).get("sound");
                    if sound != () {
                        ctx.play_sound(sound);
                    }
                }
                // Its volume in place of its own, of each play to come and those playing
                // (`doSoundOverrideVolume`).
                "audio_override_volume_type" => {
                    let sound = map.data.get("sounds").at(params.at(0)).get("sound");
                    if sound != () {
                        ctx.set_sound_volume(sound, params.at(1));
                    }
                }
                // Its own volume again, of one sound or of each (`doSoundOverrideVolume`,
                // `doSoundEnableType`).
                "audio_restore_volume_type" | "sound_enable_type" => {
                    let sound = map.data.get("sounds").at(params.at(0)).get("sound");
                    if sound != () {
                        ctx.reset_sound_volume(sound);
                    }
                }
                "audio_restore_volume_all_type" | "sound_enable_all" => ctx.reset_sound_volumes(),
                // A sound plays no more until it is enabled (`setAudioEventEnabled`).
                "sound_disable_type" => {
                    let sound = map.data.get("sounds").at(params.at(0)).get("sound");
                    if sound != () {
                        ctx.set_sound_volume(sound, num(0));
                    }
                }
                // (`removeAudioEvent`, `removeDisabledEvents`)
                "sound_remove_type" => {
                    let sound = map.data.get("sounds").at(params.at(0)).get("sound");
                    if sound != () {
                        ctx.stop_sound(sound);
                    }
                }
                "sound_remove_all_disabled" => ctx.stop_silenced_sounds(),
                // A sound at a waypoint, or where a unit stands (`doPlaySoundEffectAt`,
                // `doSoundPlayFromNamed`).
                "play_sound_effect_at" => {
                    let sound = map.data.get("sounds").at(params.at(0)).get("sound");
                    let at = this.map_waypoint(ctx, params.at(1));
                    if sound != () && at != () {
                        ctx.play_sound_at(sound, at);
                    }
                }
                "sound_play_named" => {
                    let sound = map.data.get("sounds").at(params.at(0)).get("sound");
                    let at = this.map_holder_point(ctx, map, params.at(1));
                    if sound != () && at != () {
                        ctx.play_sound_at(sound, at);
                    }
                }
                // (`doAudioSetVolume`)
                "sound_set_volume" => ctx.set_volume(MixPart::Effects, params.at(0)),
                "speech_set_volume" => ctx.set_volume(MixPart::Speech, params.at(0)),
                "music_set_volume" => ctx.set_volume(MixPart::Music, params.at(0)),
                // A speech alone, or over the others, its subtitle shown for 8 seconds
                // (`doSpeechPlay`, `SUBTITLE_DURATION`).
                "speech_play" => {
                    let speech = map.data.get("sounds").at(params.at(0));
                    let sound = speech.get("sound");
                    if sound != () {
                        if params.at(1) {
                            ctx.play_sound(sound);
                        } else {
                            ctx.speak(sound);
                        }
                        let caption = speech.get("caption");
                        if caption != () {
                            ctx.show_caption(caption, 8000);
                        }
                    }
                }
                // (`Eva::setEvaEnabled`)
                "eva_set_enabled_disabled" => ctx.set_announcer(params.at(0)),
                // One the package made none of, as the campaigns' track of silence, is silence
                // (`doMusicTrackChange`).
                "music_set_track" => {
                    let at = params.at(0);
                    let music = map.data.get("music").at(at).get("music");
                    if music == () {
                        ctx.stop_music(params.at(1));
                    } else {
                        ctx.play_music(music, params.at(1), params.at(2));
                    }
                    this.music = at + 1;
                    this.music_from = this.frame;
                }
                // (`militarySubtitle`)
                "show_military_caption" => {
                    let caption = map.data.get("captions").at(params.at(0)).get("caption");
                    if caption != () {
                        ctx.show_caption(caption, params.at(1));
                    }
                }
                // (`doRadarCreateEvent`, `doObjectRadarCreateEvent`, `doTeamRadarCreateEvent`)
                "radar_create_event" => {
                    let at = params.at(0).get("point");
                    ctx.mark_minimap(map_mark(params.at(1)), ground_point(at));
                }
                "object_create_radar_event" => {
                    let at = this.map_holder_point(ctx, map, params.at(0));
                    if at != () {
                        ctx.mark_minimap(map_mark(params.at(1)), at);
                    }
                }
                "team_create_radar_event" => {
                    let at = this.map_team_point(ctx, params.at(0));
                    if at != () {
                        ctx.mark_minimap(map_mark(params.at(1)), at);
                    }
                }
                // (`doSetMoney`, `doGiveMoney`, which takes as far as none)
                // Whether the player builds its base (`Player::setCanBuildBase`): its `AIPlayer`
                // builds it, and its orders may build a structure (`Player::allowedToBuild`).
                "player_enable_base_construction" | "player_disable_base_construction" => {
                    let at = params.at(0).get("player");
                    if at != () && at < ctx.players.len() {
                        let barred = action.get("kind") == "player_disable_base_construction";
                        this.map_bases_paused(ctx, at, barred);
                        map_bar_making(ctx, ctx.players[at], "all:structure", barred);
                    }
                }
                // Whether the player builds its units (`Player::setCanBuildUnits`): its `AIPlayer`
                // builds its teams, and its orders may train a unit that is no structure
                // (`Player::allowedToBuild`), as its factories cancel each such train they queue
                // but a dozer's (`ProductionUpdate::update`).
                "player_enable_unit_construction" | "player_disable_unit_construction" => {
                    let at = params.at(0).get("player");
                    if at != () && at < ctx.players.len() {
                        let on = action.get("kind") == "player_enable_unit_construction";
                        this.map_ai_paused(ctx, at, on);
                        let player = ctx.players[at];
                        map_bar_making(ctx, player, "all:!structure", !on);
                        if !on {
                            ctx.cancel_trains(player, "all:!structure:!dozer");
                        }
                    }
                }
                "build_team" => {
                    this.build_map_team(ctx, map, scripts, params.at(0));
                }
                // A success raises a team's production priority, a failure lowers it, by its
                // template's own steps (`TeamPrototype::increaseAIPriorityForSuccess`).
                "team_increase_priority" | "team_decrease_priority" => {
                    let instance = this.map_instance(ctx, params.at(0));
                    if instance != () {
                        let team = this.map_team_of(instance);
                        let ai = map.data.get("teams").at(team).get("ai");
                        if ai != () {
                            let priority = ctx.state.map_ai_priority;
                            if action.get("kind") == "team_increase_priority" {
                                priority[team] += ai.get("rise") ?? 0;
                            } else {
                                priority[team] -= ai.get("fall") ?? 0;
                            }
                            ctx.state.map_ai_priority = priority;
                        }
                    }
                }
                // The seconds between a side's teams, which the original's action of the base's
                // speed sets (`ScriptActions::updateBaseConstructionSpeed`).
                "set_base_construction_speed" => {
                    let at = params.at(0).get("player");
                    let seconds = ctx.state.map_ai_seconds;
                    if at != () && at < seconds.len() {
                        seconds[at] = params.at(1);
                        ctx.state.map_ai_seconds = seconds;
                    }
                }
                "recruit_team" => {
                    this.recruit_map_team(ctx, map, params.at(0), params.at(1));
                }
                "team_available_for_recruitment" => {
                    this.set_map_recruitable(ctx, params.at(0), params.at(1));
                }
                "player_set_money" | "player_give_money" => {
                    let at = params.at(0).get("player");
                    if at != () {
                        let player = ctx.players[at];
                        let money = params.at(1);
                        if action.get("kind") == "player_give_money" {
                            money += player.resource("money");
                        }
                        ctx.set_resource(player, "money", max(money, 0));
                    }
                }
                // Up to the limit; a lower rank keeps the player's, as no call takes a level away
                // (`Player::setRankLevel`) (04-capabilities/progression.md, A player is raised to a
                // level).
                "player_set_ranklevel" => {
                    let at = params.at(0).get("player");
                    if at != () {
                        ctx.raise_player_level(ctx.players[at], "rank", max(params.at(1), 1));
                    }
                }
                // (`Player::grantScience`)
                "player_grant_science" => {
                    let at = params.at(0).get("player");
                    let perk = map.data.get("perks").at(params.at(1)).get("perk");
                    if at != () && perk != () {
                        ctx.grant_perk(ctx.players[at], perk);
                    }
                }
                // What its kills give its general (`Player::addSkillPoints`)
                // (04-capabilities/progression.md, A player's gains may be scaled).
                "player_affect_receiving_experience" => {
                    let at = params.at(0).get("player");
                    if at != () {
                        ctx.scale_player_xp(ctx.players[at], max(params.at(1), 0));
                    }
                }
                // The skill set its side buys from, from 1 (`Player::friend_setSkillset`)
                // (campaign.md, A side buys its skill set).
                "player_select_skillset" => {
                    let at = params.at(0).get("player");
                    if at != () {
                        let sets = ctx.state.map_ai_skillsets;
                        sets[at] = params.at(1) - 1;
                        ctx.state.map_ai_skillsets = sets;
                        let points = ctx.state.map_ai_points;
                        points[at] = -1;
                        ctx.state.map_ai_points = points;
                    }
                }
                // A unit a script bars from hiding holds the modifier every stealth requires the
                // lack of (`doNamedEnableStealth`) (campaign.md, A script's stealth is a modifier).
                "named_set_stealth_enabled" => {
                    for unit in this.map_takers(ctx, map, params.at(0)) {
                        this.map_hold(ctx, unit, "script_unstealthed", !params.at(1));
                    }
                }
                // A type's priority, or each type's of a list as it stands, in a set of target
                // priorities, which the call names, as a valid type creates it
                // (`ScriptEngine::setPriorityThing`) (04-capabilities/control.md, A unit may rank
                // its targets by a set of priorities). A set of -1, past those the script engine
                // holds, takes no call, as `findAttackInfo` makes none past them.
                "set_attack_priority_thing" => {
                    let set = params.at(0);
                    let types = if set < 0 { [] } else { this.map_types(ctx, map, params.at(1)) };
                    for unit_type in types {
                        ctx.set_target_priority(set, unit_type, params.at(2));
                    }
                    if !types.is_empty() {
                        name_map_priority_set(ctx, set);
                    }
                }
                // (`ScriptEngine::setPriorityKind`)
                "set_attack_priority_kind_of" => {
                    let set = params.at(0);
                    let tag = params.at(1).get("tag");
                    if set >= 0 && tag != () {
                        ctx.set_tag_target_priority(set, tag, params.at(2));
                    }
                    if set >= 0 {
                        name_map_priority_set(ctx, set);
                    }
                }
                // (`ScriptEngine::setPriorityDefault`)
                "set_default_attack_priority" => {
                    let set = params.at(0);
                    if set >= 0 {
                        ctx.set_default_target_priority(set, params.at(1));
                        name_map_priority_set(ctx, set);
                    }
                }
                // (`ScriptActions::updateNamedAttackPrioritySet`)
                "named_apply_attack_priority_set" => {
                    let set = map_given_set(ctx, params.at(1));
                    for unit in this.map_takers(ctx, map, params.at(0)) {
                        ctx.give_target_priorities(unit.id, set);
                    }
                }
                "team_apply_attack_priority_set" => {
                    this.prioritize_map_team(ctx, params.at(0), params.at(1));
                }
                // Each unit of the team goes to the neutral side, unmanned, and leaves the team
                // (`doTeamSetUnmanned`).
                "team_set_unmanned_status" => {
                    this.unman_map_team(ctx, params.at(0));
                }
                // (`Team::setControllingPlayer`)
                "team_transfer_to_player" => {
                    this.transfer_map_team(ctx, params.at(0), params.at(1));
                }
                // Each unit of the team walks to the unit of the type nearest the team's middle,
                // within the area (`doMoveTeamTowardsNearest`).
                "team_move_towards_nearest_object_type" => {
                    this.move_map_team_toward(ctx, map, params);
                }
                // The weather falls or not, as the match's stage shows it (`doWeather`).
                "show_weather" => ctx.set_stage(#{ weather: params.at(0) }),
                // The person's minimap, as the original forces or hides the local player's radar
                // (`Radar::forceOn`, `Radar::hide`).
                "radar_force_enable" => ctx.set_stage(#{ minimap_forced: true }),
                "radar_revert_to_normal" => ctx.set_stage(#{ minimap_forced: false }),
                "radar_disable" => ctx.set_stage(#{ minimap: false }),
                "radar_enable" => ctx.set_stage(#{ minimap: true }),
                // Of every player, as the original keeps one limit (`GameLogic::setRankLevelLimit`).
                "player_set_ranklevellimit" => {
                    for player in ctx.players {
                        ctx.cap_player_level(player, "rank", max(params.at(0), 1));
                    }
                }
                // (`doEnableOrDisableObjectDifficultyBonuses`)
                "object_allow_bonuses" => hold_solo_bonuses(ctx, params.at(0)),
                // Each wreck that dies while it holds sinks at its time's end over the original's
                // second (`SlowDeathBehavior::beginSlowDeath`).
                "scripting_override_hulk_lifetime" => {
                    let ms = params.at(0);
                    if ms < 0 {
                        ctx.reset_wreck_times();
                    } else {
                        ctx.set_wreck_times(ms, 1000);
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
        if holds && step == () && script.get("one_shot") {
            this.active[at] = false;
        }
        if team == () {
            break;
        }
        let next = this.nexts[-1];
        if next == () || next >= this.slots[team + 1] {
            break;
        }
        this.conds[-1] = next;
        this.nexts[-1] = next + 1;
    }
    if held {
        this.conds.pop();
        this.nexts.pop();
    }
}

// The places of the scripts a call of the subroutine `places` names runs, of the frame's run
// `this`: of the group of its name, a subroutine and active, its scripts that are none, else the
// script of its name, a subroutine, a call past sixteen deep running none (`callSubroutine`,
// `runScript`) (campaign.md, A subroutine runs as the frame does, to a depth). Its caller runs
// them, so a call deep takes one of Rhai's levels of calls.
fn map_called(map, scripts, places) {
    let group = places.get("group");
    let called = places.get("script");
    let run = [];
    if group != () {
        let entry = map.data.get("groups").at(group);
        if entry.get("subroutine") && this.groups[group] {
            for sub in entry.get("start")..entry.get("end") {
                if !scripts.at(sub).get("subroutine") {
                    run.push(sub);
                }
            }
        }
    } else if called != () && scripts.at(called).get("subroutine") {
        run.push(called);
    }
    run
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
        "counter" => map_compare(this.counters[params.at(0)], params.at(1), params.at(2)),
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
        // Its life as a share of its most, in whole percents, half up (`evaluateUnitHealth`).
        "unit_health" => {
            let unit = this.map_holder(ctx, map, params.at(0));
            if unit == () || this.map_fresh(unit.id) || !unit.is_alive {
                false
            } else {
                let most = unit.pool_max("life");
                let percent = ((unit.pool("life") * 100 + most / 2) / most).floor();
                map_compare(percent, params.at(1), params.at(2))
            }
        }
        // A side of the second's dealt damage to a unit of the first's in the match
        // (`evaluateSkirmishPlayerHasBeenAttackedByPlayer`) (04-capabilities/combat.md, A player
        // keeps who attacked it).
        "skirmish_player_has_been_attacked_by_player" => {
            let at = params.at(0).get("player");
            let by = params.at(1).get("player");
            at != () && by != () && ctx.players[at].has_been_attacked_by(ctx.players[by])
        }
        // A team of an instance that holds no object (`evaluateIsDestroyed`).
        "team_destroyed" => {
            let instance = this.map_instance(ctx, params.at(0));
            instance != () && !this.map_instance_holds(ctx, instance, ["projectile", "inert", "mine"])
        }
        // The instance the name gives when it names the team of the run, else any of its team's
        // instances, holds a unit (`evaluateHasUnits`).
        "team_has_units" => {
            let named = params.at(0);
            let instance = this.map_instance(ctx, named);
            let team = named.get("team");
            let held = this.calling ?? (if this.conds.is_empty() { () } else { this.conds[-1] });
            if team == () || (held != () && held == instance) {
                instance != () && this.map_instance_holds(ctx, instance, ["structure", "projectile", "mine"])
            } else {
                let found = false;
                for at in this.slots[team]..this.slots[team + 1] {
                    if this.map_instance_holds(ctx, at, ["structure", "projectile", "mine"]) {
                        found = true;
                        break;
                    }
                }
                found
            }
        }
        // Of any of its units (`evaluateTeamAttackedByPlayer`).
        "team_attacked_by_player" => {
            let at = params.at(1).get("player");
            let found = false;
            if at != () {
                for unit in this.map_team_units(ctx, params.at(0)) {
                    let by = unit.last_damaged_by;
                    if by != () && by == ctx.players[at] {
                        found = true;
                        break;
                    }
                }
            }
            found
        }
        // A unit of the type, or of one of the list, dealt the last damage
        // (`evaluateNamedAttackedByType`, `evaluateTeamAttackedByType`).
        "named_attacked_by_objecttype" | "team_attacked_by_objecttype" => {
            let types = this.map_types(ctx, map, params.at(1));
            let found = false;
            for unit in this.map_units_of(ctx, map, params.at(0)) {
                let by = unit.last_damaged_by_type;
                if by != () && types.contains(by) {
                    found = true;
                    break;
                }
            }
            found
        }
        // (`evaluateNamedInsideArea`)
        "named_inside_area" => this.map_stands(ctx, map, params) == true,
        // Of a unit gone too, but one made this frame, which stands nowhere yet
        // (`evaluateNamedOutsideArea`).
        "named_outside_area" => this.map_stands(ctx, map, params) == false,
        // As it moved over the area's edge the frame before (`evaluateNamedEnteredArea`,
        // `evaluateNamedExitedArea`) (04-capabilities/games.md, A watched region knows who came and
        // who left).
        "named_entered_area" | "named_exited_area" => {
            let id = this.map_holder_id(ctx, map, params.at(0));
            let area = this.map_area(ctx, params.at(1));
            if id == () || area == () {
                false
            } else if condition.get("kind") == "named_entered_area" {
                area.has_entered(id)
            } else {
                area.has_left(id)
            }
        }
        // (`Team::someInsideSomeOutside`, `Team::allInside`)
        "team_inside_area_partially" => this.map_team_inside(ctx, params),
        "team_inside_area_entirely" => {
            let stands = this.map_team_stands(ctx, params);
            stands.inside && !stands.outside
        }
        // None of it inside, of a team of no unit too, as it is neither partially nor entirely
        // inside; not while one made this frame stands nowhere yet (`evaluateTeamOutsideArea`).
        "team_outside_area_entirely" => {
            !this.map_team_inside(ctx, params) && !this.map_team_fresh(ctx, params.at(0))
        }
        // (`Team::didPartialEnter`, `Team::didAllEnter`, `Team::didPartialExit`)
        "team_entered_area_partially" => this.map_team_moved(ctx, params).entered,
        "team_entered_area_entirely" => {
            this.map_team_moved(ctx, params).entered && !this.map_team_stands(ctx, params).outside
        }
        "team_exited_area_partially" => this.map_team_moved(ctx, params).left,
        // The player's units of the type, or of the list's types, that stand in the area
        // (`evaluatePlayerHasUnitTypeInArea`) (campaign.md, An area counts the units in the world).
        "player_has_comparison_unit_type_in_trigger_area" => {
            let units = this.map_player_inside(ctx, params.at(0), params.at(4));
            if units == () {
                false
            } else {
                let types = this.map_types(ctx, map, params.at(3));
                let count = 0;
                for unit in units {
                    if types.contains(unit.unit_type) {
                        count += 1;
                    }
                }
                map_compare(count, params.at(1), params.at(2))
            }
        }
        // (`evaluatePlayerHasUnitKindInArea`)
        "player_has_comparison_unit_kind_in_trigger_area" => {
            let units = this.map_player_inside(ctx, params.at(0), params.at(4));
            let tag = params.at(3).get("tag");
            if units == () || tag == () {
                false
            } else {
                let count = 0;
                for unit in units {
                    if unit.has_tag(tag) {
                        count += 1;
                    }
                }
                map_compare(count, params.at(1), params.at(2))
            }
        }
        // A unit of the player's but a projectile (`evaluateSkirmishPlayerHasUnitsInArea`,
        // `evaluateSkirmishPlayerIsOutsideArea`).
        "skirmish_player_has_units_in_area" | "skirmish_player_is_outside_area" => {
            let units = this.map_player_inside(ctx, params.at(0), params.at(1));
            if units == () {
                false
            } else {
                let has = false;
                for unit in units {
                    if !unit.has_tag("projectile") {
                        has = true;
                        break;
                    }
                }
                has == (condition.get("kind") == "skirmish_player_has_units_in_area")
            }
        }
        // What the player's units there cost to build (`evaluateSkirmishValueInArea`).
        "skirmish_value_in_area" => {
            let units = this.map_player_inside(ctx, params.at(0), params.at(3));
            if units == () {
                false
            } else {
                let value = 0;
                for unit in units {
                    let of_type = unit.unit_type;
                    value += ctx.cost(`train_${of_type}`, "money")
                        ?? ctx.cost(`build_${of_type}`, "money") ?? 0;
                }
                map_compare(value, params.at(1), params.at(2))
            }
        }
        // One the player sees and no script holds (`evaluateNamedDiscovered`,
        // `evaluateTeamDiscovered`).
        "named_discovered" | "team_discovered" => {
            let at = params.at(1).get("player");
            let found = false;
            if at != () {
                let player = ctx.players[at];
                for unit in this.map_units_of(ctx, map, params.at(0)) {
                    if unit.modifier("held") == () && player.can_see(unit) {
                        found = true;
                        break;
                    }
                }
            }
            found
        }
        // A unit of the player's, of the type or of one of the list, as near as the named unit
        // sees, center to center, but one hidden from its team (`evaluateTypeSighted`).
        "type_sighted" => {
            let unit = this.map_living(ctx, map, params.at(0));
            let at = params.at(2).get("player");
            if unit == () || at == () {
                false
            } else {
                let types = this.map_types(ctx, map, params.at(1));
                map_sights(ctx, unit, ctx.players[at], types, ())
            }
        }
        // The same of any type, each a unit the named one's team regards so (`evaluateEnemySighted`).
        "enemy_sighted" => {
            let unit = this.map_living(ctx, map, params.at(0));
            let at = params.at(2).get("player");
            let regard = map_relation(params.at(1));
            unit != () && at != () && map_sights(ctx, unit, ctx.players[at], (), regard)
        }
        // Once as many frames passed as the sound lasts since a condition first asked, then not
        // until they pass again; a sound the package made none of lasts none (`isSpeechComplete`,
        // `isAudioComplete`).
        "has_finished_speech" | "has_finished_audio" => {
            let at = params.at(0);
            if this.ends[at] == 0 {
                let ms = map.data.get("sounds").at(at).get("ms") ?? 0;
                this.ends[at] = this.frame + ms * 30 / 1000;
            }
            let ended = this.frame >= this.ends[at];
            if ended {
                this.ends[at] = 0;
            }
            ended
        }
        // No move, turn, zoom or pitch runs (`isCameraMovementFinished`).
        "camera_movement_finished" => {
            for end in this.camera_ends ?? ctx.state.map_camera_ends {
                if this.frame < end {
                    return false;
                }
            }
            true
        }
        // The music the scripts set last is of the name, and played through as often
        // (`hasMusicTrackCompleted`).
        "music_track_has_completed" => {
            let at = params.at(0);
            let ms = map.data.get("music").at(at).get("ms");
            this.music == at + 1 && ms != ()
                && (this.frame - this.music_from) * 1000 >= params.at(1) * ms * 30
        }
        // The credits stand so to the player's money (`evaluatePlayerHasCredits`).
        "player_has_credits" => {
            let at = params.at(2).get("player");
            at != () && map_compare(params.at(0), params.at(1), ctx.players[at].resource("money"))
        }
        // The player's living units that are no site, those inside a container among them, of the type
        // or of those of the list, stand so to the count (`evaluatePlayerUnitCondition`).
        "player_has_object_comparison" => {
            let at = params.at(0).get("player");
            at != () && {
                let types = this.map_types(ctx, map, params.at(3));
                map_compare(this.map_unit_count(ctx, at, types), params.at(1), params.at(2))
            }
        }
        // (`evaluateUnitHasObjectStatus`)
        "unit_has_object_status" => {
            let unit = this.map_living(ctx, map, params.at(0));
            let tag = params.at(1).get("tag");
            unit != () && tag != () && unit.has_tag(tag)
        }
        // (`evaluateNamedHasFreeContainerSlots`)
        "named_has_free_container_slots" => {
            let unit = this.map_living(ctx, map, params.at(0));
            unit != () && (unit.room ?? 0) > 0
        }
        _ => false,
    }
}

// Whether `a` stands to `b` as `operator` compares them.
fn map_compare(a, operator, b) {
    switch operator {
        "<" => a < b,
        "<=" => a <= b,
        "==" => a == b,
        ">=" => a >= b,
        ">" => a > b,
        _ => a != b,
    }
}

// The relation the original's `Relationship` numbers `regard`.
fn map_relation(regard) {
    switch regard {
        0 => Relation::Hostile,
        1 => Relation::Neutral,
        _ => Relation::Friendly,
    }
}

// Whether a living unit of `player`, of one of `types` unless `()`, and of a team `unit`'s regards
// as `relation` unless `()`, stands as near `unit` as it sees, center to center on the ground
// plane, and `unit`'s team sees it.
fn map_sights(ctx, unit, player, types, relation) {
    let reach = unit.sight_range;
    let from = unit.position;
    for other in player.units {
        if types != () && !types.contains(other.unit_type) {
            continue;
        }
        let x = other.position.x - from.x;
        let z = other.position.z - from.z;
        if x * x + z * z > reach * reach || !unit.can_see(other) {
            continue;
        }
        if relation == () || ctx.relation(unit.team, other.team) == relation {
            return true;
        }
    }
    false
}

// The area `named` names, of the frame's run `this`; `()` for a name of none.
fn map_area(ctx, named) {
    let at = named.get("area");
    if at == () {
        return ();
    }
    if this.areas == () {
        this.areas = ctx.map.markers("area");
    }
    this.areas[at]
}

// How many living, complete units of `types` the player of place `at` holds, of the frame's run
// `this`: those the last tick ended with, and those made this frame.
fn map_unit_count(ctx, at, types) {
    let player = ctx.players[at];
    let count = 0;
    for unit_type in types {
        count += ctx.unit_count(player, unit_type);
    }
    for made in this.fresh.values() {
        if made.player == at && types.contains(made.unit_type) {
            count += 1;
        }
    }
    count
}

// The unit types `named` means, of the frame's run `this`: the one it names, or those its list
// holds; none for a name of neither.
fn map_types(ctx, map, named) {
    let unit_type = named.get("unit_type");
    if unit_type != () {
        return [unit_type];
    }
    let list = named.get("list");
    if list == () {
        return [];
    }
    let key = `${list}`;
    let types = this.lists[key];
    if types == () {
        types = [];
        let entry = map.data.get("lists").at(list);
        let start = entry.get("start");
        let members = entry.get("types");
        let listed = this.listed ?? ctx.state.map_listed;
        for at in 0..members.len() {
            if listed[start + at] {
                types.push(members.at(at));
            }
        }
        this.lists[key] = types;
    }
    types
}

// Puts the type `named` names in its list, or takes it from it, of the frame's run `this`.
fn map_list_type(ctx, named, listed) {
    let member = named.get("member");
    if member != () {
        this.listed = this.listed ?? ctx.state.map_listed;
        this.listed[member] = listed;
        this.lists = #{};
    }
}

// Where the unit of the id `id` stands, living, one inside a container where that stands; `()`
// for one dead or gone.
fn map_place(ctx, id) {
    let unit = ctx.unit(id) ?? ctx.container_of(id);
    if unit == () || !unit.is_alive { () } else { unit.position }
}

// Whether the unit and the area `params` name first, of the frame's run `this`, stand one in the
// other; false for a unit gone or a name of neither, `()` for one made this frame.
fn map_stands(ctx, map, params) {
    let id = this.map_holder_id(ctx, map, params.at(0));
    let area = this.map_area(ctx, params.at(1));
    if id == () || area == () {
        return false;
    }
    if this.map_fresh(id) {
        return ();
    }
    let at = map_place(ctx, id);
    at != () && area.has_point(at)
}

// The ids of the units of the team `params` names first whose surfaces it names third, of the
// frame's run `this`, as `locoSetMatches` takes them: 1 those on the ground, those inside a
// container among them, 2 those that fly, 3 both; none dead, inert or made this frame.
fn map_team_movers(ctx, params) {
    let movers = [];
    let instance = this.map_instance(ctx, params.at(0));
    if instance == () {
        return movers;
    }
    for at in this.starts[instance]..this.starts[instance + 1] {
        let id = this.ids[at];
        if !this.map_fresh(id) && map_mover(ctx, id, params.at(2)) {
            movers.push(id);
        }
    }
    movers
}

// Whether the unit of the id `id`, made before this frame, is of `surfaces`, as
// `map_team_movers` takes it: in the world, living, not inert, on the ground or flying by its tag;
// else on the ground.
fn map_mover(ctx, id, surfaces) {
    let unit = ctx.unit(id);
    let surface = 1;
    if unit != () {
        if !unit.is_alive || unit.has_tag("inert") {
            return false;
        }
        if unit.has_tag("aircraft") {
            surface = 2;
        }
    }
    (surfaces & surface) != 0
}

// Whether a unit of the team `params` names stands in the area it names, of the frame's run
// `this`, as `map_team_stands` finds one inside: each asked of the area, as the engine found them
// (09-zero-hour.md, An area's units are the engine's to find).
fn map_team_inside(ctx, params) {
    let area = this.map_area(ctx, params.at(1));
    if area == () {
        return false;
    }
    let instance = this.map_instance(ctx, params.at(0));
    if instance == () {
        return false;
    }
    for at in this.starts[instance]..this.starts[instance + 1] {
        let id = this.ids[at];
        if area.has_unit(id) && map_mover(ctx, id, params.at(2)) {
            return true;
        }
    }
    false
}

// Whether a unit of the team `named` names was made this frame, of the frame's run `this`.
fn map_team_fresh(ctx, named) {
    if this.fresh.is_empty() {
        return false;
    }
    let instance = this.map_instance(ctx, named);
    if instance == () {
        return false;
    }
    for at in this.starts[instance]..this.starts[instance + 1] {
        if this.map_fresh(this.ids[at]) {
            return true;
        }
    }
    false
}

// How the units of the team `params` names stand to the area it names, of the frame's run `this`:
// whether one stands `inside` and one `outside`; none of a name of no area.
fn map_team_stands(ctx, params) {
    let stands = #{ inside: false, outside: false };
    let area = this.map_area(ctx, params.at(1));
    if area == () {
        return stands;
    }
    for id in this.map_team_movers(ctx, params) {
        let at = map_place(ctx, id);
        if at != () {
            if area.has_point(at) {
                stands.inside = true;
            } else {
                stands.outside = true;
            }
        }
    }
    stands
}

// Whether a unit of the team `params` names came into the area it names since the frame before,
// and whether one left it, of the frame's run `this`.
fn map_team_moved(ctx, params) {
    let moved = #{ entered: false, left: false };
    let area = this.map_area(ctx, params.at(1));
    if area == () {
        return moved;
    }
    for id in this.map_team_movers(ctx, params) {
        moved.entered = moved.entered || area.has_entered(id);
        moved.left = moved.left || area.has_left(id);
    }
    moved
}

// The living units in the world of the player `side` names that stand in the area `named` names,
// but the inert, of the frame's run `this`, as the area finds them; `()` for a name of no player
// or no area (09-zero-hour.md, An area's units are the engine's to find).
fn map_player_inside(ctx, side, named) {
    let at = side.get("player");
    let area = this.map_area(ctx, named);
    if at == () || area == () {
        return ();
    }
    let units = [];
    for unit in area.units_of(ctx.players[at]) {
        if !unit.has_tag("inert") {
            units.push(unit);
        }
    }
    units
}

// Sets how the player or the team `of` names regards the one `to` names, `regard` the original's
// `Relationship` number, or, for `()`, no longer apart from how their players do, of the frame's run
// `this`; nothing for a player of none or a team of no instance. A team it names first, but a
// player's own, takes the next of the mode's teams apart, the units of each of its instances with
// it; past them it changes nothing (campaign.md, A map's team that regards apart is a team of its
// own).
fn override_map_relation(ctx, of, to, regard) {
    this.map_overrides(ctx);
    let codes = [];
    let named = [];
    for side in [of, to] {
        let code = side.get("player");
        if code == () {
            let instance = this.map_instance(ctx, side);
            if instance == () {
                return;
            }
            let team = this.map_team_of(instance);
            if !this.apart.contains(team) {
                if this.apart.len() + named.len() >= ctx.params.apart_teams.len() {
                    print(`no team apart left for the map's team ${team}`);
                    return;
                }
                if !named.contains(team) {
                    named.push(team);
                }
            }
            code = 16 + team;
        }
        codes.push(code);
    }
    let pair = codes[0] * 65536 + codes[1];
    let at = this.pairs.index_of(pair);
    if regard == () && at < 0 {
        return;
    }
    this.overridden = true;
    if regard == () {
        this.pairs.remove(at);
        this.overrides.remove(at);
    } else if at < 0 {
        this.pairs.push(pair);
        this.overrides.push(regard);
    } else {
        this.overrides[at] = regard;
    }
    for team in named {
        this.set_map_team_apart(ctx, team);
    }
    this.relate_map_parties(ctx, codes[0], codes[1]);
}

// Reads the overrides the frame's run `this` keeps, once a frame that reads or changes them: the
// map's teams they name, `apart`, and, of each, the pair of codes it relates and its regard.
fn map_overrides(ctx) {
    if this.apart == () {
        this.apart = ctx.state.map_teams_apart;
        this.pairs = ctx.state.map_override_pairs;
        this.overrides = ctx.state.map_override_regards;
    }
}

// Puts the map's team `team` among those an override names, of the frame's run `this`: its units on
// its team apart, which then regards each other as `map_party_regard` finds; a player's own team
// stays its player's.
fn set_map_team_apart(ctx, team) {
    this.apart.push(team);
    let entry = ctx.map.data.get("teams").at(team);
    if entry.get("kept") == true {
        return;
    }
    let player = this.map_team_player(ctx, team);
    if player != () {
        for at in this.starts[this.slots[team]]..this.starts[this.slots[team + 1]] {
            ctx.capture(this.ids[at], ctx.players[player], this.map_side(ctx, team));
        }
    }
    this.relate_map_parties(ctx, 16 + team, ());
    this.relate_map_parties(ctx, (), 16 + team);
}

// The engine's team of the units of the map's team `team`, of the frame's run `this`: its team
// apart once an override names it, else its player's, or the neutral one.
fn map_side(ctx, team) {
    this.map_overrides(ctx);
    let entry = ctx.map.data.get("teams").at(team);
    let apart = this.apart.index_of(team);
    if apart >= 0 && entry.get("kept") != true {
        return ctx.params.apart_teams[apart];
    }
    let player = this.map_team_player(ctx, team);
    if player == entry.get("player") { entry.get("team") } else { ctx.players[player].team }
}

// The place of the player that controls the map's team `team`, of the frame's run `this`, `()` for
// the neutral side's: its map's, until a script gives the team to another
// (`TeamPrototype::setControllingPlayer`) (campaign.md, A transfer gives the team its player).
fn map_team_player(ctx, team) {
    this.map_kept(ctx);
    let player = this.team_players[team];
    if player < 0 { () } else { player }
}

// The map's parties that regard each other, of the frame's run `this`, each of an engine's team of
// its own, `side`: each player, with its own team of the map's once an override names it; each other
// team an override names, with its player, `()` for the neutral side's; and the neutral side.
fn map_parties(ctx) {
    let parties = [];
    for at in 0..ctx.map.players.len() {
        parties.push(#{ player: at, team: (), side: ctx.players[at].team });
    }
    let teams = ctx.map.data.get("teams");
    for team in this.apart {
        let entry = teams.at(team);
        let player = this.map_team_player(ctx, team);
        if entry.get("kept") == true {
            parties[player].team = 16 + team;
        } else {
            parties.push(#{ player: player, team: 16 + team, side: this.map_side(ctx, team) });
        }
    }
    parties.push(#{ player: (), team: (), side: "neutral" });
    parties
}

// Sets how each party of the player or the team of the code `of` regards each of `to`'s, of the
// frame's run `this`, `()` any party: a code is a player's place, or 16 past a team's.
fn relate_map_parties(ctx, of, to) {
    this.map_overrides(ctx);
    let froms = [];
    let tos = [];
    for party in this.map_parties(ctx) {
        if of == () || party.player == of || party.team == of {
            froms.push(party);
        }
        if to == () || party.player == to || party.team == to {
            tos.push(party);
        }
    }
    for a in froms {
        for b in tos {
            if a.side != b.side {
                ctx.set_relation(a.side, b.side, map_relation(this.map_party_regard(ctx, a, b)));
            }
        }
    }
}

// How the party `a` regards the party `b`, of the frame's run `this`, as the original's
// `Relationship` numbers it: its team's override of the other's team, then of its player, then its
// player's of the other's team, else as their players do, a friend of its own player's and neutral
// to the neutral side (`Team::getRelationship`, `Player::getRelationship`).
fn map_party_regard(ctx, a, b) {
    for of in [a.team, a.player] {
        for to in [b.team, b.player] {
            if of != () && to != () {
                let at = this.pairs.index_of(of * 65536 + to);
                if at >= 0 {
                    return this.overrides[at];
                }
            }
        }
    }
    if a.player == b.player {
        2
    } else if a.player == () || b.player == () {
        1
    } else {
        this.regards[a.player * ctx.map.players.len() + b.player]
    }
}

// Sets the counter `counter` of the frame's run `this` to `frames`, counting down.
fn set_map_timer(counter, frames) {
    this.counters[counter] = frames;
    this.timers[counter] = true;
    this.map_wake();
}

// Puts the script at `at`, which the import marks as one that sleeps, whose `conditions` did not
// hold, to sleep, of the frame's run `this`: its next evaluation waits for the frame where a
// counting timer it reads expires or a counter it compares counts down, or for a script's write
// of a flag, a counter or a timer, as its frames between evaluations are none (09-zero-hour.md,
// A script of the scripts' state sleeps until that state turns).
fn map_sleep(at, conditions) {
    let wake = 1 << 62;
    for any in 0..conditions.len() {
        let all = conditions.at(any);
        for each in 0..all.len() {
            let condition = all.at(each);
            let kind = condition.get("kind");
            if kind != "flag" {
                let counter = condition.get("params").at(0);
                if this.timers[counter] && this.counters[counter] >= 0 {
                    if kind == "counter" {
                        wake = min(wake, this.frame + 1);
                    } else if this.counters[counter] >= 1 {
                        wake = min(wake, this.frame + this.counters[counter]);
                    }
                }
            }
        }
    }
    // A script is listed exactly while its next frame is past 0, as a wake is: one its timer's
    // frame woke stays listed until a write wakes them all.
    if this.next[at] == 0 {
        this.sleeping.push(at);
    }
    this.next[at] = wake;
}

// Wakes each script asleep, of the frame's run `this`, as a script writes a flag, a counter or a
// timer.
fn map_wake() {
    for at in this.sleeping {
        this.next[at] = 0;
    }
    this.sleeping.clear();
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

// Bars `player` from making the units `filter` selects when `barred`, else allows it again.
fn map_bar_making(ctx, player, filter, barred) {
    if barred {
        ctx.bar_making(player, filter);
    } else {
        ctx.allow_making(player, filter);
    }
}

// Bars every person from each of `orders`, what a script's button orders of each type, and a bot
// from those it asks its set for.
fn map_bar_orders(ctx, orders) {
    for at in 0..orders.len() {
        let order = orders.at(at);
        let unit_type = order.get("unit_type");
        let command = order.get("command");
        for player in ctx.players {
            if player.is_bot && order.get("bots") != true {
                continue;
            }
            if command != () {
                ctx.bar_command(player, unit_type, map_command(command));
            } else {
                ctx.bar_action(player, unit_type, order.get("action"));
            }
        }
    }
}

// Allows every player each of `orders` again.
fn map_allow_orders(ctx, orders) {
    for at in 0..orders.len() {
        let order = orders.at(at);
        let unit_type = order.get("unit_type");
        let command = order.get("command");
        for player in ctx.players {
            if command != () {
                ctx.allow_command(player, unit_type, map_command(command));
            } else {
                ctx.allow_action(player, unit_type, order.get("action"));
            }
        }
    }
}

// The command the import names `name`.
fn map_command(name) {
    switch name {
        "Sell" => UnitCommand::Sell,
        "AttackMove" => UnitCommand::AttackMove,
        "Guard" => UnitCommand::Guard,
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

// The place of `point`, its `x` and `z`, on the map's 0.
fn ground_point(point) {
    vector(point.at(0), 0, point.at(1))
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

// Holds every player's units that are not held yet, and all they do, as a frozen time does.
fn map_freeze(ctx) {
    for player in ctx.players {
        for unit in player.units {
            if unit.modifier("frozen") == () {
                ctx.add_modifier(unit, "frozen");
            }
        }
    }
}

// The table `move_camera` takes of `change`, an entry of the map's data: its points of the ground at
// height 0, as the camera stands over the ground there.
fn camera_table(change) {
    let table = #{};
    for part in ["at", "toward"] {
        let point = change.get(part);
        if point != () {
            table[part] = ground_point(point);
        }
    }
    for part in ["yaw", "turn", "height", "tilt", "ms", "hold_ms", "ease_in_ms", "ease_out_ms"] {
        let value = change.get(part);
        if value != () {
            table[part] = value;
        }
    }
    table
}

// Changes the camera by `table`, made of the map's `change`, and writes down the frame each of what
// it changes ends at, the next at the soonest, of the frame's run `this`: its place or its facing,
// its height, and its tilt.
fn map_camera(ctx, change, table) {
    ctx.move_camera(table);
    let frames = ((change.get("ms") + (change.get("hold_ms") ?? 0)) * 30 + 999) / 1000;
    let end = this.frame + max(frames, 1);
    if this.camera_ends == () {
        this.camera_ends = ctx.state.map_camera_ends;
        this.camera_ends.pad(3, 0);
    }
    if "at" in table || "toward" in table || "turn" in table {
        this.camera_ends[0] = end;
    }
    if "height" in table {
        this.camera_ends[1] = end;
    }
    if "tilt" in table {
        this.camera_ends[2] = end;
    }
}

// Flashes the units the first of `params` names by the modifier `modifier` for as many seconds as
// the second, each half second, as `doNamedFlash` counts a flash each 15 frames, the modifier gone
// before one more would come (campaign.md, A flash is a modifier).
fn map_flash(ctx, map, params, modifier) {
    let ms = params.at(1) * 1000 - 250;
    if ms > 0 {
        for unit in this.map_takers(ctx, map, params.at(0)) {
            ctx.add_modifier(unit, modifier, ms);
        }
    }
}

// The living unit that holds the name `named` gives, of the frame's run `this`, as `map_holder`
// finds it, as a condition reads it; `()` for one dead or gone, a name of no unit, or a unit made
// this frame, which spawns as the call ends and is read from the next (campaign.md, A made unit
// takes orders in its frame).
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

// Whether `unit` takes no damage, of the frame's run `this`, by the flag a script set this frame,
// else by its tag, which the flag's modifier gives it as the frame ends.
fn map_unhurt(unit) {
    this.unhurt[`${unit.id}`] ?? unit.has_tag("indestructible")
}

// Whether the unit of the id `id` was made this frame, of the frame's run `this`.
fn map_fresh(id) {
    !this.fresh.is_empty() && `${id}` in this.fresh
}

// The unit of the id `id`, of the frame's run `this`, living or dead: one made this frame as its
// spawn gave it, else as the match holds it; `()` once gone.
fn map_unit(ctx, id) {
    let made = this.fresh[`${id}`];
    if made != () { made.unit } else { ctx.unit(id) }
}

// The unit that holds the name `named` gives, of the frame's run `this`, living or dead, as
// `getUnitNamed` finds it: the newest a script made of the name, else the one `map` placed of it;
// `()` for a name of no unit, or a unit gone (campaign.md, A name is its newest unit's).
fn map_holder(ctx, map, named) {
    let id = this.map_holder_id(ctx, map, named);
    if id == () { () } else { this.map_unit(ctx, id) }
}

// The id of the unit that holds the name `named` gives, of the frame's run `this`, as
// `map_holder` finds it, out of the world or not, and for `<This Object>` the one the script that
// runs after a script runs for; `()` for a name of no unit.
fn map_holder_id(ctx, map, named) {
    if named.get("this") != () {
        return this.unit;
    }
    this.map_kept(ctx);
    let made = this.holders[named.get("name")];
    if made >= 0 {
        return made;
    }
    let place = named.get("unit");
    if place == () { () } else { map.unit(place).id }
}

// Where the unit that holds the name `named` gives stands, of the frame's run `this`, living or
// dead, or where what it rides in stands; `()` for a name of no unit, or a unit gone.
fn map_holder_point(ctx, map, named) {
    let id = this.map_holder_id(ctx, map, named);
    if id == () {
        return ();
    }
    let unit = this.map_unit(ctx, id) ?? ctx.container_of(id);
    if unit == () { () } else { this.map_at(unit) }
}

// The mark of the original's radar event of the number `event`: an attack's of
// `RADAR_EVENT_UNDER_ATTACK`, else an information's, whose color the minimap has alone
// (09-zero-hour.md, A script's radar event is an attack or an information).
fn map_mark(event) {
    if event == 3 { MinimapMark::Attack } else { MinimapMark::Information }
}

// Whether a script made a unit of the name `named` gives, of the frame's run `this`.
fn map_named_made(ctx, named) {
    if named.get("this") != () {
        return this.unit != ();
    }
    this.map_kept(ctx);
    this.holders[named.get("name")] >= 0
}

// Reads into the frame's run `this`, once a frame and only a frame that asks, the kept units from
// the mode's state: their ids, each instance's together, the start of each instance's, the
// instances of each team together, newest first, where each team's start, each instance's state,
// and the id of each name's newest unit a script made, -1 for none, so a frame that names none
// reads none, and no read walks a list but its own team's (campaign.md, A team is its
// prototype's newest instance), and the teams the map's computer sides build and recruit, whose
// instances move with them. An instance's state is bits: 1 active, 2 set created, yet to run
// its team's creation's script, as `Team::setActive` sets it; 16 recruited from or not by a
// script's word, 32, whatever its team says (`Team::setRecruitable`); and of the frame alone, 4
// left by its units, so it stays to the frame's end, as `TeamPrototype::updateState` deletes an
// empty one then, and 8 running its creation's script.
fn map_kept(ctx) {
    if this.ids == () {
        this.ids = ctx.state.map_unit_ids;
        this.starts = ctx.state.map_team_starts;
        this.slots = ctx.state.map_team_slots;
        this.states = ctx.state.map_team_states;
        this.team_players = ctx.state.map_team_players;
        this.holders = ctx.state.map_name_holders;
        let queue = ctx.state.map_ai_queue;
        if !queue.is_empty() {
            this.queue = map_queue_read(queue);
        }
        this.map_others(ctx);
    }
}

// Finds, for the frame's run `this`, the players' own teams, yet to gather, and the units on the
// map's other teams, as the frame starts: a script that moves one of them leaves it to its player
// in the view to the frame's end (campaign.md, A player's own team is its units of no other).
fn map_others(ctx) {
    let teams = ctx.map.data.get("teams") ?? [];
    this.own = [];
    for team in 0..teams.len() {
        let entry = teams.at(team);
        if entry.get("kept") == true && this.map_team_player(ctx, team) != () {
            this.own.push(team);
        }
    }
    if this.own.is_empty() {
        return;
    }
    for team in 0..teams.len() {
        if teams.at(team).get("kept") != true {
            for at in this.starts[this.slots[team]]..this.starts[this.slots[team + 1]] {
                this.others[`${this.ids[at]}`] = true;
            }
        }
    }
}

// Gathers the units of the player's own team `team`, of the frame's run `this`, once a frame, as a
// script first names it: the player's on no other of the map's teams, riders among them, but
// projectiles (campaign.md, A player's own team is its units of no other).
fn map_own(ctx, team) {
    this.own.remove(this.own.index_of(team));
    let units = [];
    for unit in ctx.players[this.map_team_player(ctx, team)].units {
        if unit.has_tag("projectile") {
            continue;
        }
        if !(`${unit.id}` in this.others) {
            units.push(unit.id);
        }
        for rider in unit.passengers {
            if !(`${rider}` in this.others) {
                units.push(rider);
            }
        }
    }
    let instance = this.slots[team];
    let start = this.starts[instance];
    let len = this.starts[instance + 1] - start;
    let had = this.ids.extract(start, len);
    if had != units {
        this.map_prioritize(ctx, team, units);
        let held = #{};
        for id in had {
            held[`${id}`] = true;
        }
        let joined = [];
        for id in units {
            if !(`${id}` in held) {
                joined.push(id);
            }
        }
        this.map_moods(ctx, team, joined);
        this.ids.splice(start, len, units);
        this.map_shift_starts(instance, units.len() - len);
        this.kept_changed = true;
    }
}

// Moves each instance's start past instance `instance` by `by`, of the frame's run `this`.
fn map_shift_starts(instance, by) {
    for at in (instance + 1)..this.starts.len() {
        this.starts[at] += by;
    }
}

// The instance the team the param `named` names means, of the frame's run `this`, as
// `getTeamNamed` finds it: the calling team's, or the condition team's, of its prototype, else its
// newest, a singleton's only while active, and the calling or else the condition team's for `<This
// Team>`; `()` for a team of none, or a param of no team.
fn map_instance(ctx, named) {
    let team = named.get("team");
    let cond = if this.conds.is_empty() { () } else { this.conds[-1] };
    if team == () {
        return if named.get("this") == "team" { this.calling ?? cond } else { () };
    }
    this.map_kept(ctx);
    if this.own.contains(team) {
        this.map_own(ctx, team);
    }
    for held in [this.calling, cond] {
        if held != () && held >= this.slots[team] && held < this.slots[team + 1] {
            return held;
        }
    }
    this.map_prune(ctx, team);
    let newest = this.slots[team];
    if newest == this.slots[team + 1] {
        return ();
    }
    let entry = ctx.map.data.get("teams").at(team);
    let inactive = (this.states[newest] & 1) == 0;
    if entry.get("singleton") == true && inactive { () } else { newest }
}

// The instance of the team `team` a unit made on it joins, of the frame's run `this`, as
// `createTeam` makes one where `getTeamNamed` finds none: its newest, a singleton's set active,
// else a new active one.
fn map_instance_made(ctx, team) {
    let found = this.map_instance(ctx, #{ team: team });
    if found != () {
        return found;
    }
    let entry = ctx.map.data.get("teams").at(team);
    let first = this.slots[team];
    if entry.get("singleton") == true && first < this.slots[team + 1] {
        this.map_activate(first);
        return first;
    }
    let made = this.map_new_instance(team);
    this.map_activate(made);
    made
}

// The team of the instance `instance`, of the frame's run `this`.
fn map_team_of(instance) {
    let team = 0;
    while this.slots[team + 1] <= instance {
        team += 1;
    }
    team
}

// Sets the instance `instance` active, of the frame's run `this`, which then runs its team's
// creation's script as the next frame starts, as `Team::setActive` sets it created.
fn map_activate(instance) {
    if (this.states[instance] & 1) == 0 {
        this.states[instance] += 3;
        this.kept_changed = true;
    }
}

// A new inactive instance of the team `team`, of no unit, its newest, of the frame's run `this`,
// which keeps its calling and condition teams' places, as `createInactiveTeam` prepends one to
// its prototype's list.
fn map_new_instance(team) {
    let at = this.slots[team];
    this.starts.insert(at, this.starts[at]);
    this.states.insert(at, 0);
    for later in (team + 1)..this.slots.len() {
        this.slots[later] += 1;
    }
    this.map_shift_held(at, 1);
    this.kept_changed = true;
    at
}

// The places of the calling and the condition teams, and the next instance each condition team's
// run visits, and the team of each script that runs after a script, of the frame's run `this`, once
// an instance is put at `at`, `by` 1, or taken from it, `by` -1: a place of the instance taken is
// none, its scripts end, and a next one past it its place.
fn map_shift_held(at, by) {
    this.calling = map_shifted(this.calling, at, by);
    for level in 0..this.conds.len() {
        this.conds[level] = map_shifted(this.conds[level], at, by);
        let next = this.nexts[level];
        if next != () && (next > at || (by > 0 && next == at)) {
            this.nexts[level] = next + by;
        }
    }
    if this.queue != () {
        let kept = [];
        for record in this.queue {
            let place = map_shifted(record.instance, at, by);
            if place != () {
                record.instance = place;
                kept.push(record);
            }
        }
        this.queue = kept;
    }
    for run in 0..this.runs.len() {
        if this.runs[run].team >= 0 {
            let team = map_shifted(this.runs[run].team, at, by);
            if team == () {
                this.runs[run].script = -1;
            } else {
                this.runs[run].team = team;
            }
        }
    }
}

// The place `place` once an instance is put at `at`, `by` 1, or taken from it, `by` -1; `()`
// for none, or for the instance taken.
fn map_shifted(place, at, by) {
    if place == () || place < at {
        place
    } else if by < 0 && place == at {
        ()
    } else {
        place + by
    }
}

// Drops, of the frame's run `this`, each instance of the team `team` whose units are gone, out of
// the world and riding nothing, as a dead object leaves its team and `TeamPrototype::updateState`
// deletes an empty instance at the end of the frame they died before; one its units left this
// frame stays to the frame's end. It reads each instance's units up to its first there, dropping
// those gone before it, so a team whose instances last, as the civilians' of 768, reads none.
fn map_prune(ctx, team) {
    let entry = ctx.map.data.get("teams").at(team);
    if entry.get("singleton") == true || entry.get("kept") == true {
        return;
    }
    let instance = this.slots[team];
    while instance < this.slots[team + 1] {
        let at = this.starts[instance];
        while at < this.starts[instance + 1] && !this.map_present(ctx, this.ids[at]) {
            this.ids.remove(at);
            this.map_shift_starts(instance, -1);
            this.kept_changed = true;
        }
        let left = (this.states[instance] & 4) != 0;
        if left || !this.map_drop_empty(ctx, team, instance) {
            instance += 1;
        }
    }
}

// Whether the unit of the id `id` is still its team's, of the frame's run `this`: made this frame,
// in the world, dead or not, or riding a container.
fn map_present(ctx, id) {
    this.map_fresh(id) || ctx.unit(id) != () || ctx.container_of(id) != ()
}

// Drops the instance `instance` of the team `team` when it holds no unit, of the frame's run
// `this`, but an inactive one, being made, a singleton's, a player's own, and the calling and
// condition teams the frame runs for (`TeamPrototype::updateState`); whether it dropped it.
fn map_drop_empty(ctx, team, instance) {
    let entry = ctx.map.data.get("teams").at(team);
    let lasts = entry.get("singleton") == true || entry.get("kept") == true;
    let empty = this.starts[instance] == this.starts[instance + 1];
    let active = (this.states[instance] & 1) != 0;
    let held = instance == this.calling || this.conds.contains(instance);
    if !empty || lasts || !active || held {
        return false;
    }
    this.map_remove_instance(team, instance);
    true
}

// Takes the empty instance `instance` of the team `team` away, of the frame's run `this`.
fn map_remove_instance(team, instance) {
    this.starts.remove(instance);
    this.states.remove(instance);
    for later in (team + 1)..this.slots.len() {
        this.slots[later] -= 1;
    }
    this.map_shift_held(instance, -1);
    this.kept_changed = true;
}

// The living units of the instance `instance`, of the frame's run `this`, those made this frame
// among them when `made` says so, but those inside a container, out of the world, which stay its;
// none for `()`. Its units gone it drops, as they are no team's.
fn map_instance_units(ctx, instance, made) {
    if instance == () {
        return [];
    }
    let units = [];
    let at = this.starts[instance];
    while at < this.starts[instance + 1] {
        let id = this.ids[at];
        let fresh = this.fresh[`${id}`];
        if fresh != () {
            if made && !fresh.rides {
                units.push(fresh.unit);
            }
            at += 1;
            continue;
        }
        let unit = ctx.unit(id);
        if unit == () {
            if ctx.container_of(id) == () {
                this.ids.remove(at);
                this.map_shift_starts(instance, -1);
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

// Gives each unit of the instance of the team `named` names, of the frame's run `this`, the neutral
// side and the modifier of an unmanned vehicle, then takes them off it (campaign.md, An unmanned
// team is the neutral team's).
fn unman_map_team(ctx, named) {
    let instance = this.map_instance(ctx, named);
    if instance == () {
        return;
    }
    for at in this.starts[instance]..this.starts[instance + 1] {
        let id = this.ids[at];
        ctx.capture(id, "neutral");
        let unit = if this.map_fresh(id) { this.fresh[`${id}`].unit } else { ctx.unit(id) };
        if unit != () {
            this.map_hold(ctx, unit, "unmanned", true);
        }
    }
    this.map_leave_instance(instance, []);
}

// Gives the team of the instance `named` names, of the frame's run `this`, to the player `side`
// names, and each unit of its instances that player and the team's side, as the units it makes
// later; nothing for a name of no player (campaign.md, A transfer gives the team its player).
fn transfer_map_team(ctx, named, side) {
    let at = side.get("player");
    let instance = this.map_instance(ctx, named);
    if at == () || instance == () {
        return;
    }
    let team = this.map_team_of(instance);
    this.team_players[team] = at;
    this.kept_changed = true;
    this.map_overrides(ctx);
    let apart = this.apart.contains(team);
    let to = this.map_side(ctx, team);
    for each in this.starts[this.slots[team]]..this.starts[this.slots[team + 1]] {
        if apart {
            ctx.capture(this.ids[each], ctx.players[at], to);
        } else {
            ctx.capture(this.ids[each], ctx.players[at]);
        }
    }
    if apart {
        this.relate_map_parties(ctx, 16 + team, ());
        this.relate_map_parties(ctx, (), 16 + team);
    }
}

// Orders each unit of the team `params` names first, of the frame's run `this`, to walk to the
// unit of the types it names second nearest the team's first unit, center to center, among those
// within the area it names third; nothing for a team of no unit, or no such unit.
fn move_map_team_toward(ctx, map, params) {
    let units = this.map_team_takers(ctx, params.at(0));
    let from = this.map_team_point(ctx, params.at(0));
    let area = this.map_area(ctx, params.at(2));
    if units.is_empty() || from == () || area == () {
        return;
    }
    let types = this.map_types(ctx, map, params.at(1));
    let nearest = ();
    let least = ();
    let reach = ctx.map.min.distance_to(ctx.map.max);
    for unit in ctx.find(units[0], from, reach, "all") {
        if types.contains(unit.unit_type) && area.has_point(unit.position) {
            let far = unit.position.distance_to(from);
            if least == () || far < least {
                least = far;
                nearest = unit;
            }
        }
    }
    if nearest != () {
        for unit in units {
            this.map_move(ctx, [unit], nearest.position);
        }
    }
}

// Whether the instance `instance` holds a unit of none of the tags `skips`, of the frame's run
// `this`: a living one, one that rides a container, which is no building, or one made this frame,
// as `map_team_point` counts it (`Team::hasAnyObjects`, `Team::hasAnyUnits`).
fn map_instance_holds(ctx, instance, skips) {
    for at in this.starts[instance]..this.starts[instance + 1] {
        let id = this.ids[at];
        if this.map_fresh(id) {
            return true;
        }
        let unit = ctx.unit(id);
        if unit == () {
            if ctx.container_of(id) != () {
                return true;
            }
            continue;
        }
        if !unit.is_alive {
            continue;
        }
        let skipped = false;
        for tag in skips {
            if unit.has_tag(tag) {
                skipped = true;
                break;
            }
        }
        if !skipped {
            return true;
        }
    }
    false
}

// The living units of the team `named` names, of the frame's run `this`, but those made this frame,
// as `map_instance` finds its instance; none for a name of no team.
fn map_team_units(ctx, named) {
    this.map_instance_units(ctx, this.map_instance(ctx, named), false)
}

// The units of the team `named` names an action takes, of the frame's run `this`: its living ones
// and those made this frame (campaign.md, A made unit takes orders in its frame).
fn map_team_takers(ctx, named) {
    this.map_instance_units(ctx, this.map_instance(ctx, named), true)
}

// Where the first living unit of the team `named` names stands, one made this frame among them, of
// the frame's run `this`, as `Team::getEstimateTeamPosition` takes its first member's; `()` for a
// team of buildings alone, as `hasAnyUnits` counts it, or of none. A building made this frame
// counts as a unit, as no map makes one on a team it then asks of.
fn map_team_point(ctx, named) {
    let instance = this.map_instance(ctx, named);
    if instance == () {
        return ();
    }
    let point = ();
    for at in this.starts[instance]..this.starts[instance + 1] {
        let made = this.fresh[`${this.ids[at]}`];
        if made != () {
            return made.at;
        }
        let unit = ctx.unit(this.ids[at]) ?? ctx.container_of(this.ids[at]);
        if unit == () || !unit.is_alive {
            continue;
        }
        point = point ?? unit.position;
        if !unit.has_tag("structure") {
            return point;
        }
    }
    ()
}

// Each unit of the team `named` names that rides inside a container, of the frame's run `this`,
// with the container: `#{ id, container }`; none for a name of no team.
fn map_team_riders(ctx, named) {
    let instance = this.map_instance(ctx, named);
    if instance == () {
        return [];
    }
    let riders = [];
    for at in this.starts[instance]..this.starts[instance + 1] {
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

// Takes the units of the instance `instance` off it, of the frame's run `this`, but those `kept`,
// as they join their player's own; the instance stays to the frame's end.
fn map_leave_instance(instance, kept) {
    let start = this.starts[instance];
    let len = this.starts[instance + 1] - start;
    if len == 0 {
        return;
    }
    this.ids.splice(start, len, kept);
    this.map_shift_starts(instance, kept.len() - len);
    this.states[instance] = this.states[instance] | 4;
    this.kept_changed = true;
}

// Puts the unit `made` holds, made this frame as `map_spawn` gives it, on the instance `instance`,
// of the frame's run `this`, under the name `named` names unless `()`, with its team's set of target
// priorities and its team's mood.
fn map_join(ctx, instance, made, named) {
    let team = this.map_team_of(instance);
    this.map_prioritize(ctx, team, [made.unit.id]);
    this.map_moods(ctx, team, [made.unit.id]);
    this.ids.insert(this.starts[instance + 1], made.unit.id);
    this.map_shift_starts(instance, 1);
    if named != () {
        this.holders[named.get("name")] = made.unit.id;
    }
    this.fresh[`${made.unit.id}`] = made;
    this.kept_changed = true;
}

// Spawns a unit of the type `unit_type` for the team `team` of `map`, of the frame's run `this`,
// facing `angle` degrees, its team's player's, or of no player for a team of the neutral side: at
// `at`, where the original puts it, else, where a body stands over it, at the room nearest `at`
// within 8 cells of 10, as the original's push apart; `()` with no room (campaign.md, A made unit
// takes the room nearest its point). The unit as the frame's run keeps it until it is read from the
// match: the `unit`, its `unit_type`, the place of its `player`, where it spawns, `at`, and whether
// it `rides` inside a container.
fn map_spawn(ctx, map, team, unit_type, at, angle) {
    let entry = map.data.get("teams").at(team);
    let player = this.map_team_player(ctx, team);
    let room = ctx.room_near(unit_type, at, 1, 0, angle);
    if room == () {
        room = ctx.room_near(unit_type, at, 10, 8, angle);
    }
    if room == () {
        return ();
    }
    let side = this.map_side(ctx, team);
    let unit = if player == () {
        ctx.spawn_unit(unit_type, side, room, angle)
    } else {
        ctx.spawn_unit(unit_type, side, room, ctx.players[player], angle)
    };
    #{ unit: unit, unit_type: unit_type, player: player, at: room, rides: false }
}

// A unit of the type `unit_type` inside the first of `holders` that takes it, each as `map_spawn`
// gives one; `()` when none does.
fn map_spawn_rider(ctx, holders, unit_type) {
    for holder in holders {
        let unit = ctx.spawn_rider(holder.unit, unit_type);
        if unit != () {
            let player = holder.player;
            return #{ unit: unit, unit_type: unit_type, player: player, at: holder.at, rides: true };
        }
    }
    ()
}

// Makes a unit of the frame's run `this`, as `createUnitOnTeamAt` and `doCreateObject` make one:
// of the type `of_type` names on the team `team_named` names, of the name `named` names unless
// `()`, at the point `at`, facing `angle` degrees; none while a living unit holds the name, of a
// type or a team the map has none of, at `()`, or past the 16,384 units the run keeps.
fn make_map_unit(ctx, map, named, of_type, team_named, at, angle) {
    this.map_kept(ctx);
    let unit_type = of_type.get("unit_type");
    let team = team_named.get("team");
    if unit_type == () || team == () || at == () || this.ids.len() >= 16384 {
        return;
    }
    if named != () && this.map_holds(ctx, map, named) {
        return;
    }
    let unit = this.map_spawn(ctx, map, team, unit_type, at, angle);
    if unit != () {
        this.map_join(ctx, this.map_instance_made(ctx, team), unit, named);
    }
}

// A new instance of the team `named` names, of the frame's run `this`, as
// `doCreateReinforcements` makes one: the most of each unit type its reinforcement brings, at its
// starting waypoint, else at the waypoint `way` names; a singleton's one instance takes them. Of a
// team that starts full, each starts inside the first of its own transports that takes it, those
// made first (`PartitionSolver`); of a transport, each other the transport takes starts inside
// it, in another made as it fills, and the transports deliver them to the waypoint, which sets the
// instance active as they let them out (`AIMoveAndEvacuateState`), while the rest walk there;
// with none, the instance is set active and walks there as one group. None for a team of no
// reinforcement, a waypoint the map has none of, or past the 16,384 units the run keeps
// (campaign.md, A reinforcement's transport delivers it).
fn reinforce_map_team(ctx, map, named, way) {
    this.map_kept(ctx);
    let team = named.get("team");
    let to = this.map_waypoint(ctx, way);
    if team == () || to == () {
        return;
    }
    let entry = map.data.get("teams").at(team);
    let brings = entry.get("reinforcement");
    if brings == () {
        return;
    }
    let origin = brings.get("origin");
    let from = if origin == () { to } else { this.map_waypoint(ctx, #{ waypoint: origin }) };
    let first = this.slots[team];
    let instance = if entry.get("singleton") == true && first < this.slots[team + 1] {
        first
    } else {
        this.map_new_instance(team)
    };
    let carrier = brings.get("transport");
    let transports = [];
    if carrier != () {
        let transport = this.map_spawn(ctx, map, team, carrier, from, 0);
        if transport != () {
            this.map_join(ctx, instance, transport, ());
            transports.push(transport);
        }
    }
    let members = entry.get("members");
    let full = brings.get("starts_full") == true;
    // Of a team that starts full, a member type that carries another comes first, its transports
    // made before the units they hold.
    let order = [];
    for each in 0..members.len() {
        let carries = false;
        let holder = members.at(each).get("unit_type");
        for other in 0..members.len() {
            if full && ctx.can_ride(members.at(other).get("unit_type"), holder) {
                carries = true;
                break;
            }
        }
        if carries {
            order.insert(0, each);
        } else {
            order.push(each);
        }
    }
    let holders = [];
    let walkers = [];
    for each in order {
        let member = members.at(each);
        let unit_type = member.get("unit_type");
        let carried = carrier != () && unit_type != carrier && ctx.can_ride(unit_type, carrier);
        for count in 0..member.get("most") {
            if this.ids.len() >= 16384 {
                break;
            }
            let unit = ();
            if full {
                unit = map_spawn_rider(ctx, holders, unit_type);
            }
            if unit == () && carried && transports.len() > 0 {
                unit = map_spawn_rider(ctx, [transports[-1]], unit_type);
                if unit == () && this.ids.len() < 16383 {
                    let transport = this.map_spawn(ctx, map, team, carrier, from, 0);
                    if transport != () {
                        this.map_join(ctx, instance, transport, ());
                        transports.push(transport);
                        unit = map_spawn_rider(ctx, [transport], unit_type);
                    }
                }
            }
            if unit == () {
                unit = this.map_spawn(ctx, map, team, unit_type, from, 0);
                if unit != () {
                    walkers.push(unit.unit);
                }
            }
            if unit != () {
                this.map_join(ctx, instance, unit, ());
                if full {
                    holders.push(unit);
                }
            }
        }
    }
    if transports.is_empty() {
        this.map_activate(instance);
        if from != to {
            this.map_move(ctx, walkers, to);
        }
        return;
    }
    this.map_move(ctx, walkers, to);
    this.map_move(ctx, transports.map(|transport| transport.unit), to);
    let back = if brings.get("transports_exit") != true {
        -1
    } else if origin == () {
        way.get("waypoint")
    } else {
        origin
    };
    // A transport past the 16,384 values the mode's state holds stays where it was made.
    let deliveries = ctx.state.map_deliveries;
    for transport in transports {
        if deliveries.len() + 3 > 16384 {
            break;
        }
        deliveries += [transport.unit.id, back, 0];
    }
    ctx.state.map_deliveries = deliveries;
}

// The transports a reinforcement made, of the frame's run `this`, each as `AIMoveAndEvacuateState`
// takes it on: once at its destination, or as far as it got, it lets its riders out, and once
// empty sets its instance active, then, of a team whose transports leave, flies back to its
// starting waypoint and is gone there (`AIMoveAndDeleteState`). A delivery is its transport's id,
// the waypoint it leaves for, -1 for none, and its stage: 0 on its way, 1 letting out, 2 leaving.
// The way out, as its way in, shows from the frame after its order (campaign.md, A
// reinforcement's transport delivers it).
fn deliver_map_teams(ctx) {
    let deliveries = ctx.state.map_deliveries;
    let kept = [];
    let at = 0;
    while at < deliveries.len() {
        let id = deliveries[at];
        let back = deliveries[at + 1];
        let stage = deliveries[at + 2];
        at += 3;
        let transport = ctx.unit(id);
        if transport == () {
            continue;
        }
        if stage == 0 {
            if !transport.has_destination {
                map_send(ctx, [transport], "evacuate");
                stage = 1;
            }
        } else if stage == 1 {
            if transport.passengers.len() == 0 {
                this.map_kept(ctx);
                let instance = this.map_instance_of(id);
                if instance != () {
                    this.map_activate(instance);
                }
                if back < 0 {
                    continue;
                }
                this.map_move(ctx, [transport], this.map_waypoint(ctx, #{ waypoint: back }));
                stage = 2;
            }
        } else if !transport.has_destination {
            ctx.remove_unit(transport);
            continue;
        }
        kept += [id, back, stage];
    }
    if kept != deliveries {
        ctx.state.map_deliveries = kept;
    }
}

// The instance whose units hold the id `id`, of the frame's run `this`; `()` for an id of none.
fn map_instance_of(id) {
    let at = this.ids.index_of(id);
    if at < 0 {
        return ();
    }
    let instance = 0;
    while this.starts[instance + 1] <= at {
        instance += 1;
    }
    instance
}

// Its living units gone, with no death, of the team `named` names, of the frame's run `this`, and
// off the team at once, so no later action of the frame takes them again (`Team::deleteTeam`); one
// made this frame, which has not spawned, stays.
fn delete_map_team(ctx, named) {
    let instance = this.map_instance(ctx, named);
    if instance == () {
        return;
    }
    for unit in this.map_instance_units(ctx, instance, false) {
        ctx.remove_unit(unit);
    }
    let made = [];
    for at in this.starts[instance]..this.starts[instance + 1] {
        if this.map_fresh(this.ids[at]) {
            made.push(this.ids[at]);
        }
    }
    this.map_leave_instance(instance, made);
}

// Marks the set of target priorities `set` named, as a script that sets one of its priorities
// creates it (`ScriptEngine::findAttackInfo`), so a team keeps it.
fn name_map_priority_set(ctx, set) {
    let names = ctx.state.map_priority_named;
    if set < names.len() && names[set] {
        return;
    }
    while names.len() <= set {
        names.push(false);
    }
    names[set] = true;
    ctx.state.map_priority_named = names;
}

// The set of target priorities a unit given the set `set` ranks by: the set, once a script named
// it, else the mode's default, 255, past the 255 sets the import gives the map's names, which no
// script names, as `ScriptEngine::getAttackInfo` gives the default info for a name of no set made
// so far, -1 among them.
fn map_given_set(ctx, set) {
    let names = ctx.state.map_priority_named;
    if set >= 0 && set < names.len() && names[set] { set } else { 255 }
}

// Gives each unit of the instance the param `named` names the set of target priorities `set`, of
// the frame's run `this`, as `map_given_set` gives it, and, once a script named the set, each unit
// that joins its team later, as `ScriptActions::updateTeamAttackPrioritySet` sets the team
// prototype's (campaign.md, A team's set of attack priorities is its units'); nothing for a team of
// none.
fn prioritize_map_team(ctx, named, set) {
    let instance = this.map_instance(ctx, named);
    if instance == () {
        return;
    }
    let given = map_given_set(ctx, set);
    for at in this.starts[instance]..this.starts[instance + 1] {
        ctx.give_target_priorities(this.ids[at], given);
    }
    if given == set {
        let team = this.map_team_of(instance);
        let sets = ctx.state.map_priority_sets;
        while sets.len() <= team {
            sets.push(0);
        }
        sets[team] = set + 1;
        ctx.state.map_priority_sets = sets;
    }
}

// Gives each unit of the ids `ids`, which join the map's team `team`, the set of target priorities
// a script gave the team, as `Object::setTeam` takes its prototype's; nothing for a team of none.
fn map_prioritize(ctx, team, ids) {
    let sets = ctx.state.map_priority_sets;
    if team < sets.len() && sets[team] > 0 {
        for id in ids {
            ctx.give_target_priorities(id, sets[team] - 1);
        }
    }
}

// Gives each unit of the ids `ids`, which join the map's team `team`, the stance of the team's mood,
// of the frame's run `this`, as `Object::setTeam` sets its attitude to its prototype's: none for a
// team of a person's, whose units hold no mood (campaign.md, A unit's mood is a stance).
fn map_moods(ctx, team, ids) {
    let player = this.map_team_player(ctx, team);
    if ids.is_empty() || player != () && !takes_mood(ctx.players[player]) {
        return;
    }
    let stance = (ctx.map.data.get("teams") ?? []).at(team).get("stance") ?? "normal";
    for id in ids {
        ctx.set_stance(id, stance);
    }
}

// The units of the team `from` names join the team `into` names, of the frame's run `this`, and
// its player, a unit of another player stopped, as `Object::onCapture` idles it, and the team
// `into` names is set active: its first instance when `getTeamNamed` finds none, as `findTeam`
// finds one, of a new one when it has none (`doMergeTeamIntoTeam`) (campaign.md, A merge gives its
// units the other team's player).
fn merge_map_teams(ctx, from, into) {
    let source = this.map_instance(ctx, from);
    let team = into.get("team");
    if source == () || team == () {
        return;
    }
    let target = this.map_instance(ctx, into);
    if target == () {
        let first = this.slots[team];
        target = if first < this.slots[team + 1] {
            first
        } else {
            this.map_new_instance(team)
        };
        source = this.map_instance(ctx, from);
    }
    if target == source {
        return;
    }
    let start = this.starts[source];
    let len = this.starts[source + 1] - start;
    if len > 0 {
        let moved = this.ids.extract(start, len);
        this.map_give(ctx, moved, team);
        this.map_leave_instance(source, []);
        this.ids.splice(this.starts[target + 1], 0, moved);
        this.map_shift_starts(target, len);
        this.map_prioritize(ctx, team, moved);
        this.map_moods(ctx, team, moved);
    }
    this.map_activate(target);
}

// Gives the units of the ids `ids`, of the frame's run `this`, those inside a container among them,
// the side of the team `team`, its player's, each of another player stopped; nothing for a team of
// the neutral side, as no map of the game merges a team into one of its.
fn map_give(ctx, ids, team) {
    let at = this.map_team_player(ctx, team);
    if at == () {
        return;
    }
    let player = ctx.players[at];
    let side = this.map_side(ctx, team);
    let stopped = [];
    for id in ids {
        let unit = if this.map_fresh(id) { () } else { ctx.unit(id) };
        if unit != () && unit.is_alive && unit.owner != player {
            stopped.push(unit);
        }
        ctx.capture(id, player, side);
    }
    this.map_order(ctx, stopped, "stop");
}

// Takes the units of the team `named` names off it, of the frame's run `this`, as they join their
// player's own (`doTeamStop`).
fn disband_map_team(ctx, named) {
    let instance = this.map_instance(ctx, named);
    if instance != () {
        this.map_disband(ctx, instance);
    }
}

// Takes the units of the instance `instance` off it, of the frame's run `this`, as they join their
// player's own team.
fn map_disband(ctx, instance) {
    let team = this.map_team_of(instance);
    let at = this.map_team_player(ctx, team);
    this.map_overrides(ctx);
    if at != () && this.apart.contains(team) {
        for each in this.starts[instance]..this.starts[instance + 1] {
            ctx.capture(this.ids[each], ctx.players[at]);
        }
    }
    this.map_leave_instance(instance, []);
}

// Orders the units of the team `params` names, of the frame's run `this`, along the path it names
// from its waypoint nearest their middle, as one group when it says so, else each on its own
// draws.
fn follow_map_team(ctx, params) {
    let units = this.map_team_takers(ctx, params.at(0));
    if units.is_empty() {
        return;
    }
    let way = this.map_path_start(ctx, params.at(1).get("path"), this.map_middle(units));
    if params.at(2) {
        this.follow_map_path(ctx, units, way);
    } else {
        for unit in units {
            this.follow_map_path(ctx, [unit], way);
        }
    }
}

// The units the param `named` names that an action takes, of the frame's run `this`: a team's, or a
// named unit alone, the living ones and those made this frame; none for a name of no unit or no
// team.
fn map_takers(ctx, map, named) {
    if map_is_team(named) {
        return this.map_team_takers(ctx, named);
    }
    let unit = this.map_aim(ctx, map, named);
    if unit == () { [] } else { [unit] }
}

// Whether the param `named` names a team, or the team the script runs for.
fn map_is_team(named) {
    named.get("team") != () || named.get("this") == "team"
}

// The unit that holds the name `named` gives, living or made this frame, of the frame's run `this`,
// as an action takes it or aims at it; `()` for one dead or gone, or a name of no unit.
fn map_aim(ctx, map, named) {
    let unit = this.map_holder(ctx, map, named);
    if unit != () && (this.map_fresh(unit.id) || unit.is_alive) { unit } else { () }
}

// Where `unit` stands, of the frame's run `this`: one made this frame where it spawns.
fn map_at(unit) {
    let made = this.fresh[`${unit.id}`];
    if made != () { made.at } else { unit.position }
}

// Gives `unit` the modifier `modifier`, or takes it, as `held` says, of the frame's run `this`: one
// made this frame holds none to take.
fn map_hold(ctx, unit, modifier, held) {
    if !this.map_fresh(unit.id) {
        hold_modifier(ctx, unit, modifier, held);
    } else if held {
        ctx.add_modifier(unit, modifier);
    }
}

// Has each of `units` press the button or fire the special power the param `press` names, of the
// frame's run `this`: at none for an `aim` of `()`, at the unit or at the point it holds, `unit` or
// `at`. A unit of no such button or power, or of one that takes another kind of target, does
// nothing, as `Object::doCommandButton` and its fellows skip it, but a power of a point fires at
// where its target stands. A power fires whether it is ready and its science held or not: one that
// goes off at once by a cast of the mode's own, so each of a frame's fires lands, and a unit's
// ability by an order (campaign.md, A script's power fires at once).
fn map_press(ctx, map, units, press, aim) {
    for unit in units {
        let order = this.map_press_of(map, unit, press);
        if order == () {
            continue;
        }
        let takes = order.get("takes");
        let target = if aim == () {
            if takes != "none" {
                continue;
            }
        } else if takes == "unit" && "unit" in aim {
            aim.unit
        } else if takes == "point" {
            if "unit" in aim { this.map_at(aim.unit) } else { aim.at }
        } else {
            continue;
        };
        let action = order.get("action");
        if action == () {
            this.map_order(ctx, [unit], #{ attack_move: #{ to: [target.x, target.z] } });
            continue;
        }
        let power = order.get("power");
        if power != () {
            if power.get("at_once") {
                if target == () {
                    ctx.cast(unit, action);
                } else {
                    ctx.cast(unit, action, target);
                }
                continue;
            }
            ctx.set_cooldown(unit, action, 0);
        }
        let at = switch takes {
            "none" => "none",
            "unit" => #{ unit: #{ id: target.id } },
            "point" => #{ point: [target.x, target.z] },
        };
        this.map_order(ctx, [unit], #{ slot: #{ slot: action, target: at } });
    }
}

// What the press the param `press` names orders `unit`, by its type, of the frame's run `this`;
// `()` for a unit of a type it orders nothing.
fn map_press_of(map, unit, press) {
    let orders = map.data.get("presses").at(press.get("press")).get("orders");
    let made = this.fresh[`${unit.id}`];
    let unit_type = if made != () { made.unit_type } else { unit.unit_type };
    for at in 0..orders.len() {
        let order = orders.at(at);
        if order.get("unit_type") == unit_type {
            return order;
        }
    }
    ()
}

// The living units the param `named` names, of the frame's run `this`, but those made this frame,
// as a condition reads them: a team's, or a named unit alone; none for a name of no unit or no
// team.
fn map_units_of(ctx, map, named) {
    if map_is_team(named) {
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
                this.map_order(ctx, [unit], #{ enter: #{ target: #{ id: building.unit.id } } });
                left -= takes;
            }
        }
    }
}

// Orders `units` the orders `orders`; nothing for no unit.
fn map_send(ctx, units, orders) {
    if !units.is_empty() {
        ctx.order(units, #{ orders: orders });
    }
}

// Orders `units` the orders `orders`, of the frame's run `this`, which ends their guard of their
// tunnels, and keeps whether each idles until the next frame reads its order, as the original's
// takes it at once. A container's order to let riders out goes by `map_send`: it goes on as it did.
fn map_order(ctx, units, orders) {
    map_send(ctx, units, orders);
    for unit in units {
        let key = `${unit.id}`;
        this.busy[key] = orders != "stop";
        this.tunnelers.remove(key);
    }
}

// Orders `units` to guard `point`, as one group, taking every target.
fn map_guard(ctx, units, point) {
    this.map_order(ctx, units, #{ guard: #{ at: [point.x, point.z], targets: "all" } });
}

// Orders `units` to attack `target`; nothing for no target.
fn map_attack(ctx, units, target) {
    if target != () {
        this.map_order(ctx, units, #{ attack: #{ target: #{ id: target.id } } });
    }
}

// The unit of `units` nearest `point` on the ground plane, of the frame's run `this`, the first of a
// tie; `()` of none.
fn map_nearest(units, point) {
    let best = ();
    let least = 0;
    for unit in units {
        let at = this.map_at(unit);
        let x = at.x - point.x;
        let z = at.z - point.z;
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
        this.map_order(ctx, units, #{ move: #{ to: [point.x, point.z] } });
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
    this.map_order(ctx, units, #{ move: #{ to: [way.position.x, way.position.z] } });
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
        this.map_order(ctx, units, #{ waypoint: #{ to: [at.position.x, at.position.z] } });
    }
}

// The middle of `units`' positions on the ground plane, of the frame's run `this`, as the follow's
// center takes it.
fn map_middle(units) {
    let x = num(0);
    let z = num(0);
    for unit in units {
        let at = this.map_at(unit);
        x += at.x;
        z += at.z;
    }
    vector(x / units.len(), 0, z / units.len())
}

// The scripts that run after a script, as the frame's run keeps them, from the mode's state, in the
// order they were started, as `m_sequentialScripts` and its chains hold them: each the instance or
// the unit it runs for, the other -1, its script's place, how many times it runs again, -1 for ever,
// the place of its next action, and the frame it waits for, -1 for none; of the frame alone, whether
// its pass came to it. The script of one that ended is -1 until the frame ends (campaign.md, A
// script runs after a script).
fn map_sequences(ctx) {
    let held = ctx.state.map_runs;
    let runs = [];
    let at = 0;
    while at < held.len() {
        runs.push(#{
            team: held[at], unit: held[at + 1], script: held[at + 2], loops: held[at + 3],
            step: held[at + 4], wakes: held[at + 5], passed: false,
        });
        at += 6;
    }
    runs
}

// Writes the scripts that run after a script and the units that guard their player's tunnels, of
// the frame's run `this`, back to the mode's state, where either frame, the last or this, holds any.
fn keep_map_runs(ctx) {
    if this.runs_held || !this.runs.is_empty() {
        let runs = [];
        for run in this.runs {
            if run.script >= 0 {
                runs += [run.team, run.unit, run.script, run.loops, run.step, run.wakes];
            }
        }
        if runs != ctx.state.map_runs {
            ctx.state.map_runs = runs;
        }
    }
    if this.tunnelers_held || !this.tunnelers.is_empty() {
        let guards = [];
        for guard in this.tunnelers.values() {
            guards += [guard.id, guard.foe, guard.gives_up, guard.chase];
        }
        if guards != ctx.state.map_tunnel_guards {
            ctx.state.map_tunnel_guards = guards;
        }
    }
}

// Has the script of place `script` run for the instance `team` or the unit `unit`, the other -1,
// `loops` times again, of the frame's run `this`, after those that run for it
// (`appendSequentialScript`); none past 2,048 at once, the state's bound of integers.
fn add_map_run(team, unit, script, loops) {
    if this.runs.len() < 2048 {
        this.runs.push(#{
            team: team, unit: unit, script: script, loops: loops, step: 0, wakes: -1, passed: false,
        });
    }
}

// Ends every script that runs for the instance `team` or the unit `unit`, of the frame's run `this`.
fn stop_map_runs(team, unit) {
    for at in 0..this.runs.len() {
        if this.runs[at].team == team && this.runs[at].unit == unit {
            this.runs[at].script = -1;
        }
    }
}

// The place of the script that runs now for the instance `team` or the unit `unit`, of the frame's
// run `this`, the first of those started that has not ended; `()` for none.
fn map_run_of(team, unit) {
    for at in 0..this.runs.len() {
        let run = this.runs[at];
        if run.script >= 0 && run.team == team && run.unit == unit {
            return at;
        }
    }
    ()
}

// The pass of the scripts that run after a script, which ends a frame of the map's scripts, of its
// run `this`: each team's and each unit's first goes on, those started in the pass among them
// (`evaluateAndProgressAllSequentialScripts`).
fn run_map_sequences(ctx, map, scripts) {
    this.map_kept(ctx);
    let at = 0;
    while at < this.runs.len() {
        let run = this.runs[at];
        if run.script >= 0 && !run.passed && this.map_run_of(run.team, run.unit) == at {
            this.run_map_sequence(ctx, map, scripts, at);
        }
        at += 1;
    }
}

// Runs the script of place `at` of those that run after a script on, of the frame's run `this`: once
// its team or its unit idles, or the frame it waits for comes, its next action, again while its team
// still idles, and past its last the next script of its team, itself again when it loops; at most 21
// times a frame, as `MAX_SPIN_COUNT` of 20 goes on past one that spins. One whose team or unit is
// gone or dead ends with those after it.
fn run_map_sequence(ctx, map, scripts, at) {
    for spin in 0..21 {
        this.runs[at].passed = true;
        let run = this.runs[at];
        let holder = this.map_run_holder(ctx, run);
        if holder == "gone" {
            this.stop_map_runs(run.team, run.unit);
            return;
        }
        let waits = if run.wakes >= 0 { this.frame < run.wakes } else { holder == "busy" };
        if waits {
            return;
        }
        let actions = scripts.at(run.script).get("actions");
        if run.step >= actions.len() {
            this.runs[at].script = -1;
            if run.loops != 0 {
                let loops = if run.loops < 0 { -1 } else { run.loops - 1 };
                this.add_map_run(run.team, run.unit, run.script, loops);
            }
            at = this.map_run_of(run.team, run.unit);
            if at == () {
                return;
            }
            continue;
        }
        let action = actions.at(run.step);
        this.conds.push(if run.team < 0 { () } else { run.team });
        this.nexts.push(());
        this.unit = if run.unit < 0 { () } else { run.unit };
        waits = action.get("kind") == "team_wait_for_not_contained_all"
            && this.map_all_contained(ctx, action.get("params").at(0));
        if !waits {
            this.runs[at].step += 1;
            this.runs[at].wakes = -1;
            this.run_map_script(ctx, map, scripts, run.script, 0, run.step);
        }
        this.conds.pop();
        this.nexts.pop();
        this.unit = ();
        let run = this.runs[at];
        if waits || run.script < 0 {
            return;
        }
        let holder = this.map_run_holder(ctx, run);
        if holder == "busy" {
            return;
        }
        if holder != "idle" {
            this.stop_map_runs(run.team, run.unit);
            return;
        }
    }
}

// What the team or the unit the script `run` runs for does, of the frame's run `this`: "idle" when
// every one of its units idles, one inside a container or dead among them, "busy" when one does
// not, "dead" for a team of no living unit, or "gone" for a team whose last unit left the world, of
// those `map_prune` drops, or a unit dead or gone (`AIGroup::isIdle`, `isGroupAiDead`).
fn map_run_holder(ctx, run) {
    if run.unit >= 0 {
        let unit = this.map_unit(ctx, run.unit);
        let present = unit != () || ctx.container_of(run.unit) != ();
        let living = unit == () || this.map_fresh(run.unit) || unit.is_alive;
        if !present || !living {
            return "gone";
        }
        return if this.map_idles(ctx, run.unit, unit) { "idle" } else { "busy" };
    }
    let present = false;
    let living = false;
    for at in this.starts[run.team]..this.starts[run.team + 1] {
        let id = this.ids[at];
        let unit = this.map_unit(ctx, id);
        if unit == () && ctx.container_of(id) == () {
            continue;
        }
        present = true;
        if unit == () || this.map_fresh(id) || unit.is_alive {
            living = true;
            if !this.map_idles(ctx, id, unit) {
                return "busy";
            }
        }
    }
    if living {
        return "idle";
    }
    if present || this.map_lasts(ctx, run.team) { "dead" } else { "gone" }
}

// Whether the instance `instance` lasts with no unit, of the frame's run `this`, as a singleton's
// and a player's own do.
fn map_lasts(ctx, instance) {
    let team = 0;
    while this.slots[team + 1] <= instance {
        team += 1;
    }
    let entry = ctx.map.data.get("teams").at(team);
    entry.get("singleton") == true || entry.get("kept") == true
}

// Whether the unit of the id `id`, `unit` or `()` inside a container, idles, of the frame's run
// `this`: not while it guards its tunnels, else by the order a script gave it this frame, else as
// the match holds it, one made this frame or inside a container so.
fn map_idles(ctx, id, unit) {
    let key = `${id}`;
    if key in this.tunnelers {
        return false;
    }
    let busy = this.busy[key];
    if busy != () {
        return !busy;
    }
    unit == () || this.map_fresh(id) || ctx.is_idle(unit)
}

// Whether the team `named` names holds a unit and each is inside a container, of the frame's run
// `this` (`evaluateTeamIsContained`).
fn map_all_contained(ctx, named) {
    let instance = this.map_instance(ctx, named);
    if instance == () {
        return false;
    }
    let contained = false;
    for at in this.starts[instance]..this.starts[instance + 1] {
        let id = this.ids[at];
        let made = this.fresh[`${id}`];
        let outside = if made == () { ctx.unit(id) != () } else { !made.rides };
        if outside {
            return false;
        }
        contained = contained || made != () || ctx.container_of(id) != ();
    }
    contained
}

// Orders the units of `units` that are no transports into those that are, of the frame's run `this`,
// as `doLoadAllTransports` with the partition solver's fast solution: each of the room it takes of
// the first transport, the largest first, into the first transport of room for it, the most room
// first; a tie keeps the units' order, and a unit of no room stays.
fn load_map_transports(ctx, units) {
    let spaces = [];
    let riders = [];
    for unit in units {
        if !unit.has_tag("transport") {
            riders.push(unit);
        } else if unit.room != () {
            spaces.push(#{ unit: unit, room: unit.room });
        }
    }
    if spaces.is_empty() {
        return;
    }
    spaces.sort(|a, b| b.room - a.room);
    let sized = [];
    for rider in riders {
        let size = spaces[0].unit.room_of(rider);
        if size != () {
            sized.push(#{ unit: rider, size: size });
        }
    }
    sized.sort(|a, b| b.size - a.size);
    for rider in sized {
        for at in 0..spaces.len() {
            if rider.size <= spaces[at].room {
                spaces[at].room -= rider.size;
                let into = spaces[at].unit.id;
                this.map_order(ctx, [rider.unit], #{ enter: #{ target: #{ id: into } } });
                break;
            }
        }
    }
}

// The units that guard their player's tunnels, as the frame's run keeps them, from the mode's
// state, by their ids: each its id, the foe it chases, -1 for none, the frame it gives the foe up
// at, and how many frames it chases one.
fn map_tunnelers(ctx) {
    let held = ctx.state.map_tunnel_guards;
    let guards = #{};
    let at = 0;
    while at < held.len() {
        guards[`${held[at]}`] = #{
            id: held[at], foe: held[at + 1], gives_up: held[at + 2], chase: held[at + 3],
        };
        at += 4;
    }
    guards
}

// Has each unit of the instance `instance`, those inside a container among them, guard its player's
// tunnels, of the frame's run `this`, chasing a foe for `chase` frames; none past 4,096 at once, the
// state's bound of integers.
fn guard_by_tunnels(instance, chase) {
    for at in this.starts[instance]..this.starts[instance + 1] {
        if this.tunnelers.len() < 4096 {
            let id = this.ids[at];
            this.tunnelers[`${id}`] = #{ id: id, foe: -1, gives_up: 0, chase: chase };
        }
    }
}

// Each tunnel guard's turn, each half second, its `GuardEnemyScanRate`, of the frame's run `this`,
// as `AITNGuardMachine` runs it: while it chases a foe, or its player's tunnels have one, it
// leaves its tunnel by the one nearest the foe and attacks it; else, once it idles, it enters its
// nearest tunnel. One dead or gone guards no more (campaign.md, A tunnel guard is the mode's
// standing order).
fn guard_map_tunnels(ctx) {
    let nets = #{};
    for key in this.tunnelers.keys() {
        let guard = this.tunnelers[key];
        let unit = ctx.unit(guard.id);
        let host = if unit == () { ctx.container_of(guard.id) } else { () };
        if (unit == () && host == ()) || (unit != () && !unit.is_alive) {
            this.tunnelers.remove(key);
            continue;
        }
        let owner = (unit ?? host).owner;
        if owner == () {
            continue;
        }
        let of = `${owner.player_slot}`;
        if !(of in nets) {
            nets[of] = map_tunnel_net(ctx, owner);
        }
        let net = nets[of];
        let foe = if guard.foe >= 0 && this.frame < guard.gives_up { ctx.unit(guard.foe) } else { () };
        if foe == () || !foe.is_alive {
            foe = net.foe;
            guard.foe = if foe == () { -1 } else { foe.id };
            guard.gives_up = if foe == () { 0 } else { this.frame + guard.chase };
            this.tunnelers[key] = guard;
        }
        if foe == () {
            if unit != () && (ctx.is_idle(unit) || unit.attack_target != ()) {
                let into = this.map_nearest(net.tunnels, unit.position);
                if into != () {
                    ctx.order([unit], #{ orders: #{ enter: #{ target: #{ id: into.id } } } });
                }
            }
        } else if host != () {
            if host.has_tag("tunnel") {
                let way_out = this.map_nearest(net.tunnels, foe.position) ?? host;
                ctx.order([way_out], #{ orders: #{ exit: #{ rider: #{ id: guard.id } } } });
            }
        } else if unit.attack_target != foe {
            ctx.order([unit], #{ orders: #{ attack: #{ target: #{ id: foe.id } } } });
        }
    }
}

// The finished tunnels of `player`, and the foe they share, `()` for none: the first that one of
// them attacks, else the first that struck one of them within 4 s, as `lookForInnerTarget` finds
// one and `getCurNemesis` keeps it.
fn map_tunnel_net(ctx, player) {
    let tunnels = [];
    let foe = ();
    for unit in player.units {
        if unit.has_tag("tunnel") && unit.site_progress == () {
            tunnels.push(unit);
        }
    }
    for tunnel in tunnels {
        for other in [tunnel.attack_target] + tunnel.recent_attackers(4000) {
            let regard = if other == () { () } else { ctx.relation(player.team, other.team) };
            if foe == () && regard == Relation::Hostile {
                foe = other;
            }
        }
    }
    #{ tunnels: tunnels, foe: foe }
}
