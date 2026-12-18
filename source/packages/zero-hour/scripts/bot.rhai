// Zero Hour's bots, which the imported mode names five times: `easy`, `medium` and `hard`, the
// skirmish AI of the level `level`, which runs the original's scripts of its faction from the bot's
// data file, and nothing for a faction the file lacks, and
// `builder`, of `army` 0, and `attacker`, which the Zero Hour check plays. Each think, a bot learns
// the perks of its skill set it can. The builder and the attacker, with no site under
// way, order one of its faction's builders to build, while its player is short of power, the first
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
    let data = ctx.data;
    if data != () {
        let ai = data.get("factions").get(faction);
        if ai != () {
            this.skirmish(ctx, me, faction, home, ai);
        }
        return;
    }
    build(ctx, me, faction, home);
    gather(ctx, faction, ctx.params.gatherers);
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
fn gather(ctx, faction, gatherers) {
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
    if held >= drop_offs * gatherers {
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
// `AISkirmishPlayer::processBaseBuilding` builds one first while short, else the first base
// building the bot lacks, each one it may start, unless a site of its base is under way, which its
// builder builds on.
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

// The place of `player`'s start, from 0, the start place it picked or was given; `()` of a player
// with none.
fn start_place(ctx, player) {
    let chosen = ctx.chosen(player, "start_place");
    if chosen.is_empty() {
        return ();
    }
    ctx.offers("start_place").index_of(chosen[0])
}

// The point of `player`'s start, the marker of `start` of its start place; `()` of a player with
// none.
fn start_point(ctx, player) {
    let place = start_place(ctx, player);
    if place == () {
        return ();
    }
    for marker in ctx.map.markers("start") {
        if marker.params.place == place {
            return marker.position;
        }
    }
    ()
}

// One think of the skirmish AI `ai`, whose state its memory keeps (03-game-scripting.md, A bot
// keeps a memory between thinks): what it holds as the think began, its enemy, its teams' members,
// its scripts as `ScriptEngine::update` runs a player's each frame, its teams' lives, sequential
// scripts and hooks, its ready, queued and new teams as `AIPlayer::update` takes them, its
// gatherers, and then its build list as `AISkirmishPlayer::processBaseBuilding` builds it, whose
// order of a gatherer comes last and so holds. Times count the original's logic frames, 30 a
// second, so its frames and seconds read as its own.
fn skirmish(ctx, me, faction, home, ai) {
    if !("level" in this) {
        this.begin(ctx, ai);
    }
    this.frame = ctx.time_ms * 3 / 100;
    this.seen = #{
        ai: ai, me: me, home: home, foe: (), own: #{}, own_n: #{}, foe_n: (), base: [],
        units: #{}, fresh: [], team_of: #{}, money: me.resource("money"), busy: [], areas: #{},
        ways: (), data: ctx.data, eye: (), inside: #{}, foes: (),
    };
    let known = #{};
    for unit in me.units {
        let kind = unit.unit_type;
        if kind in this.seen.own {
            this.seen.own[kind].push(unit);
            this.seen.own_n[kind] += 1;
        } else {
            this.seen.own[kind] = [unit];
            this.seen.own_n[kind] = 1;
        }
        let key = `${unit.id}`;
        this.seen.units[key] = unit;
        known[key] = true;
        if !(key in this.known) {
            this.seen.fresh.push(unit);
        }
        for rider in unit.passengers {
            this.seen.inside[`${rider}`] = unit;
        }
    }
    this.known = known;
    let held = me.units;
    if !held.is_empty() {
        this.seen.eye = held[0];
    }
    this.acquire_enemy(ctx, me, home);
    this.match_base(ctx, home);
    this.refresh_teams(ctx);
    this.note_triggers(ctx);
    this.run_scripts(ctx, ai.get("scripts"), 0);
    let groups = ai.get("groups");
    for g in 0..groups.len() {
        if this.groups[g] && !this.group_sub[g] {
            this.run_scripts(ctx, groups.at(g).get("scripts"), this.first[g]);
        }
    }
    this.team_lives(ctx);
    this.sequential(ctx);
    this.hooks(ctx);
    this.check_ready(ctx);
    this.check_queued(ctx);
    this.team_building(ctx);
    this.hunt(ctx);
    this.guard_tunnels(ctx);
    let kept = [];
    for at in 0..this.teams.len() {
        if !this.teams[at].dead {
            kept.push(this.teams[at]);
        }
    }
    this.teams = kept;
    gather(ctx, faction, ai.get("gatherers").at(this.level));
    this.build_base(ctx, me, faction, home);
    this.seen = ();
}

// The memory of the AI `ai` at the level `level`, from 0, easy, to 2, hard: each script's name,
// whether it is active, whether it runs, 1 in the loop, 2 as a subroutine, 0 not at the level, the
// frame it may run again, and its group, -1 for none; each group's name, whether it is active and
// a subroutine, and its first script; the flags, counters, timers and object lists the scripts
// set; its build list, each entry's unit type, offset from its start, angle, whether it is built
// automatically, and its state, an entry the scripts add first, as `addToPriorityBuildList` adds
// one; its enemy; its random draws' seed; its subroutines' depth;
// each team's name, its priority as the scripts change it and the frame its production condition
// may next run; the instances of its teams, the next one's id, and the calling and the condition
// team's, -1 for none; when it may next pick a team to build and check its teams; whether an
// action of a sequential script gave an order; the ids of the units it held; the supply sources
// the map places, each with its place in the map's list, the amount last seen of each, by it, and
// the one it last built by, as `m_curWarehouseID`; its defenses' counts and their six angles
// in degrees, the front's left and right, the flank's and the back door's; each garrison's room,
// by its unit type; the units the map places under a name, the first of each name, as `getUnitNamed`
// finds one; the length of the map's diagonal, a search of which reaches the whole map, as
// `REALLY_FAR` does; the unit types of the holes its structures leave; the tech buildings the map
// places, the unit types of a tunnel, each test of a tech building near by its script and params,
// as the condition keeps its first answer, the script that runs, the foe its tunnels share, as
// `TunnelTracker` keeps its nemesis, the power of each action whose trigger its scripts test, the
// powers its units triggered and the actions they began, and whether a wait holds. The scripts
// lie flat,
// the top ones first, as `findScript` and `findGroup` find the first of a name.
fn begin(ctx, ai) {
    let level = ctx.params.level;
    let names = [];
    let active = [];
    let runs = [];
    let next = [];
    let owner = [];
    let group_names = [];
    let groups = [];
    let group_sub = [];
    let first = [];
    let team_names = [];
    let priority = [];
    let pc_next = [];
    let teams = ai.get("teams");
    for t in 0..teams.len() {
        team_names.push(teams.at(t).get("name"));
        priority.push(teams.at(t).get("priority"));
        pc_next.push(0);
    }
    let triggers = [];
    let top = ai.get("scripts");
    for at in 0..top.len() {
        let script = top.at(at);
        triggers += triggered_powers(script);
        names.push(script.get("name"));
        active.push(script.get("active"));
        runs.push(script_runs(script, level));
        next.push(0);
        owner.push(-1);
    }
    let all = ai.get("groups");
    for g in 0..all.len() {
        let group = all.at(g);
        group_names.push(group.get("name"));
        groups.push(group.get("active"));
        group_sub.push(group.get("subroutine"));
        first.push(names.len());
        let scripts = group.get("scripts");
        for at in 0..scripts.len() {
            let script = scripts.at(at);
            triggers += triggered_powers(script);
            names.push(script.get("name"));
            active.push(script.get("active"));
            runs.push(script_runs(script, level));
            next.push(0);
            owner.push(g);
        }
    }
    let trigger_of = #{};
    for power in triggers {
        let held = ctx.data.get("powers").get(power);
        let actions = if held != () { held.get("actions") };
        if actions != () {
            for at in 0..actions.len() {
                trigger_of[actions.at(at)] = power;
            }
        }
    }
    let base = [];
    let list = ai.get("build_list");
    for at in 0..list.len() {
        let entry = list.at(at);
        let offset = entry.get("offset");
        base.push(#{
            kind: entry.get("kind"), offset: [offset.at(0), offset.at(1)],
            degrees: entry.get("degrees"), automatic: entry.get("automatic"), held: false,
            lost: -1, ordered: -1, priority: false, builds: entry.get("builds"), builder: -1,
        });
    }
    let angles = [];
    for side in 0..6 {
        angles.push(num(0));
    }
    let kinds = #{};
    let listed = ctx.data.get("supply_sources");
    for at in 0..listed.len() {
        kinds[listed.at(at)] = true;
    }
    let garrisons = #{};
    let listed = ctx.data.get("garrisons");
    for kind in listed.keys() {
        garrisons[kind] = listed.get(kind);
    }
    let techs = #{};
    let listed = ctx.data.get("tech_buildings");
    for at in 0..listed.len() {
        techs[listed.at(at)] = true;
    }
    let tunnels = #{};
    let listed = ctx.data.get("tunnels");
    for at in 0..listed.len() {
        tunnels[listed.at(at)] = true;
    }
    let holes = [];
    let structures = ctx.data.get("structures");
    for kind in structures.keys() {
        let hole = structures.get(kind).get("hole");
        if hole != () && !holes.contains(hole) {
            holes.push(hole);
        }
    }
    let sources = [];
    let tech_sites = [];
    let named = #{};
    let placed = ctx.map.units;
    for at in 0..placed.len() {
        let unit = placed[at];
        if unit.unit_type in kinds {
            sources.push(#{ at: at, unit: unit });
        }
        if unit.unit_type in techs {
            tech_sites.push(unit);
        }
        let name = unit.name;
        if name != () && !(name in named) {
            named[name] = unit;
        }
    }
    this += #{
        level: level, names: names, active: active, runs: runs, next: next, owner: owner,
        group_names: group_names, groups: groups, group_sub: group_sub, first: first,
        flags: #{}, counters: #{}, timers: #{}, lists: #{}, base: base,
        enemy: (), enemy_at: 0, seed: (ctx.player.player_slot + 1) * 2654435761 % 4294967296,
        depth: 0, frame: 0, build_at: 0, seen: (), team_names: team_names, priority: priority,
        pc_next: pc_next, teams: [], team_id: 0, calling: -1, cond: -1, team_ready: false,
        team_at: 90, team_check: 0, known: #{}, given: false, sources: sources, supplies: #{},
        warehouse: (), defense: #{ front: 0, flank: 0, angles: angles }, costs: #{},
        garrisons: garrisons, named: named, far: ctx.map.min.distance_to(ctx.map.max),
        hole_kinds: holes, tech_sites: tech_sites, tunnel_kinds: tunnels, cached: #{},
        script_i: -1, tunnel_foe: (), trigger_of: trigger_of, triggered: [], begun: #{},
        waits: false,
    };
}

// The powers whose trigger the conditions of `script` test, by name.
fn triggered_powers(script) {
    let powers = [];
    let lists = script.get("conditions");
    for at in 0..lists.len() {
        let list = lists.at(at);
        for c in 0..list.len() {
            let condition = list.at(c);
            let power = condition.get("params").text_at(1);
            if condition.get("kind") == "player_triggered_special_power" && power != () {
                powers.push(power);
            }
        }
    }
    powers
}


// How `script` runs at `level`: 1 in the scripts' loop, 2 only as a subroutine, 0 not at all, as
// `executeScript` passes over a script of another level and `executeScripts` over a subroutine.
fn script_runs(script, level) {
    if !script.get("levels").at(level) {
        0
    } else if script.get("subroutine") {
        2
    } else {
        1
    }
}

// The enemy, as `AISkirmishPlayer::acquireEnemy` keeps one: each 5 s, the bot keeps its enemy
// while it plays and else takes the playing enemy whose start lies nearest its own. The original
// measures to the middle of each enemy's structures, which the bot does not see.
fn acquire_enemy(ctx, me, home) {
    let enemies = ctx.enemies(me.team);
    if this.frame >= this.enemy_at {
        this.enemy_at = this.frame + 150;
        let keep = false;
        let nearest = ();
        let distance = 0;
        for player in ctx.players {
            if !player.is_held || player.is_out || !enemies.contains(player.team) {
                continue;
            }
            if player.player_slot == this.enemy {
                keep = true;
            }
            let start = start_point(ctx, player);
            if start != () && (nearest == () || home.distance_to(start) < distance) {
                nearest = player.player_slot;
                distance = home.distance_to(start);
            }
        }
        if !keep {
            this.enemy = nearest;
        }
    }
    for player in ctx.players {
        if player.player_slot == this.enemy {
            this.seen.foe = player;
        }
    }
}

// Runs each of `scripts` that runs in the loop, is active and is due, the first of them the
// memory's script `first`.
fn run_scripts(ctx, scripts, first) {
    for at in 0..scripts.len() {
        let i = first + at;
        if this.runs[i] == 1 && this.active[i] && this.frame >= this.next[i] {
            this.execute(ctx, scripts.at(at), i);
        }
    }
}

// Runs `script`, the memory's script `i`, as `executeScript` does past its checks: a script of a
// delay waits it before it runs again; then it runs once for each instance of the team its
// conditions name, as its condition team, or once for none when that team has none.
fn execute(ctx, script, i) {
    let delay = script.get("delay_s");
    if delay > 0 {
        this.next[i] = this.frame + delay * 30;
    }
    let held = this.instances_of(this.team_names.index_of(script.get("team")));
    let cond = this.cond;
    if held.is_empty() {
        this.cond = -1;
        this.execute_once(ctx, script, i);
    } else {
        for id in held {
            this.cond = id;
            this.execute_once(ctx, script, i);
        }
    }
    this.cond = cond;
}

// Runs `script`, the memory's script `i`, once: when its conditions hold, its actions run and a
// one-shot script ends, and else its false actions run, and a one-shot script of any ends.
fn execute_once(ctx, script, i) {
    if this.holds_script(ctx, script, i) {
        this.act(ctx, script.get("actions"));
        if script.get("one_shot") {
            this.active[i] = false;
        }
    } else {
        let actions = script.get("actions_false");
        if actions.len() > 0 {
            this.act(ctx, actions);
            if script.get("one_shot") {
                this.active[i] = false;
            }
        }
    }
}

// Whether the conditions of `script`, the memory's script `i`, hold: any of its lists of which each
// condition holds, an empty list none, as `evaluateConditions` passes over an empty one.
fn holds_script(ctx, script, i) {
    this.script_i = i;
    let conditions = script.get("conditions");
    for o in 0..conditions.len() {
        let all = conditions.at(o);
        if all.len() == 0 {
            continue;
        }
        let holds = true;
        for a in 0..all.len() {
            if !this.holds(ctx, all.at(a)) {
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

// Whether `condition` holds, as `ScriptConditions` evaluates its kind; false for a kind
// the bot does not run, and for a player's state it does not see: the money, the power and the
// sciences of another player. A name of the match reads as `()` where the import made none of
// it. A side is `<This Player>` or its enemy, a comparison's left side the
// first number the condition names, as `PLAYER_HAS_CREDITS` puts the credits first. A team is
// one `team_named` names, and an area one `area` does; a team's surfaces count every member.
fn holds(ctx, condition) {
    let p = condition.get("params");
    switch condition.get("kind") {
        "condition_true" => true,
        "flag" => (this.flags[p.at(0)] ?? false) == p.at(1),
        "counter" => compare(this.counter(p.at(0)), p.at(1), p.at(2)),
        "timer_expired" => {
            let end = this.timers[p.at(0)];
            end != () && end - this.frame < 1
        }
        "player_has_credits" => {
            let player = this.side(p.at(2));
            player == this.seen.me && compare(p.at(0), p.at(1), player.resource("money"))
        }
        "player_has_object_comparison" => {
            let count = this.count_of(p.at(0), p.text_at(3));
            count != () && compare(count, p.at(1), p.at(2))
        }
        "built_by_player" => {
            let kind = p.text_at(0);
            let count = if kind != () && !(kind in this.lists) {
                this.count_of(p.at(1), kind)
            };
            count != () && count > 0
        }
        "player_has_power" => {
            let player = this.side(p.at(0));
            player == this.seen.me && player.power_given >= player.power_used
        }
        "player_has_no_power" => {
            let player = this.side(p.at(0));
            player == this.seen.me && player.power_given < player.power_used
        }
        "player_power_compare_percent" => {
            let player = this.side(p.at(0));
            let used = if player == this.seen.me { player.power_used };
            let over = if used == 0 { 1 } else { used };
            used != () && compare(player.power_given * 100, p.at(1), p.at(2) * over)
        }
        "start_position_is" => {
            let player = this.side(p.at(0));
            let place = if player != () { start_place(ctx, player) };
            place != () && place + 1 == p.at(1)
        }
        "skirmish_player_faction" => {
            let player = this.side(p.at(0));
            let chosen = if player != () { ctx.chosen(player, "faction") } else { [] };
            let ai = if !chosen.is_empty() { ctx.data.get("factions").get(chosen[0]) };
            ai != () && ai.get("side") == p.at(1)
        }
        "player_acquired_science" => {
            let player = this.side(p.at(0));
            let perk = p.text_at(1);
            player == this.seen.me && perk != () && player.has_perk(perk)
        }
        "team_has_units" => this.team_has_units(p.at(0)),
        "named_not_destroyed" => this.named_unit(ctx, p.at(0)) != (),
        "player_triggered_special_power" => {
            let at = this.triggered.index_of(p.text_at(1));
            if this.side(p.at(0)) == this.seen.me && at >= 0 {
                this.triggered.remove(at);
                true
            } else {
                false
            }
        }
        // A power completes only as an object of its completion dies, which the bot does not
        // see; the import writes down a test of a power one completes (09-zero-hour.md, A power
        // completes as its object dies).
        "player_completed_special_power" => false,
        "skirmish_special_power_ready" => {
            this.side(p.at(0)) == this.seen.me && this.power_ready(ctx, p.text_at(1)) != ()
        }
        "skirmish_unowned_faction_unit_exists" => {
            let eye = this.seen.eye;
            let count = 0;
            if eye != () {
                for unit in ctx.find_visible(eye, eye.position, this.far, "all:unmanned") {
                    if unit.owner == () {
                        count += 1;
                    }
                }
            }
            compare(count, p.at(1), p.at(2))
        }
        "supply_source_safe" => {
            let source = if this.side(p.at(0)) == this.seen.me {
                this.supply_source(ctx, p.at(1))
            };
            source == () || this.is_safe(ctx, source.position, source.unit_type)
        }
        "skirmish_value_in_area" => {
            let player = this.side(p.at(0));
            let area = this.area(ctx, p.at(3));
            if player == () || area == () {
                false
            } else {
                let total = 0;
                for unit in player.units {
                    if area.has_point(unit.position) {
                        total += this.cost_of(ctx, unit.unit_type);
                    }
                }
                compare(total, p.at(1), p.at(2))
            }
        }
        "team_destroyed" => {
            let id = this.team_named(p.at(0));
            id >= 0 && this.alive_of(id) == 0
        }
        "team_inside_area_partially" => {
            let id = this.team_named(p.at(0));
            let area = this.area(ctx, p.at(1));
            let inside = false;
            if id >= 0 && area != () {
                for unit in this.units_of(id) {
                    if area.has_point(unit.position) {
                        inside = true;
                        break;
                    }
                }
            }
            inside
        }
        "skirmish_tech_building_within_distance" => {
            let player = this.side(p.at(0));
            let key = `${this.script_i}|${p.at(1)}|${p.at(2)}`;
            let area = this.area(ctx, p.at(2));
            if player == () {
                false
            } else if key in this.cached {
                this.cached[key]
            } else if area == () {
                false
            } else {
                let found = this.tech_near(ctx, player, area, p.at(1));
                this.cached[key] = found;
                found
            }
        }
        "player_has_comparison_unit_type_in_trigger_area" => {
            let player = this.side(p.at(0));
            let area = this.area(ctx, p.at(4));
            let what = p.text_at(3);
            if player == () || area == () || what == () {
                false
            } else {
                let kinds = this.lists[what] ?? [what];
                let count = 0;
                for unit in player.units {
                    if kinds.contains(unit.unit_type) && area.has_point(unit.position) {
                        count += 1;
                    }
                }
                compare(count, p.at(1), p.at(2))
            }
        }
        _ => false,
    }
}

// Whether `a` stands to `b` as `operator` compares them.
fn compare(a, operator, b) {
    switch operator {
        "<" => a < b,
        "<=" => a <= b,
        "==" => a == b,
        ">=" => a >= b,
        ">" => a > b,
        "!=" => a != b,
        _ => false,
    }
}

// The player the side `name` names: the bot's, or its enemy; `()` for another, or no enemy.
fn side(name) {
    switch name {
        "<This Player>" => this.seen.me,
        "<This Player's Enemy>" => this.seen.foe,
        _ => (),
    }
}

// The value of the counter `name`: a timer's frames left, which stop at -1 as
// `ScriptEngine::update` counts one down, else the counter's, 0 before a script sets it.
fn counter(name) {
    let end = this.timers[name];
    if end == () {
        return this.counters[name] ?? 0;
    }
    let left = end - this.frame;
    if left < -1 { -1 } else { left }
}

// How many units the side `side` holds of the unit type or the object list `what`, of those the bot
// sees, its sites among them; 0 of `()`, a name the import made none of, which no unit is; `()`
// for a side of no player.
fn count_of(side, what) {
    let player = this.side(side);
    if player == () {
        return ();
    }
    let key = "own_n";
    if player != this.seen.me {
        key = "foe_n";
        if this.seen.foe_n == () {
            let counts = #{};
            for unit in player.units {
                let kind = unit.unit_type;
                counts[kind] = (counts[kind] ?? 0) + 1;
            }
            this.seen.foe_n = counts;
        }
    }
    if what == () {
        return 0;
    }
    let list = this.lists[what];
    if list == () {
        return this.seen[key][what] ?? 0;
    }
    let count = 0;
    for kind in list {
        count += this.seen[key][kind] ?? 0;
    }
    count
}

// Runs each of `actions`.
fn act(ctx, actions) {
    for at in 0..actions.len() {
        this.act_one(ctx, actions.at(at));
    }
}

// Runs `action`, as `ScriptActions` runs its kind; nothing of a kind the bot does not run. The
// music, and the base's and the units' construction, which a skirmish player holds from its start,
// do nothing. A team guards an area at its center, attacks one by an attack-move to its center,
// and hunts, with or without its command button, as `hunt_with` (09-zero-hour.md, A team's orders
// are the engine's); it enters, garrisons, loads, crews and leaves as the engine's entries do
// (09-zero-hour.md, A team enters by the engine's entries); and it uses a command button by the
// action its type made of it (09-zero-hour.md, A command button is its type's action).
fn act_one(ctx, action) {
    let p = action.get("params");
    switch action.get("kind") {
        "objectlist_addobjecttype" => this.add_to_list(p.at(0), p.text_at(1)),
        "enable_script" => this.enable(p.at(0), true),
        "disable_script" => this.enable(p.at(0), false),
        "set_flag" => {
            this.flags[p.at(0)] = p.at(1);
        }
        "set_counter" => this.set_counter(p.at(0), p.at(1)),
        "increment_counter" => this.set_counter(p.at(1), this.counter(p.at(1)) + p.at(0)),
        "set_timer" => this.set_timer(p.at(0), p.at(1)),
        "set_millisecond_timer" => this.set_timer(p.at(0), (p.at(1) * 30).ceil()),
        "set_random_timer" => this.set_timer(p.at(0), this.random(p.at(1), p.at(2))),
        "set_random_msec_timer" => {
            let seconds = this.random(whole(p.at(1)), whole(p.at(2)));
            this.set_timer(p.at(0), seconds * 30);
        }
        "call_subroutine" => this.call_subroutine(ctx, p.at(0)),
        "skirmish_build_building" => this.prioritize(p.text_at(0)),
        "ai_player_build_supply_center" => {
            if this.side(p.at(0)) == this.seen.me && p.text_at(1) != () {
                this.build_by_supplies(ctx, p.text_at(1), p.at(2));
            }
        }
        "skirmish_build_structure_front" => this.build_defense(ctx, p.text_at(0), false),
        "skirmish_build_structure_flank" => this.build_defense(ctx, p.text_at(0), true),
        "skirmish_build_base_defense_front" => {
            this.build_defense(ctx, this.seen.ai.get("base_defense"), false);
        }
        "skirmish_build_base_defense_flank" => {
            this.build_defense(ctx, this.seen.ai.get("base_defense"), true);
        }
        "ai_player_build_type_nearest_team" => {
            if this.side(p.at(0)) == this.seen.me {
                this.build_near_team(p.text_at(1), this.team_named(p.at(2)));
            }
        }
        "player_give_money" => {
            if this.side(p.at(0)) == this.seen.me && p.at(1) > 0 {
                ctx.input("give", p.at(1));
            }
        }
        "ai_player_build_upgrade" => this.build_upgrade(ctx, p.at(0), p.text_at(1)),
        "build_team" => {
            let t = this.team_names.index_of(p.at(0));
            if t >= 0 {
                this.build_team(ctx, t, true);
            }
        }
        "recruit_team" => {
            let t = this.team_names.index_of(p.at(0));
            if t >= 0 {
                this.recruit_team(ctx, t, p.at(1));
            }
        }
        "team_guard_area" => this.guard_area(ctx, this.team_named(p.at(0)), p.at(1)),
        "team_attack_area" => {
            let id = this.team_named(p.at(0));
            let area = this.area(ctx, p.at(1));
            let units = this.units_of(id);
            if area != () && !units.is_empty() {
                this.team_order(ctx, id, "");
                let to = [area.center.x, area.center.z];
                ctx.order(units, #{ orders: #{ attack_move: #{ to: to } } });
                this.given = true;
            }
        }
        "team_hunt" | "team_hunt_with_command_button" => {
            let id = this.team_named(p.at(0));
            if id >= 0 {
                this.team_order(ctx, id, "hunt");
                this.hunt_with(ctx, this.units_of(id));
            }
        }
        "team_stop" => this.stop_team(ctx, this.team_named(p.at(0)), false),
        "team_stop_and_disband" => this.stop_team(ctx, this.team_named(p.at(0)), true),
        "team_merge_into_team" => this.merge(ctx, p.at(0), p.at(1)),
        "team_available_for_recruitment" => {
            let at = this.slot(this.team_named(p.at(0)));
            if at >= 0 {
                this.teams[at].recruitable = p.at(1);
            }
        }
        "team_increase_priority" | "team_decrease_priority" => {
            let at = this.slot(this.team_named(p.at(0)));
            if at >= 0 {
                let t = this.teams[at].t;
                let team = this.seen.ai.get("teams").at(t);
                if action.get("kind") == "team_increase_priority" {
                    this.priority[t] += team.get("priority_rise");
                } else {
                    this.priority[t] -= team.get("priority_fall");
                }
            }
        }
        "team_execute_sequential_script" => {
            let at = this.slot(this.team_named(p.at(0)));
            let i = this.names.index_of(p.at(1));
            if at >= 0 && i >= 0 && this.teams[at].seq.len() < 16 {
                this.team_order(ctx, this.teams[at].id, "");
                this.idle_team(ctx, this.teams[at].id);
                this.teams[at].seq.push(#{ s: i, at: -1 });
            }
        }
        "team_stop_sequential_script" => {
            let at = this.slot(this.team_named(p.at(0)));
            if at >= 0 {
                this.teams[at].seq = [];
            }
        }
        "skirmish_move_to_approach_path" => {
            let id = this.team_named(p.at(0));
            let way = this.approach(ctx, id, p.at(1));
            if way != () {
                this.team_order(ctx, id, "");
                let to = [way.position.x, way.position.z];
                this.order_team(ctx, id, #{ orders: #{ move: #{ to: to } } });
            }
        }
        "skirmish_follow_approach_path" => {
            let id = this.team_named(p.at(0));
            let way = this.approach(ctx, id, p.at(1));
            if way != () {
                this.team_order(ctx, id, "");
                this.follow(ctx, id, way);
            }
        }
        "team_enter_named" => {
            let id = this.team_named(p.at(0));
            let into = this.named_unit(ctx, p.at(1));
            if into != () {
                this.team_order(ctx, id, "");
                this.order_team(ctx, id, #{ orders: #{ enter: #{ target: #{ id: into.id } } } });
            }
        }
        "team_garrison_nearest_building" => this.garrison_nearest(ctx, this.team_named(p.at(0))),
        "team_load_transports" => this.load_transports(ctx, this.team_named(p.at(0))),
        "team_capture_nearest_unowned_faction_unit" => {
            this.capture_nearest(ctx, this.team_named(p.at(0)));
        }
        "team_exit_all" => this.exit_all(ctx, this.team_named(p.at(0))),
        "team_move_towards_nearest_object_type" => {
            this.move_towards(ctx, this.team_named(p.at(0)), p.text_at(1), p.at(2));
        }
        "team_guard_in_tunnel_network" => {
            let id = this.team_named(p.at(0));
            this.team_order(ctx, id, "tunnel");
            let at = this.slot(id);
            if at >= 0 {
                this.teams[at].nemesis = ();
            }
        }
        "team_use_commandbutton_ability" => {
            this.use_button(ctx, this.members_named(p.at(0)), p.text_at(1), num(100));
        }
        "team_partial_use_commandbutton" => {
            this.use_button(ctx, this.members_named(p.at(1)), p.text_at(2), p.at(0));
        }
        "team_all_use_commandbutton_on_nearest_objecttype" => {
            this.use_button_at(ctx, this.members_named(p.at(0)), p.text_at(1), p.text_at(2));
        }
        // Waits, as a sequential script's action, while a member is not ready.
        "skirmish_wait_for_commandbutton_available_all" => {
            this.waits = !this.button_ready(ctx, this.members_named(p.at(1)), p.text_at(2));
        }
        "skirmish_fire_special_power_at_most_cost" => {
            if this.side(p.at(0)) == this.seen.me {
                this.fire_power(ctx, p.text_at(1));
            }
        }
        "no_op" | "music_set_track" | "player_enable_base_construction"
            | "player_enable_unit_construction" => (),
        _ => (),
    }
}

// Adds the unit type `kind` to the object list `list`, once; nothing for `()`, a name the import
// made none of.
fn add_to_list(list, kind) {
    if kind == () {
        return;
    }
    if !(list in this.lists) {
        this.lists[list] = [];
    }
    if !this.lists[list].contains(kind) {
        this.lists[list].push(kind);
    }
}

// Sets the group and the script of the name `name` active, or not, as `enableScript` and
// `disableScript` set both.
fn enable(name, on) {
    let g = this.group_names.index_of(name);
    if g >= 0 {
        this.groups[g] = on;
    }
    let i = this.names.index_of(name);
    if i >= 0 {
        this.active[i] = on;
    }
}

// Sets the counter `name` to `value`; a timer stays one and counts down from it, as
// `ScriptEngine::setCounter` keeps its timer's flag.
fn set_counter(name, value) {
    if name in this.timers {
        this.timers[name] = this.frame + value;
    } else {
        this.counters[name] = value;
    }
}

// Makes the counter `name` a timer of `frames`, as `ScriptEngine::setTimer`; a timer set below -1
// reads -1, which no skirmish script sets.
fn set_timer(name, frames) {
    this.timers[name] = this.frame + frames;
    this.counters.remove(name);
}

// A whole number from `low` through `high`, `high` when `low` is not below it, as
// `GetGameLogicRandomValue` draws one, from the bot's own stream, as a think draws from none of the
// match: a linear congruential generator's top 24 bits of 32.
fn random(low, high) {
    this.seed = (this.seed * 1664525 + 1013904223) % 4294967296;
    if low >= high {
        return high;
    }
    low + (this.seed / 256) % (high - low + 1)
}

// The whole number of `real`, rounded toward 0, as C++ converts a `Real` to an `Int`.
fn whole(real) {
    if real < 0 { real.ceil() } else { real.floor() }
}

// Runs the subroutine `name`: the group of that name, if a subroutine and active, else the script,
// if a subroutine, as `ScriptEngine::callSubroutine`; nothing past 4 calls deep.
fn call_subroutine(ctx, name) {
    if this.depth >= 4 {
        return;
    }
    this.depth += 1;
    let ai = this.seen.ai;
    let g = this.group_names.index_of(name);
    if g >= 0 {
        if this.group_sub[g] && this.groups[g] {
            this.run_scripts(ctx, ai.get("groups").at(g).get("scripts"), this.first[g]);
        }
    } else {
        let i = this.names.index_of(name);
        if i >= 0 && this.runs[i] == 2 && this.active[i] && this.frame >= this.next[i] {
            let g = this.owner[i];
            let scripts = if g < 0 { ai.get("scripts") } else { ai.get("groups").at(g).get("scripts") };
            let first = if g < 0 { 0 } else { this.first[g] };
            this.execute(ctx, scripts.at(i - first), i);
        }
    }
    this.depth -= 1;
}

// Marks the first entry of the unit type `kind` the build list holds no building of, and does not
// mark already, to build first, as `AISkirmishPlayer::buildSpecificAIBuilding`.
fn prioritize(kind) {
    for at in 0..this.base.len() {
        let state = this.base[at];
        if state.kind == kind && !state.held && state.ordered < 0 && !state.priority {
            this.base[at].priority = true;
            return;
        }
    }
}

// Orders the research of `upgrade`, the modifier it gives, of the side `side`, the bot's, at the
// first building of its build list that may start it, as `AIPlayer::buildUpgrade`, which the
// research's checks refuse once it is held or under way.
fn build_upgrade(ctx, side, upgrade) {
    if this.side(side) != this.seen.me || upgrade == () {
        return;
    }
    let action = `research_${upgrade}`;
    for unit in this.seen.base {
        if unit != () && ctx.can_start(unit, action) {
            ctx.order([unit], #{ orders: #{ slot: #{ slot: action, target: "none" } } });
            return;
        }
    }
}

// The building of each entry of the build list, as the think began: each takes the nearest
// building of its unit type no entry before it took, within the place search's reach of its spot,
// as a build's place is the nearest round it, or with none the nearest hole its building leaves,
// as `processBaseBuilding` takes a GLA hole for its entry's building (09-zero-hour.md, A hole holds
// its entry). A site at a hole's place is the hole's to rebuild, which no entry takes. An entry
// whose building fell is lost at the frame, as `processBaseBuilding` stamps one.
fn match_base(ctx, home) {
    let reach = ctx.params.place_gap * ctx.params.place_steps;
    let pits = [];
    for kind in this.hole_kinds {
        for hole in this.seen.own[kind] ?? [] {
            pits.push(hole.position);
        }
    }
    let taken = [];
    for at in 0..this.base.len() {
        let entry = this.base[at];
        let spot = spot_of(home, entry);
        let best = ();
        let distance = 0;
        for unit in this.seen.own[entry.kind] ?? [] {
            let to = unit.position.distance_to(spot);
            let rebuilt = unit.site_progress != () && pits.contains(unit.position);
            if to <= reach && !rebuilt && !taken.contains(unit) && (best == () || to < distance) {
                best = unit;
                distance = to;
            }
        }
        let hole = this.structure(entry.kind).hole;
        if best == () && hole != () {
            for unit in this.seen.own[hole] ?? [] {
                let to = unit.position.distance_to(spot);
                if to <= reach && !taken.contains(unit) && (best == () || to < distance) {
                    best = unit;
                    distance = to;
                }
            }
        }
        this.seen.base.push(best);
        if best != () {
            taken.push(best);
            this.base[at].held = true;
            this.base[at].ordered = -1;
        } else if this.base[at].held {
            this.base[at].held = false;
            this.base[at].lost = this.frame;
        }
    }
}

// The spot of the build list's `entry` at the start `home`.
fn spot_of(home, entry) {
    vector(home.x + entry.offset[0], home.y, home.z + entry.offset[1])
}

// Adds an entry of the unit type `kind` at `spot` to build first, once, as
// `addToPriorityBuildList` adds one before the list's others.
fn build_first(kind, spot) {
    let home = this.seen.home;
    let degrees = this.structure(kind).degrees;
    this.base.insert(0, #{
        kind: kind, offset: [spot.x - home.x, spot.z - home.z], degrees: degrees,
        automatic: false, held: false, lost: -1, ordered: -1, priority: true, builds: 1,
        builder: -1,
    });
    this.seen.base.insert(0, ());
}

// The radius, the angle, whether it is a cash generator and the hole it leaves of the unit type
// `kind`, as the bot's data gives them; 0, 0, no and none for a type it lacks.
fn structure(kind) {
    let structure = this.seen.data.get("structures").get(kind);
    if structure == () {
        return #{ radius: 0, degrees: 0, cash_generator: false, hole: () };
    }
    #{
        radius: structure.get("radius"), degrees: structure.get("degrees"),
        cash_generator: structure.get("cash_generator"), hole: structure.get("hole"),
    }
}

// The middle of the build list's base, as `computeCenterAndRadiusOfBase` takes it at the start.
fn base_center() {
    let center = this.seen.ai.get("base").get("center");
    let home = this.seen.home;
    vector(home.x + center.at(0), home.y, home.z + center.at(1))
}

// Whether `spot` is safe to build `kind` at, as `isLocationSafe`: no hostile the bot sees, but a
// harvester or a dozer, within `SupplyCenterSafeRadius` of it and the structure's radius.
fn is_safe(ctx, spot, kind) {
    let eye = this.seen.eye;
    if eye == () {
        return true;
    }
    let values = this.seen.data.get("values");
    let radius = values.get("supply_safe_radius") + this.structure(kind).radius;
    ctx.find_visible(eye, spot, radius, "hostiles:!harvester:!dozer").is_empty()
}

// The supply source the bot expands to, as `findSupplyCenter`, of the units the map places: the
// nearest to its base of those its enemy does not hold, that hold `least` at the amount it last
// saw of each, or that it never saw, with no cash generator of its own within 200 of their edge,
// and no closer to its enemy's start than 2/3 of the squared distance to its base; with none,
// `least` halved while it stays above 100. `()` with none.
fn supply_source(ctx, least) {
    let foe = this.seen.foe;
    let foe_at = if foe != () { start_point(ctx, foe) };
    let foe_team = if foe != () { foe.team };
    let center = this.base_center();
    let cash = [];
    for unit in this.seen.me.units {
        if unit.has_tag("cash_generator") {
            cash.push(unit.position);
        }
    }
    loop {
        let best = ();
        let distance = 0;
        for placed in this.sources {
            let source = placed.unit;
            let kind = source.unit_type;
            if foe_team != () && source.team == foe_team {
                continue;
            }
            let held = this.supply_held(ctx, placed.at, source);
            if held != () && held < least {
                continue;
            }
            let reach = 200 + this.structure(kind).radius;
            let near = false;
            for point in cash {
                if point.is_within(source.position, reach) {
                    near = true;
                }
            }
            if near {
                continue;
            }
            let to = source.position.distance_to(center);
            let squared = to * to;
            if foe_at != () {
                let foe_to = source.position.distance_to(foe_at);
                if squared * 2 > foe_to * foe_to * 3 {
                    continue;
                }
            }
            if best == () || squared < distance {
                best = source;
                distance = squared;
            }
        }
        if best != () || least / 2 <= 100 {
            return best;
        }
        least /= 2;
    }
}

// The amount the supply source the map places `at` in its list, `source`, held when the bot last
// saw it, which it reads as it sees it; `()` before it saw it.
fn supply_held(ctx, at, source) {
    let key = `${at}`;
    let eye = this.seen.eye;
    if eye != () {
        for unit in ctx.find_visible(eye, source.position, 1, "all") {
            if unit.unit_type == source.unit_type {
                this.supplies[key] = unit.node_amount;
            }
        }
    }
    this.supplies[key]
}

// Builds `kind` by a supply source, as `buildBySupplies`: a cash generator 30 short of the source
// that holds `least`, towards the base; another structure by the source it last built by, else
// by that one, its source's radius towards its enemy's start.
fn build_by_supplies(ctx, kind, least) {
    let cash = this.structure(kind).cash_generator;
    let source = this.supply_source(ctx, least);
    if !cash && this.warehouse != () {
        source = this.warehouse;
    }
    if source == () {
        return;
    }
    let at = source.position;
    let from = if cash { this.base_center() } else if this.seen.foe != () {
        start_point(ctx, this.seen.foe)
    };
    let away = if from != () { from.direction_to(at) };
    if away != () {
        let short = if cash { 30 } else { this.structure(source.unit_type).radius };
        at = at - away * short;
    }
    this.build_first(kind, at);
    this.warehouse = source;
}

// Builds `kind` on the ring of the base's defenses, as `buildAIBaseDefenseStructure`: towards the
// waypoint of its start's path `Center<n>` nearest the base's center, or with none its enemy's
// start; on the flank alternately towards that of `Flank<n>` and of `Backdoor<n>`, nothing with
// none. Each takes the next angle of its side, left and right in turn, apart by four of its radii,
// and nothing past 60° either way, as the original builds none past 60° to the left.
fn build_defense(ctx, kind, flank) {
    let place = start_place(ctx, this.seen.me);
    if kind == () || place == () {
        return;
    }
    let count = if flank { this.defense.flank } else { this.defense.front };
    let label = if !flank { "center" } else if count % 2 == 1 { "flank" } else { "backdoor" };
    let center = this.base_center();
    let goal = this.way_on(ctx, `${label}${place + 1}`, center);
    let to = if goal != () { goal.position } else if !flank && this.seen.foe != () {
        start_point(ctx, this.seen.foe)
    };
    let toward = if to != () { center.direction_to(to) };
    if toward == () {
        return;
    }
    let base = this.seen.ai.get("base");
    let ring = base.get("radius") + this.seen.data.get("values").get("defense_distance");
    let step = this.structure(kind).radius * base.get("defense_degrees");
    let side = if flank { if count % 2 == 1 { 2 } else { 4 } } else { 0 };
    let selector = if flank { count / 2 } else { count };
    let angle = 0;
    if selector % 2 == 1 {
        this.defense.angles[side + 1] -= step;
        angle = this.defense.angles[side + 1];
    } else {
        angle = this.defense.angles[side];
        this.defense.angles[side] += step;
    }
    if angle > 60 || angle < -60 {
        return;
    }
    if flank {
        this.defense.flank += 1;
    } else {
        this.defense.front += 1;
    }
    this.build_first(kind, center + (toward * ring).rotated(angle));
}

// The first of the bot's units, in their order, that may start an action of the power `name`, as
// `ctx.can_start` finds it, with the action, its slot's, and the power; `()` with none, or for a
// power the import made no action of. As `evaluateSkirmishSpecialPowerIsReady` takes a power its
// unit's science, its construction, its disabling and its timer allow (09-zero-hour.md, A power
// fires at what the bot sees).
fn power_ready(ctx, name) {
    let power = if name != () { this.seen.data.get("powers").get(name) };
    if power == () {
        return ();
    }
    let actions = power.get("actions");
    for unit in this.seen.me.units {
        for at in 0..actions.len() {
            if ctx.can_start(unit, actions.at(at)) {
                return #{ unit: unit, slot: actions.at(at), power: power };
            }
        }
    }
    ()
}

// Fires the power `name` of the first unit that may, as `doSkirmishFireSpecialPowerAtMostCost`
// fires the first of each team, whose buildings, the powers' holders, are all in its default team:
// cluster mines at its own base's entrance, a sneak attack's tunnel by its build's place at the
// point of the enemy's most value that its defenses and its army leave, and any other at the
// point of the enemy's most value, each of a radius of 50 at least; nothing with no enemy, or with
// no point of any value (09-zero-hour.md, A power fires at what the bot sees).
fn fire_power(ctx, name) {
    let ready = this.power_ready(ctx, name);
    let foe = this.seen.foe;
    if ready == () || foe == () {
        return;
    }
    let power = ready.power;
    let radius = power.get("radius");
    if radius < 50 {
        radius = 50;
    }
    let aim = power.get("aim");
    let at = if aim == "mines" {
        this.mines_point(ctx, foe)
    } else {
        this.value_point(ctx, foe, radius, aim != "sneak")
    };
    if at == () {
        return;
    }
    if aim == "sneak" {
        let near = #{ near: [at.x, at.z], gap: ctx.params.place_gap, steps: ctx.params.place_steps };
        let target = #{ point: #{ at: near, angle: 0 } };
        ctx.order([ready.unit], #{ orders: #{ build: #{ slot: ready.slot, target: target } } });
    } else {
        let target = #{ point: [at.x, at.z] };
        ctx.order([ready.unit], #{ orders: #{ slot: #{ slot: ready.slot, target: target } } });
    }
}

// Where cluster mines land, as `AISkirmishPlayer::computeSuperweaponTarget` lays them: from the
// base's center, its radius towards the waypoint nearest it of its start's path `Center<n>`,
// `Flank<n>` or `Backdoor<n>`, drawn, or with none towards the middle of `foe`'s structures the
// bot sees, else `foe`'s start.
fn mines_point(ctx, foe) {
    let center = this.base_center();
    let mode = this.random(0, 2);
    let label = if mode == 1 { "flank" } else if mode == 2 { "backdoor" } else { "center" };
    let place = start_place(ctx, this.seen.me);
    let way = if place != () { this.way_on(ctx, `${label}${place + 1}`, center) };
    let goal = if way != () { way.position } else {
        let bounds = structure_bounds(foe);
        if bounds != () {
            vector((bounds.lo.x + bounds.hi.x) / 2, 0, (bounds.lo.z + bounds.hi.z) / 2)
        } else {
            start_point(ctx, foe)
        }
    };
    let toward = if goal != () { center.direction_to(vector(goal.x, center.y, goal.z)) };
    if toward == () {
        return center;
    }
    center + toward * this.seen.ai.get("base").get("radius")
}

// The corners of the box of `player`'s structures the bot sees on the ground plane, `lo` and
// `hi`; `()` with none.
fn structure_bounds(player) {
    let lo = ();
    let hi = ();
    for unit in player.units {
        if !unit.has_tag("structure") {
            continue;
        }
        let at = unit.position;
        if lo == () {
            lo = #{ x: at.x, z: at.z };
            hi = #{ x: at.x, z: at.z };
        } else {
            if at.x < lo.x { lo.x = at.x; }
            if at.z < lo.z { lo.z = at.z; }
            if at.x > hi.x { hi.x = at.x; }
            if at.z > hi.z { hi.z = at.z; }
        }
    }
    if lo == () { () } else { #{ lo: lo, hi: hi } }
}

// The point of `foe`'s most value a power of `radius` lands on, as `AIPlayer::
// computeSuperweaponTarget` finds it, of the units of `foe` the bot sees: over the box of their
// structures, or with none the whole map, a grid of at most 10 by 10, walked from a corner drawn,
// takes the point of the most value within twice the radius; then 11 points along its diagonal,
// a tenth of the radius apart, take the most within the radius, a tie the middle of its points,
// as the original's second search steps both axes by its first. With `military`, every unit counts
// its cost, but an aircraft in the air; without, as a sneak attack aims, a defense and an army
// count against it. `foe`'s start when the bot sees none of its units; `()` when no point holds
// any value.
fn value_point(ctx, foe, radius, military) {
    let units = foe.units;
    if units.is_empty() {
        return start_point(ctx, foe);
    }
    let bounds = structure_bounds(foe);
    if bounds == () {
        let min = ctx.map.min;
        let max = ctx.map.max;
        bounds = #{ lo: #{ x: min.x, z: min.z }, hi: #{ x: max.x, z: max.z } };
    }
    let lo = bounds.lo;
    let hi = bounds.hi;
    // The original narrows the box by the radius across x alone.
    lo.x += radius;
    hi.x -= radius;
    if hi.x < lo.x {
        lo.x = (lo.x + hi.x) / 2;
        hi.x = lo.x;
    }
    if hi.z < lo.z {
        lo.z = (lo.z + hi.z) / 2;
        hi.z = lo.z;
    }
    let width = hi.x - lo.x;
    let height = hi.z - lo.z;
    let x_count = (width / radius).ceil() + 1;
    let z_count = (height / radius).ceil() + 1;
    if x_count > 10 { x_count = 10; }
    if z_count > 10 { z_count = 10; }
    let corner = this.random(1, 4);
    let x_delta = if corner == 1 || corner == 3 { 1 } else { -1 };
    let z_delta = if corner <= 2 { 1 } else { -1 };
    let x_start = if x_delta == 1 { 0 } else { x_count };
    let z_start = if z_delta == 1 { 0 } else { z_count };
    let best = ();
    let cash = -1;
    let x_index = x_start;
    for x in 0..x_count {
        let z_index = z_start;
        for z in 0..z_count {
            let at = vector(lo.x + width * x_index / x_count, 0, lo.z + height * z_index / z_count);
            let value = this.value_at(ctx, units, at, radius * 2, military);
            if value > cash {
                cash = value;
                best = at;
            }
            z_index += z_delta;
        }
        x_index += x_delta;
    }
    if best == () {
        return ();
    }
    cash = -1;
    let sum = ();
    let count = 0;
    for step in 0..11 {
        let offset = (step - 5) * radius / 10;
        let at = vector(best.x + offset, 0, best.z + offset);
        let value = this.value_at(ctx, units, at, radius, military);
        if value > cash {
            cash = value;
            sum = at;
            count = 1;
        } else if value == cash {
            sum = sum + at;
            count += 1;
        }
    }
    if sum == () { () } else { sum * (num(1) / count) }
}

// The value of `units` within `radius` of `at`, as `AIPlayer::getPlayerSuperweaponValue` counts
// it, of a radius of 40 at least, four of the pathfinder's cells, one on its edge among them: each
// unit's cost at the bot's own prices, by 1 at its middle to 0.5 at the edge; a command center's
// and a superweapon's a tenth for each of the two it is, as no power kills them, or without
// `military` five times, as a sneak attack seeks them; and without `military` a defense's and an
// army's five times against it, an army's of neither dozers nor gatherers; with `military`,
// nothing of an aircraft in the air. Rounded toward 0, as the original returns its sum as a whole
// number.
fn value_at(ctx, units, at, radius, military) {
    if radius < 40 {
        radius = 40;
    }
    let cash = num(0);
    for unit in units {
        let against = false;
        if !military {
            if unit.has_tag("base_defense") || unit.has_tag("tech_base_defense") {
                against = true;
            } else if (unit.has_tag("vehicle") || unit.has_tag("infantry"))
                && !unit.has_tag("dozer") && !unit.has_tag("harvester") {
                against = true;
            }
        } else if unit.has_tag("aircraft") && unit.has_tag("air_target") {
            continue;
        }
        let position = vector(unit.position.x, 0, unit.position.z);
        if !at.is_within(position, radius) {
            continue;
        }
        let factor = num(1) - at.distance_to(position) / (radius * 2);
        let value = num(this.cost_of(ctx, unit.unit_type));
        for prime in ["command_center", "superweapon"] {
            if unit.has_tag(prime) {
                value = if military { value / 10 } else { value * 5 };
            }
        }
        if against {
            cash -= factor * value * 5;
        } else {
            cash += factor * value;
        }
    }
    whole(cash)
}

// Builds `kind` at the instance `id`'s middle, as `buildSpecificBuildingNearestTeam` builds at
// its estimated place.
fn build_near_team(kind, id) {
    let units = this.units_of(id);
    if kind != () && !units.is_empty() {
        this.build_first(kind, team_center(units));
    }
}

// The cost in money of the unit type `kind`, its train's or its build's, as its template's build
// cost, kept; 0 for a type of neither.
fn cost_of(ctx, kind) {
    let cost = this.costs[kind];
    if cost == () {
        cost = ctx.cost(`train_${kind}`, "money") ?? ctx.cost(`build_${kind}`, "money") ?? 0;
        this.costs[kind] = cost;
    }
    cost
}

// Orders a builder to build an entry of the build list each 2 s, as `processBaseBuilding` picks
// one, of those whose place is safe: the first marked to build first; else, while the player is
// short of power and no power plant of the list is under way, its first power plant; else its
// first entry built automatically that a builder may start and that has builds left. An entry
// built, ordered within 30 s, or lost within the rebuild delay is passed over; the order takes one
// of its builds. Each site under way keeps its builder at work, as the original resumes a site's
// dozer, or with its builder gone gets another; a builder at a site, or ordered to one within 30
// s, builds no other.
fn build_base(ctx, me, faction, home) {
    let plants = ctx.params[`power_plants_${faction}`];
    let short = me.power_given < me.power_used;
    let builders = [];
    for kind in ctx.params[`start_units_${faction}`] {
        builders += this.seen.own[kind] ?? [];
    }
    let gatherers = ctx.params[`gatherers_${faction}`];
    if this.frame < this.build_at {
        return;
    }
    this.build_at = this.frame + 60;
    let delay = ctx.data.get("values").get("rebuild_delay_s") * 30;
    let busy = #{};
    for at in 0..this.base.len() {
        let state = this.base[at];
        let unit = this.seen.base[at];
        let site = unit != () && unit.site_progress != ();
        let waiting = unit == () && state.ordered >= 0 && this.frame < state.ordered + 900;
        if site || waiting {
            busy[`${state.builder}`] = true;
        }
    }
    let pick = -1;
    let priority = false;
    let power = -1;
    let power_site = false;
    for at in 0..this.base.len() {
        let state = this.base[at];
        let kind = state.kind;
        let unit = this.seen.base[at];
        if unit != () {
            if unit.site_progress != () {
                power_site = power_site || plants.contains(kind);
                let at_work = this.seen.units[`${state.builder}`];
                let action = `build_${kind}`;
                let worker = if at_work != () {
                    if ctx.is_idle(at_work) { at_work }
                } else {
                    builder(ctx, builders, gatherers, action, unit.position, busy)
                };
                if worker != () {
                    // The site the order takes is the builder's nearest of its build's kind.
                    let target = #{ site: "allies" };
                    ctx.order([worker], #{ orders: #{ build: #{ slot: action, target: target } } });
                    this.base[at].builder = worker.id;
                    busy[`${worker.id}`] = true;
                }
            }
            continue;
        }
        if state.ordered >= 0 && this.frame < state.ordered + 900 {
            continue;
        }
        if state.lost >= 0 && this.frame < state.lost + delay {
            continue;
        }
        if !this.is_safe(ctx, spot_of(home, state), kind) {
            continue;
        }
        if state.priority && !priority {
            pick = at;
            priority = true;
        }
        if power < 0 && plants.contains(kind) && (short || state.automatic) {
            power = at;
        }
        if !state.automatic || pick >= 0 || state.builds != () && state.builds <= 0 {
            continue;
        }
        let action = `build_${kind}`;
        if builder(ctx, builders, gatherers, action, spot_of(home, state), busy) != () {
            pick = at;
        }
    }
    if power >= 0 && !power_site && (pick < 0 || this.base[power].kind != this.base[pick].kind) {
        pick = power;
    }
    if pick < 0 {
        return;
    }
    let entry = this.base[pick];
    let action = `build_${entry.kind}`;
    let spot = spot_of(home, entry);
    let unit = builder(ctx, builders, gatherers, action, spot, busy);
    if unit == () {
        return;
    }
    let near = #{ near: [spot.x, spot.z], gap: ctx.params.place_gap, steps: ctx.params.place_steps };
    let target = #{ point: #{ at: near, angle: entry.degrees } };
    ctx.order([unit], #{ orders: #{ build: #{ slot: action, target: target } } });
    this.base[pick].ordered = this.frame;
    this.base[pick].builder = unit.id;
    if this.base[pick].builds != () {
        this.base[pick].builds -= 1;
    }
}

// The builder of `builders` to start `action` at `spot`, as `AIPlayer::findDozer` takes one, of
// those not `busy` at a build nor a hole's rebuilder, which builds its hole's building alone: the
// nearest idle one that may start it, else one that gathers and may, as a GLA worker; `()` with
// none.
fn builder(ctx, builders, gatherers, action, spot, busy) {
    let best = ();
    let distance = 0;
    for unit in builders {
        if `${unit.id}` in busy || unit.has_tag("rebuilder") {
            continue;
        }
        if ctx.is_idle(unit) && ctx.can_start(unit, action) {
            let to = unit.position.distance_to(spot);
            if best == () || to < distance {
                best = unit;
                distance = to;
            }
        }
    }
    if best != () {
        return best;
    }
    for unit in builders {
        let free = !(`${unit.id}` in busy) && !unit.has_tag("rebuilder");
        if free && gatherers.contains(unit.unit_type) && ctx.can_start(unit, action) {
            return unit;
        }
    }
    ()
}

// The place in the memory's teams of the instance `id`; -1 for an id of none, or of one deleted.
fn slot(id) {
    if id < 0 {
        return -1;
    }
    for at in 0..this.teams.len() {
        if this.teams[at].id == id {
            return if this.teams[at].dead { -1 } else { at };
        }
    }
    -1
}

// The ids of the instances of the team `t`, in their order; none for `t` below 0.
fn instances_of(t) {
    let ids = [];
    if t < 0 {
        return ids;
    }
    for at in 0..this.teams.len() {
        if !this.teams[at].dead && this.teams[at].t == t {
            ids.push(this.teams[at].id);
        }
    }
    ids
}

// The instance the name `name` names, as `ScriptEngine::getTeamNamed`: `<This Team>` the calling
// team, else the condition team; a team's name the calling or the condition team of that name,
// else its first instance; -1 for none.
fn team_named(name) {
    if name == "<This Team>" {
        return if this.calling >= 0 { this.calling } else { this.cond };
    }
    let t = this.team_names.index_of(name);
    if t < 0 {
        return -1;
    }
    for id in [this.calling, this.cond] {
        let at = this.slot(id);
        if at >= 0 && this.teams[at].t == t {
            return id;
        }
    }
    let held = this.instances_of(t);
    if held.is_empty() { -1 } else { held[0] }
}

// Whether the team the name `name` names has a living member, as `evaluateHasUnits`: `<This Team>`
// and a name of the calling team's that team, else any instance of the name.
fn team_has_units(name) {
    let at = this.slot(this.team_named("<This Team>"));
    if name == "<This Team>" || at >= 0 && this.team_names[this.teams[at].t] == name {
        return at >= 0 && this.alive_of(this.teams[at].id) > 0;
    }
    for id in this.instances_of(this.team_names.index_of(name)) {
        if this.alive_of(id) > 0 {
            return true;
        }
    }
    false
}

// The living members of the instance `id`, as the think began; none for -1.
fn units_of(id) {
    let units = [];
    let at = this.slot(id);
    if at < 0 {
        return units;
    }
    for member in this.teams[at].members {
        let unit = this.seen.units[`${member}`];
        if unit != () {
            units.push(unit);
        }
    }
    units
}

// The count of the living members of the instance `id`, those inside its player's containers among
// them, as a rider counts among its team's objects; 0 for -1.
fn alive_of(id) {
    let at = this.slot(id);
    if at < 0 { 0 } else { this.teams[at].members.len() }
}

// A new instance of the team `t` in the state `state`: 0 queued to build, 1 ready, 2 active, 3
// made by a merge's search and inactive, as `TeamFactory::findTeam` makes one; of `orders`, its
// work orders, each its unit type, the count it needs and has, the factory that trains its next
// one, -1 for none, and whether it is of the team's least, and made now. It holds no members, the
// hooks it still runs, the count of members its destruction counts from, its threshold, whether
// it idled at its last check, its own recruitability, `()` for its team's, its sequential
// scripts, its standing order, whether its build came first, and its tunnel guard's foe and when
// it gives the foe up.
fn new_team(t, state, orders, first) {
    let hooks = [];
    for h in 0..this.seen.ai.get("teams").at(t).get("hooks").len() {
        hooks.push(true);
    }
    this.team_id += 1;
    #{
        id: this.team_id, t: t, state: state, orders: orders, made: this.frame, members: [],
        created: false, cur: 0, threshold: -1, was_idle: false, hooks: hooks, recruitable: (),
        seq: [], standing: "", first: first, reinforce: -1, dead: false, nemesis: (), give_up: 0,
    }
}

// Each instance's members as the think began, the dead among them gone and those inside its
// player's containers kept, as a rider stays a member of its team; each unit made since the last
// think joins the queued team whose work order its factory trained it for, the nearest
// factory training its type, as `AIPlayer::onUnitProduced` matches the order; then each work
// order whose factory is gone, or whose queue no longer holds its type, trains again, as
// `WorkOrder::validateFactory`, the bot's order having been refused.
fn refresh_teams(ctx) {
    for at in 0..this.teams.len() {
        let kept = [];
        for member in this.teams[at].members {
            let key = `${member}`;
            if key in this.seen.units || key in this.seen.inside {
                kept.push(member);
                this.seen.team_of[`${member}`] = this.teams[at].id;
            }
        }
        this.teams[at].members = kept;
    }
    for unit in this.seen.fresh {
        let kind = unit.unit_type;
        let best = -1;
        let best_order = -1;
        let distance = 0;
        for at in 0..this.teams.len() {
            if this.teams[at].state != 0 {
                continue;
            }
            for o in 0..this.teams[at].orders.len() {
                let order = this.teams[at].orders[o];
                if order.kind != kind || order.factory < 0 || order.done >= order.need {
                    continue;
                }
                let factory = this.seen.units[`${order.factory}`];
                if factory == () {
                    continue;
                }
                let to = factory.position.distance_to(unit.position);
                if best < 0 || to < distance {
                    best = at;
                    best_order = o;
                    distance = to;
                }
            }
        }
        if best >= 0 {
            this.teams[best].orders[best_order].done += 1;
            this.teams[best].orders[best_order].factory = -1;
            this.join(unit.id, this.teams[best].id);
        }
    }
    let queued = #{};
    for at in 0..this.teams.len() {
        if this.teams[at].state != 0 {
            continue;
        }
        for o in 0..this.teams[at].orders.len() {
            let order = this.teams[at].orders[o];
            if order.factory < 0 {
                continue;
            }
            let factory = this.seen.units[`${order.factory}`];
            let key = `${order.factory}:${order.kind}`;
            let held = 0;
            if factory != () {
                for kind in factory.queue {
                    if kind == order.kind {
                        held += 1;
                    }
                }
            }
            let used = (queued[key] ?? 0) + 1;
            queued[key] = used;
            if used > held {
                this.teams[at].orders[o].factory = -1;
            }
        }
    }
}

// Moves the unit of the id `unit` into the instance `id`, from the instance that held it or the
// default team.
fn join(unit, id) {
    let key = `${unit}`;
    let from = this.slot(this.seen.team_of[key] ?? -1);
    if from >= 0 {
        let kept = [];
        for member in this.teams[from].members {
            if member != unit {
                kept.push(member);
            }
        }
        this.teams[from].members = kept;
    }
    let at = this.slot(id);
    if at >= 0 {
        this.teams[at].members.push(unit);
        this.seen.team_of[key] = id;
    } else {
        this.seen.team_of.remove(key);
    }
}

// Orders each living member of the instance `id` `directive`; nothing of none.
fn order_team(ctx, id, directive) {
    let units = this.units_of(id);
    if !units.is_empty() {
        ctx.order(units, directive);
        this.given = true;
    }
}

// Sets the standing order of the instance `id`, as a new order of the group replaces the last:
// "hunt", which its idle members take again each think, "tunnel", a guard of its player's tunnels,
// or "" for none.
fn team_order(ctx, id, standing) {
    let at = this.slot(id);
    if at >= 0 {
        this.teams[at].standing = standing;
    }
}

// Stops the instance `id`'s members, as `AIGroup::groupIdle`.
fn idle_team(ctx, id) {
    this.order_team(ctx, id, #{ orders: "stop" });
}

// The unit the map placed under the name `name`, the first of it, while the bot sees it living, as
// `getUnitNamed` finds it; `()` else, as what the bot does not see is false.
fn named_unit(ctx, name) {
    let placed = this.named[name];
    let eye = this.seen.eye;
    if placed == () || eye == () {
        return ();
    }
    for unit in ctx.find_visible(eye, placed.position, 1, "all") {
        if unit.id == placed.id {
            return unit;
        }
    }
    ()
}

// Orders the instance `id`'s infantry into the buildings its player may garrison that the bot
// sees, the nearest to its leader first, each to the room it has left, as
// `doTeamGarrisonNearestBuilding` fills each from the members in their order, passing over a member
// of no infantry or of `no_garrison`: a building of a garrison its player holds, or one of a
// neutral team, which holds none inside, as `canPlayerGarrison`; for a hacker leader, its player's
// internet centers.
fn garrison_nearest(ctx, id) {
    let units = this.units_of(id);
    if units.is_empty() {
        return;
    }
    let leader = units[0];
    let me = this.seen.me;
    let found = [];
    if leader.has_tag("money_hacker") {
        for building in ctx.find_visible(leader, leader.position, this.far, "allies:internet_center") {
            if building.owner == me {
                found.push(#{ unit: building, room: building.room });
            }
        }
    } else {
        for building in ctx.find_visible(leader, leader.position, this.far, "allies:structure") {
            if building.owner == me && building.unit_type in this.garrisons {
                found.push(#{ unit: building, room: building.room });
            }
        }
        // A neutral building holds no rider, as a garrison takes its riders' side, so its room is
        // its whole, which the bot reads off its type, as it sees no other player's riders.
        for building in ctx.find_visible(leader, leader.position, this.far, "neutrals:structure") {
            let room = this.garrisons[building.unit_type];
            if room != () {
                found.push(#{ unit: building, room: room });
            }
        }
    }
    let near = [];
    for building in found {
        let to = leader.position.distance_to(building.unit.position);
        near.push(#{ unit: building.unit, room: building.room, to: to });
    }
    this.team_order(ctx, id, "");
    let next = 0;
    for building in by_least(near, "to") {
        let room = building.room;
        let filled = 0;
        while room != () && filled < room {
            if next >= units.len() {
                return;
            }
            let unit = units[next];
            next += 1;
            if unit.has_tag("infantry") && !unit.has_tag("no_garrison") {
                let target = #{ id: building.unit.id };
                ctx.order([unit], #{ orders: #{ enter: #{ target: target } } });
                this.given = true;
                filled += 1;
            }
        }
    }
}

// Orders the instance `id`'s members into its transports, as `doLoadAllTransports` with the
// partition solver's fast solution: each member of `transport` a space of the room it has left, the
// rest each of the room it takes of the first space, the largest first, into the first space of
// room for it, the most room first; a tie keeps the members' order, and a member of no room stays.
fn load_transports(ctx, id) {
    let spaces = [];
    let riders = [];
    for unit in this.units_of(id) {
        if unit.has_tag("transport") {
            let room = unit.room;
            if room != () {
                spaces.push(#{ unit: unit, room: room });
            }
        } else {
            riders.push(unit);
        }
    }
    if spaces.is_empty() {
        return;
    }
    spaces = by_most(spaces, "room");
    let sized = [];
    for rider in riders {
        let size = spaces[0].unit.room_of(rider);
        if size != () {
            sized.push(#{ unit: rider, size: size });
        }
    }
    this.team_order(ctx, id, "");
    for rider in by_most(sized, "size") {
        for at in 0..spaces.len() {
            if rider.size <= spaces[at].room {
                spaces[at].room -= rider.size;
                let target = #{ id: spaces[at].unit.id };
                ctx.order([rider.unit], #{ orders: #{ enter: #{ target: target } } });
                this.given = true;
                break;
            }
        }
    }
}

// Orders the instance `id` to crew the unmanned unit of an enemy or a neutral team nearest its
// center that the bot sees, as `doTeamCaptureNearestUnownedFactionUnit` has the group enter it.
fn capture_nearest(ctx, id) {
    let units = this.units_of(id);
    if units.is_empty() {
        return;
    }
    let center = this.team_center(units);
    let best = ();
    let distance = 0;
    for unit in ctx.find_visible(units[0], center, this.far, "enemies:unmanned") {
        let to = center.distance_to(unit.position);
        if best == () || to < distance {
            best = unit;
            distance = to;
        }
    }
    if best != () {
        this.team_order(ctx, id, "");
        this.order_team(ctx, id, #{ orders: #{ "use": #{ target: #{ id: best.id } } } });
    }
}

// Orders each of its player's containers that holds a member of the instance `id` to let its
// riders out, once, as `doTeamExitAll` has each member exit what it rides.
fn exit_all(ctx, id) {
    let at = this.slot(id);
    if at < 0 {
        return;
    }
    let done = [];
    for member in this.teams[at].members {
        let container = this.seen.inside[`${member}`];
        if container != () && !done.contains(container.id) {
            done.push(container.id);
            ctx.order([container], #{ orders: "evacuate" });
            this.given = true;
        }
    }
}

// The living members of the team the name `name` names: its player's default team,
// `teamSkirmish<side>`, each of its units no instance holds, as `getTeamNamed` finds the default
// team that keeps every object no other team took; else the instance `team_named` names.
fn members_named(name) {
    if name != `teamSkirmish${this.seen.ai.get("side")}` {
        return this.units_of(this.team_named(name));
    }
    let units = [];
    for unit in this.seen.me.units {
        if !(`${unit.id}` in this.seen.team_of) {
            units.push(unit);
        }
    }
    units
}

// The action of the button `button` that the unit type `kind` made, as the data's `buttons`
// keeps each; `()` with none (09-zero-hour.md, A command button is its type's action).
fn button_action(button, kind) {
    let made = if button != () { this.seen.data.get("buttons").get(button) };
    if made != () { made.get(kind) }
}

// Has the first `percent` of `units` whose type made a no-target action of the button `button`
// that each may start do it, as `doTeamPartialUseCommandButton` takes the members it is valid to
// use on, its count rounded down as `(Int)(percentage / 100 * count)`, and as
// `groupDoCommandButton`, of every member, refuses a member whose `doCommandButton` cannot.
fn use_button(ctx, units, button, percent) {
    let valid = [];
    for unit in units {
        let action = this.button_action(button, unit.unit_type);
        if action != () && ctx.aim(action) == "none" && ctx.can_start(unit, action) {
            valid.push(#{ unit: unit, made: action });
        }
    }
    let count = (percent * valid.len() / 100).floor();
    for at in 0..valid.len() {
        if at >= count {
            break;
        }
        let slot = #{ slot: valid[at].made, target: "none" };
        ctx.order([valid[at].unit], #{ orders: #{ slot: slot } });
        this.given = true;
    }
}

// Has `units` do the button `button` at the unit of the type, or of a type of the object list,
// `what` nearest their center that the first of them whose type made an action of it sees, of an
// enemy or a neutral player, as `doTeamUseCommandButtonOnNearestObjectType`: each member whose type
// made its action, which aims at that unit, or at its point; nothing of none. The order's own test
// takes the target, as the original's filter takes a valid one (09-zero-hour.md, A command button
// is its type's action).
fn use_button_at(ctx, units, button, what) {
    let source = ();
    for unit in units {
        if this.button_action(button, unit.unit_type) != () {
            source = unit;
            break;
        }
    }
    if source == () || what == () {
        return;
    }
    let kinds = this.lists[what] ?? [what];
    let center = this.team_center(units);
    let best = ();
    let distance = 0;
    for unit in ctx.find_visible(source, center, this.far, "enemies") {
        let to = center.distance_to(unit.position);
        if kinds.contains(unit.unit_type) && (best == () || to < distance) {
            best = unit;
            distance = to;
        }
    }
    if best == () {
        return;
    }
    for unit in units {
        let action = this.button_action(button, unit.unit_type);
        let aim = if action != () { ctx.aim(action) };
        let target = if aim == "unit" {
            #{ id: best.id }
        } else if aim == "point" {
            #{ point: [best.position.x, best.position.z] }
        };
        if target != () {
            ctx.order([unit], #{ orders: #{ slot: #{ slot: action, target: target } } });
            this.given = true;
        }
    }
}

// Whether each of `units` whose type made an action of the button `button` may start it, as
// `evaluateSkirmishCommandButtonIsReady` asks each member of its power whether the power is
// ready; a cast at a unit is ready but for its target.
fn button_ready(ctx, units, button) {
    for unit in units {
        let action = this.button_action(button, unit.unit_type);
        if action != () && !ctx.can_start(unit, action) {
            return false;
        }
    }
    true
}

// Notes each power whose trigger the scripts test that a unit of the bot began, once as it
// begins, as `SpecialPowerModule::aboutToDoSpecialPower` tells the script engine, each test of a
// trigger taking one; the 64 latest are kept (09-zero-hour.md, A power triggers as its action
// begins).
fn note_triggers(ctx) {
    if this.trigger_of.is_empty() {
        return;
    }
    let begun = #{};
    for unit in this.seen.me.units {
        let action = ctx.begun(unit);
        if action != () && action in this.trigger_of {
            let key = `${unit.id}`;
            begun[key] = action;
            if this.begun[key] != action {
                this.triggered.push(this.trigger_of[action]);
            }
        }
    }
    this.begun = begun;
    while this.triggered.len() > 64 {
        this.triggered.remove(0);
    }
}

// The tables of `list` by their `key`, from the least, a tie in their order, as a stable sort.
fn by_least(list, key) {
    let sorted = [];
    for item in list {
        let at = sorted.len();
        while at > 0 && sorted[at - 1][key] > item[key] {
            at -= 1;
        }
        sorted.insert(at, item);
    }
    sorted
}

// The tables of `list` by their `key`, from the most, a tie in their order, as a stable sort.
fn by_most(list, key) {
    let sorted = [];
    for item in list {
        let at = sorted.len();
        while at > 0 && sorted[at - 1][key] < item[key] {
            at -= 1;
        }
        sorted.insert(at, item);
    }
    sorted
}

// The marker of the area the script's name `name` names, as
// `ScriptEngine::getQualifiedTriggerAreaByName`: `[Skirmish]MyInnerPerimeter` and its outer one
// the bot's start's, of its place from 1, `[Skirmish]EnemyInnerPerimeter` and its outer one its
// enemy's, and any other the area of that name; `()` for none.
fn area(ctx, name) {
    if name in this.seen.areas {
        return this.seen.areas[name];
    }
    let start = switch name {
        "[Skirmish]MyInnerPerimeter" => ["InnerPerimeter", this.seen.me],
        "[Skirmish]MyOuterPerimeter" => ["OuterPerimeter", this.seen.me],
        "[Skirmish]EnemyInnerPerimeter" => ["InnerPerimeter", this.seen.foe],
        "[Skirmish]EnemyOuterPerimeter" => ["OuterPerimeter", this.seen.foe],
        _ => (),
    };
    let qualified = name;
    if start != () {
        let place = if start[1] != () { start_place(ctx, start[1]) };
        qualified = if place == () { "" } else { `${start[0]}${place + 1}` };
    }
    let found = ();
    for marker in ctx.map.markers("area") {
        if marker.params.name == qualified {
            found = marker;
            break;
        }
    }
    this.seen.areas[name] = found;
    found
}

// Orders the instance `id` to guard the area `name`: each member keeps the area's center, as
// `groupGuardArea` guards its polygon.
fn guard_area(ctx, id, name) {
    let area = this.area(ctx, name);
    if id < 0 || area == () {
        return;
    }
    this.team_order(ctx, id, "");
    let at = [area.center.x, area.center.z];
    this.order_team(ctx, id, #{ orders: #{ guard: #{ at: at, targets: "all" } } });
}

// Sends `units` hunting, as `groupHunt`: by an attack-move at the nearest hostile the first sees
// within `hunt`, else at its enemy's start.
fn hunt_with(ctx, units) {
    if units.is_empty() {
        return;
    }
    let seen = ctx.nearest_visible(units[0], ctx.params.hunt, "hostiles");
    let target = if seen != () { seen.position } else if this.seen.foe != () {
        start_point(ctx, this.seen.foe)
    };
    if target != () {
        ctx.order(units, #{ orders: #{ attack_move: #{ to: [target.x, target.z] } } });
        this.given = true;
    }
}

// Sends each active team's idle members of a standing hunt hunting again, as the original's hunt
// goes on past each kill.
fn hunt(ctx) {
    for at in 0..this.teams.len() {
        if this.teams[at].dead || this.teams[at].standing != "hunt" {
            continue;
        }
        let idle = [];
        for unit in this.units_of(this.teams[at].id) {
            if ctx.is_idle(unit) {
                idle.push(unit);
            }
        }
        this.hunt_with(ctx, idle);
    }
}

// Whether a tech building of neither `player` nor its allies stands within `distance` past the
// radius of the area `area` round its center, as
// `evaluateSkirmishPlayerTechBuildingWithinDistancePerimeter` finds one of `KindOf =
// TECH_BUILDING`, center to center: each the map places, by the owner the bot sees it of, else by
// the team the map places it of. `PolygonTrigger::updateBounds` adds the area's least and most
// `y` where it means their difference, so its radius takes the center's distance north of the
// map's origin, `z` here, in place of half its height (09-zero-hour.md, A tech building near the
// base is the map's).
fn tech_near(ctx, player, area, distance) {
    let center = area.center;
    let half = (area.max.x - area.min.x) / 2;
    let reach = vector(0, 0, 0).distance_to(vector(half, 0, center.z)) + distance;
    let eye = this.seen.eye;
    for placed in this.tech_sites {
        if !center.is_within(placed.position, reach) {
            continue;
        }
        let seen = ();
        if eye != () {
            for unit in ctx.find_visible(eye, placed.position, 1, "all") {
                if unit.id == placed.id {
                    seen = unit;
                }
            }
        }
        let theirs = if seen != () {
            seen.owner == player || (eye != () && !eye.is_enemy_of(seen))
        } else {
            placed.team == player.team
        };
        if !theirs {
            return true;
        }
    }
    false
}

// Orders each member of the instance `id` to the object of the unit type or the object list
// `what` in the area `name` nearest its first member, as `doMoveTeamTowardsNearest`: of any owner,
// one the bot holds or sees, or one the map places and the bot does not see.
fn move_towards(ctx, id, what, name) {
    let area = this.area(ctx, name);
    let units = this.units_of(id);
    if what == () || area == () || units.is_empty() {
        return;
    }
    let kinds = if what in this.lists { this.lists[what] } else { [what] };
    let from = units[0].position;
    let best = ();
    let near = 0;
    let known = #{};
    let found = [];
    for kind in kinds {
        for unit in this.seen.own[kind] ?? [] {
            found.push(unit.position);
            known[`${unit.id}`] = true;
        }
    }
    let eye = this.seen.eye;
    if eye != () {
        let reach = area.center.distance_to(area.max);
        for unit in ctx.find_visible(eye, area.center, reach, "all") {
            if kinds.contains(unit.unit_type) && !(`${unit.id}` in known) {
                found.push(unit.position);
                known[`${unit.id}`] = true;
            }
        }
    }
    for placed in ctx.map.units {
        if kinds.contains(placed.unit_type) && !(`${placed.id}` in known) {
            found.push(placed.position);
        }
    }
    for at in found {
        let to = from.distance_to(at);
        if area.has_point(at) && (best == () || to < near) {
            best = at;
            near = to;
        }
    }
    if best == () {
        return;
    }
    this.team_order(ctx, id, "");
    for unit in units {
        ctx.order([unit], #{ orders: #{ move: #{ to: [best.x, best.z] } } });
    }
    this.given = true;
}

// Each tunnel guard's turn, as `AITNGuardMachine` runs each member's: while a foe is about, its
// riders leave by the tunnel nearest it and its members attack it, for at most twice the time a
// guard chases, its inner and its outer attack's; else each member outside a tunnel enters its
// nearest one. The foe is the one its members chase, else the one its player's tunnels share
// (09-zero-hour.md, A tunnel guard waits inside).
fn guard_tunnels(ctx) {
    let now = ctx.time_ms;
    let tunnels = [];
    for kind in this.tunnel_kinds.keys() {
        for unit in this.seen.own[kind] ?? [] {
            if unit.site_progress == () {
                tunnels.push(unit);
            }
        }
    }
    let foe = ();
    let looked = false;
    for at in 0..this.teams.len() {
        let team = this.teams[at];
        if team.dead || team.standing != "tunnel" {
            continue;
        }
        let out = this.units_of(team.id);
        let inside = [];
        for member in team.members {
            let host = this.seen.inside[`${member}`];
            if host != () && host.unit_type in this.tunnel_kinds {
                inside.push(member);
            }
        }
        let nemesis = ();
        if team.nemesis != () && now < team.give_up {
            let chased = this.foe_of_id(ctx, team.nemesis);
            for unit in out {
                if chased != () && unit.attack_target == chased {
                    nemesis = chased;
                }
            }
        }
        if nemesis == () {
            if !looked {
                foe = this.tunnel_foe_of(ctx, tunnels, out);
                looked = true;
            }
            nemesis = foe;
        }
        if nemesis == () {
            this.teams[at].nemesis = ();
            for unit in out {
                let to = this.nearest_of(tunnels, unit.position);
                if to != () && (ctx.is_idle(unit) || unit.attack_target != ()) {
                    ctx.order([unit], #{ orders: #{ enter: #{ target: #{ id: to.id } } } });
                    this.given = true;
                }
            }
            continue;
        }
        if team.nemesis != nemesis.id {
            this.teams[at].nemesis = nemesis.id;
            this.teams[at].give_up = now + 2 * ctx.data.get("values").get("guard_chase_ms");
        }
        let exit = this.nearest_of(tunnels, nemesis.position);
        for member in inside {
            if exit != () {
                ctx.order([exit], #{ orders: #{ exit: #{ rider: #{ id: member } } } });
                this.given = true;
            }
        }
        for unit in out {
            if unit.attack_target != nemesis {
                ctx.order([unit], #{ orders: #{ attack: #{ target: #{ id: nemesis.id } } } });
                this.given = true;
            }
        }
    }
}

// The foe the bot's `tunnels` share this think, as `lookForInnerTarget` takes it: the one they
// last took, while a tunnel or a guard of `out` attacks it, or it attacks a tunnel, within 4 s of
// its last attack on one, as `getCurNemesis` drops it; else the first a tunnel attacks, else the
// first that attacks one, which it then takes, as `updateNemesis` does; each a foe the bot sees,
// and `()` for none. The bot reads no unit's strikes, so a foe that attacks a tunnel stands for
// the last that struck it.
fn tunnel_foe_of(ctx, tunnels, out) {
    let now = ctx.time_ms;
    let taken = this.tunnel_foe;
    if taken != () && now - taken.ms > 4000 {
        taken = ();
    }
    let foes = this.foes(ctx);
    let seen = [];
    let struck = [];
    for tunnel in tunnels {
        let at = foes.index_of(tunnel.attack_target);
        if at >= 0 {
            seen.push(foes[at]);
        }
    }
    for unit in foes {
        if tunnels.contains(unit.attack_target) {
            struck.push(unit);
        }
    }
    let foe = ();
    let target = if taken != () { this.foe_of_id(ctx, taken.id) };
    if target != () {
        if seen.contains(target) || struck.contains(target) {
            foe = target;
        }
        for member in out {
            if member.attack_target == target {
                foe = target;
            }
        }
    }
    if foe == () {
        let first = seen + struck;
        if !first.is_empty() {
            foe = first[0];
        }
        if foe != () {
            taken = #{ id: foe.id, ms: now };
        }
    } else if struck.contains(foe) {
        taken.ms = now;
    }
    this.tunnel_foe = taken;
    foe
}

// The foes the bot sees, which the think finds once: a unit another's attack or its attackers
// name is read through them, as a unit the bot does not see is no more than its handle.
fn foes(ctx) {
    if this.seen.foes == () {
        let eye = this.seen.eye;
        this.seen.foes = if eye == () { [] } else {
            ctx.find_visible(eye, eye.position, this.far, "enemies")
        };
    }
    this.seen.foes
}

// The foe the bot sees of the id `id`; `()` for none.
fn foe_of_id(ctx, id) {
    for unit in this.foes(ctx) {
        if unit.id == id {
            return unit;
        }
    }
    ()
}

// The unit of `units` nearest `at`, the first of a tie; `()` for none.
fn nearest_of(units, at) {
    let best = ();
    let near = 0;
    for unit in units {
        let to = at.distance_to(unit.position);
        if best == () || to < near {
            best = unit;
            near = to;
        }
    }
    best
}

// Stops the instance `id`, and, to `disband`, gives its members to the default team, as
// `doTeamStop`, whose merge deletes the instance.
fn stop_team(ctx, id, disband) {
    let at = this.slot(id);
    if at < 0 {
        return;
    }
    this.team_order(ctx, id, "");
    this.idle_team(ctx, id);
    if disband {
        this.delete_team(id);
    }
}

// Deletes the instance `id`, its members to the default team and its sequential scripts gone.
fn delete_team(id) {
    let at = this.slot(id);
    if at < 0 {
        return;
    }
    for member in this.teams[at].members {
        this.seen.team_of.remove(`${member}`);
    }
    this.teams[at].members = [];
    this.teams[at].seq = [];
    this.teams[at].dead = true;
}

// Merges the team `from` names into the team `into` names, as `doMergeTeamIntoTeam`: `into` a
// named team's first instance, made inactive when it has none; the members of `from` join it,
// `from` is deleted, and `into` becomes active.
fn merge(ctx, from, into) {
    let source = this.team_named(from);
    let target = this.team_named(into);
    if target < 0 {
        let t = this.team_names.index_of(into);
        if t >= 0 {
            this.teams.push(this.new_team(t, 3, [], false));
            target = this.teams[this.teams.len() - 1].id;
        }
    }
    if source < 0 || target < 0 || source == target {
        return;
    }
    for member in this.teams[this.slot(source)].members {
        this.join(member, target);
    }
    this.delete_team(source);
    this.activate(target);
}

// Makes the instance `id` active, its creation's scripts to run, as `Team::setActive`.
fn activate(id) {
    let at = this.slot(id);
    if at >= 0 && this.teams[at].state != 2 {
        this.teams[at].state = 2;
        this.teams[at].created = true;
    }
}

// The waypoint nearest the instance `id`'s center on the approach path `label`, of its enemy's
// start's place from 1, as `getClosestWaypointOnPath` finds it, the import having written every
// label in lower case; `()` for none.
fn approach(ctx, id, label) {
    let units = this.units_of(id);
    let foe = this.seen.foe;
    let place = if foe != () { start_place(ctx, foe) };
    if units.is_empty() || place == () {
        return ();
    }
    this.way_on(ctx, `${label}${place + 1}`, team_center(units))
}

// The waypoint of the path label `path` nearest `from`, as `getClosestWaypointOnPath`; `()` with
// none.
fn way_on(ctx, path, from) {
    let best = ();
    let distance = 0;
    for marker in ctx.map.markers("waypoint") {
        let on = false;
        for held in marker.params["labels"] ?? [] {
            if held == path {
                on = true;
            }
        }
        if on {
            let to = marker.position.distance_to(from);
            if best == () || to < distance {
                best = marker;
                distance = to;
            }
        }
    }
    best
}

// The middle of `units`' positions on the ground plane.
fn team_center(units) {
    let x = num(0);
    let z = num(0);
    for unit in units {
        x += unit.position.x;
        z += unit.position.z;
    }
    vector(x / units.len(), 0, z / units.len())
}

// Orders the instance `id` along the waypoint path from `way`: to it, then on to a link of each
// waypoint, drawn among those that lead back to none it came from, as
// `AIFollowWaypointPathState` takes one, until a waypoint of no other link; at most 64 waypoints.
fn follow(ctx, id, way) {
    if this.seen.ways == () {
        this.seen.ways = #{};
        for marker in ctx.map.markers("waypoint") {
            this.seen.ways[marker.name] = marker;
        }
    }
    let to = [way.position.x, way.position.z];
    this.order_team(ctx, id, #{ orders: #{ move: #{ to: to } } });
    let prior = "";
    let at = way;
    for step in 1..64 {
        let links = [];
        for link in at.params["links"] ?? [] {
            if link != prior && link in this.seen.ways {
                links.push(link);
            }
        }
        if links.is_empty() {
            return;
        }
        prior = at.name;
        at = this.seen.ways[links[this.random(0, links.len() - 1)]];
        let to = [at.position.x, at.position.z];
        this.order_team(ctx, id, #{ orders: #{ waypoint: #{ to: to } } });
    }
}

// Runs the script or the subroutine group `name` for the instance `id`, as `runScript`: its
// calling team, of no condition team.
fn run_for(ctx, name, id) {
    if name == "" {
        return;
    }
    let calling = this.calling;
    let cond = this.cond;
    this.calling = id;
    this.cond = -1;
    this.call_subroutine(ctx, name);
    this.calling = calling;
    this.cond = cond;
}

// Runs the actions of `script` for the instance `id`, as `friend_executeAction`.
fn act_for(ctx, script, id) {
    let calling = this.calling;
    this.calling = id;
    this.act(ctx, script.get("actions"));
    this.calling = calling;
}

// The data of the memory's script `i`.
fn script_at(i) {
    let ai = this.seen.ai;
    let g = this.owner[i];
    if g < 0 {
        ai.get("scripts").at(i)
    } else {
        ai.get("groups").at(g).get("scripts").at(i - this.first[g])
    }
}

// Each active team's life, as `Team::updateState`: its creation's script once, which also counts
// the members its destruction counts from, `cur - cur × threshold` within 0 and `cur - 1`; its
// destruction's once its living members fall to that threshold; and its idle script once it idles
// on two checks in a row.
fn team_lives(ctx) {
    let teams = this.seen.ai.get("teams");
    for id in this.instances_of_all() {
        let at = this.slot(id);
        if at < 0 || this.teams[at].state != 2 {
            continue;
        }
        let team = teams.at(this.teams[at].t);
        if this.teams[at].created {
            this.teams[at].created = false;
            this.run_for(ctx, team.get("on_create"), id);
            at = this.slot(id);
            if at < 0 {
                continue;
            }
            if team.get("on_destroyed") != "" {
                let cur = this.alive_of(id);
                let threshold = (cur - cur * team.get("destroyed_threshold")).floor();
                if threshold > cur - 1 {
                    threshold = cur - 1;
                }
                if threshold < 0 {
                    threshold = 0;
                }
                this.teams[at].cur = cur;
                this.teams[at].threshold = threshold;
            }
        }
        let units = this.units_of(id);
        if team.get("on_destroyed") != "" {
            let prev = this.teams[at].cur;
            let alive = this.alive_of(id);
            this.teams[at].cur = alive;
            if alive != prev && alive <= this.teams[at].threshold {
                this.teams[at].threshold = -1;
                this.run_for(ctx, team.get("on_destroyed"), id);
                at = this.slot(id);
                if at < 0 {
                    continue;
                }
            }
        }
        if team.get("on_idle") != "" {
            let idle = true;
            for unit in units {
                if !ctx.is_idle(unit) {
                    idle = false;
                }
            }
            let was = this.teams[at].was_idle;
            this.teams[at].was_idle = idle;
            if !units.is_empty() && idle && was {
                this.run_for(ctx, team.get("on_idle"), id);
            }
        }
    }
}

// The ids of every instance, in their order.
fn instances_of_all() {
    let ids = [];
    for at in 0..this.teams.len() {
        if !this.teams[at].dead {
            ids.push(this.teams[at].id);
        }
    }
    ids
}

// Whether each living member of the instance `id` stood idle as the think began, as
// `AIGroup::isIdle`; true of none.
fn team_idle(ctx, id) {
    for unit in this.units_of(id) {
        if !ctx.is_idle(unit) {
            return false;
        }
    }
    true
}

// Each team's sequential scripts, as `evaluateAndProgressAllSequentialScripts`: while the team
// idles, the next action of its first script runs, and the next after it while the team still
// idles, which a team the action ordered does only at the next think; a wait that holds runs
// again at the next think, as `m_dontAdvanceInstruction` keeps it; a script past its last
// action ends, and the next queued begins. A team with no living member loses its scripts.
fn sequential(ctx) {
    for id in this.instances_of_all() {
        let at = this.slot(id);
        if at < 0 || this.teams[at].seq.is_empty() {
            continue;
        }
        if this.alive_of(id) == 0 {
            this.teams[at].seq = [];
            continue;
        }
        if !this.team_idle(ctx, id) {
            continue;
        }
        for spin in 0..16 {
            at = this.slot(id);
            if at < 0 || this.teams[at].seq.is_empty() {
                break;
            }
            let run = this.teams[at].seq[0];
            let actions = this.script_at(run.s).get("actions");
            let next = run.at + 1;
            if next >= actions.len() {
                this.teams[at].seq.remove(0);
                continue;
            }
            this.teams[at].seq[0].at = next;
            let calling = this.calling;
            let cond = this.cond;
            this.calling = -1;
            this.cond = id;
            this.given = false;
            this.waits = false;
            this.act_one(ctx, actions.at(next));
            this.calling = calling;
            this.cond = cond;
            if this.waits {
                this.waits = false;
                at = this.slot(id);
                if at >= 0 && !this.teams[at].seq.is_empty() {
                    this.teams[at].seq[0].at = next - 1;
                }
                break;
            }
            if this.given {
                break;
            }
        }
    }
}

// Each instance's hooks, as `Team::updateGenericScripts`: each whose conditions hold for the team
// runs its actions for it, and a one-shot hook then ends for it; conditions read as the original's
// do, of no level, activity or delay.
fn hooks(ctx) {
    let teams = this.seen.ai.get("teams");
    for id in this.instances_of_all() {
        let at = this.slot(id);
        if at < 0 {
            continue;
        }
        let names = teams.at(this.teams[at].t).get("hooks");
        for h in 0..names.len() {
            at = this.slot(id);
            if at < 0 || !this.teams[at].hooks[h] {
                continue;
            }
            let i = this.names.index_of(names.at(h));
            if i < 0 {
                this.teams[at].hooks[h] = false;
                continue;
            }
            let script = this.script_at(i);
            let calling = this.calling;
            this.calling = id;
            let holds = this.holds_script(ctx, script, i);
            this.calling = calling;
            if holds {
                if script.get("one_shot") {
                    this.teams[at].hooks[h] = false;
                }
                this.act_for(ctx, script, id);
            }
        }
    }
}

// The ready teams, as `AIPlayer::checkReadyTeams`: each starts once its members idle, any of them
// idling for a team whose production condition acts, or 60 s after its build began; a
// reinforcement gives its members to the team it reinforces, and another becomes active.
fn check_ready(ctx) {
    let teams = this.seen.ai.get("teams");
    for id in this.instances_of_all() {
        let at = this.slot(id);
        if at < 0 || this.teams[at].state != 1 {
            continue;
        }
        let units = this.units_of(id);
        let all_idle = true;
        let any_idle = false;
        for unit in units {
            if ctx.is_idle(unit) {
                any_idle = true;
            } else {
                all_idle = false;
            }
        }
        if any_idle && teams.at(this.teams[at].t).get("executes_actions_on_create") {
            all_idle = true;
        }
        if this.teams[at].made + 1800 < this.frame {
            all_idle = true;
        }
        if !all_idle {
            continue;
        }
        let target = this.teams[at].reinforce;
        if target >= 0 {
            for unit in units {
                this.join(unit.id, target);
            }
            this.delete_team(id);
        } else {
            this.activate(id);
            this.clear_team_flags();
        }
    }
}

// The queued teams, as `AIPlayer::checkQueuedTeams`: one past its build's time is ready when its
// least is built and none trains, and else gives its members to the default team; one all built is
// ready; and, while any member idles, a team whose production condition acts runs its actions.
fn check_queued(ctx) {
    let teams = this.seen.ai.get("teams");
    for id in this.instances_of_all() {
        let at = this.slot(id);
        if at < 0 || this.teams[at].state != 0 {
            continue;
        }
        let team = teams.at(this.teams[at].t);
        let idle_frames = team.get("initial_idle_frames");
        let least = true;
        let training = false;
        let all = true;
        for order in this.teams[at].orders {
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
        if idle_frames >= 1 && this.frame > this.teams[at].made + idle_frames {
            if !least {
                this.delete_team(id);
                this.clear_team_flags();
                continue;
            }
            if !training {
                this.teams[at].state = 1;
                continue;
            }
        }
        if all {
            this.teams[at].state = 1;
            continue;
        }
        if team.get("executes_actions_on_create") {
            let any_idle = false;
            for unit in this.units_of(id) {
                if ctx.is_idle(unit) {
                    any_idle = true;
                }
            }
            let i = this.names.index_of(team.get("production_condition"));
            if any_idle && i >= 0 {
                this.act_for(ctx, this.script_at(i), id);
            }
        }
    }
}

// Clears the flags the original's scripts raise while a team builds, as
// `ScriptEngine::clearTeamFlags` does by their names once a team starts or disbands.
fn clear_team_flags() {
    for flag in [
        "USA Team is Building", "USA Air Team Is Building", "USA Inf Team Is Building",
        "China Team is Building", "China Air Team Is Building", "China Inf Team Is Building",
        "GLA Team is Building", "GLA Inf Team is Building",
    ] {
        this.flags[flag] = false;
    }
}

// The pick of a team to build, as `AISkirmishPlayer::doTeamBuilding`: each 2 s, the queued teams'
// units are recruited or trained, and, once the bot is ready to build a team, one is picked; a
// pick readies the next after the team's seconds, shorter while poor and longer while wealthy, at
// most 3 s, as the skirmish AI cuts its timer to.
fn team_building(ctx) {
    if !this.team_ready && this.frame >= this.team_at {
        this.team_ready = true;
    }
    if this.frame < this.team_check {
        return;
    }
    this.team_check = this.frame + 60;
    this.queue_units(ctx);
    if !this.team_ready || !this.select_team(ctx) {
        return;
    }
    this.queue_units(ctx);
}

// Picks a team to build, as `AIPlayer::selectTeamToBuild`: of the teams it is a good idea to
// build, a team of auto-reinforcement above the highest priority among them is reinforced first;
// else one of those of the highest priority, drawn, is built; whether one was.
fn select_team(ctx) {
    let candidates = [];
    let high = ();
    for t in 0..this.team_names.len() {
        if this.good_idea(ctx, t) {
            candidates.push(t);
            if high == () || this.priority[t] > high {
                high = this.priority[t];
            }
        }
    }
    if this.reinforce(ctx, high ?? -99999) {
        return true;
    }
    if candidates.is_empty() {
        return false;
    }
    let best = [];
    for t in candidates {
        if this.priority[t] == high {
            best.push(t);
        }
    }
    this.build_team(ctx, best[this.random(0, best.len() - 1)], false);
    this.team_ready = false;
    let values = ctx.data.get("values");
    let frames = values.get("team_s") * 30;
    let money = this.seen.me.resource("money");
    if money < values.get("poor") {
        frames = frames / values.get("teams_poor_rate");
    } else if money > values.get("wealthy") {
        frames = frames / values.get("teams_wealthy_rate");
    }
    this.team_at = this.frame + frames.min(90).floor();
    true
}

// Whether to build the team `t` is a good idea, as `AISkirmishPlayer::isAGoodIdeaToBuildTeam`: its
// production condition holds, it has fewer instances than its most, none is queued, and it may be
// built with an idle factory.
fn good_idea(ctx, t) {
    if !this.production(ctx, t) {
        return false;
    }
    let team = this.seen.ai.get("teams").at(t);
    let held = this.instances_of(t);
    if held.len() >= team.get("most_instances") {
        return false;
    }
    for id in held {
        if this.teams[this.slot(id)].state == 0 {
            return false;
        }
    }
    this.possible(ctx, t, true) == "yes"
}

// Whether the production condition of the team `t` holds, as
// `TeamPrototype::evaluateProductionCondition`: false of no script or of one of another level; a
// script of a delay is evaluated once a delay, apart from its own runs, of no calling team.
fn production(ctx, t) {
    let i = this.names.index_of(this.seen.ai.get("teams").at(t).get("production_condition"));
    if i < 0 || this.runs[i] == 0 || this.frame < this.pc_next[t] {
        return false;
    }
    let script = this.script_at(i);
    let delay = script.get("delay_s");
    if delay > 0 {
        this.pc_next[t] = this.frame + delay * 30;
    }
    let calling = this.calling;
    let cond = this.cond;
    this.calling = -1;
    this.cond = -1;
    let holds = this.holds_script(ctx, script, i);
    this.calling = calling;
    this.cond = cond;
    holds
}

// Whether the team `t` may be built, as `AIPlayer::isPossibleToBuildTeam`: "yes"; "money" when the
// bot holds less than the share `team_resources_to_start` of the cost of its units, each type at
// the middle of its least and most; "no" when a type has no factory, or, to want `idle`, no
// factory of them idles. A factory is a building of the build list that may start the type's
// train, which the bot reads only with its cost paid.
fn possible(ctx, t, idle) {
    let any_idle = false;
    let cost = 0;
    let units = this.seen.ai.get("teams").at(t).get("units");
    for u in 0..units.len() {
        let kind = units.at(u).get("kind");
        let action = `train_${kind}`;
        let found = false;
        for factory in this.seen.base {
            if factory != () && ctx.can_start(factory, action) {
                found = true;
                if factory.queue.is_empty() && !this.seen.busy.contains(factory.id) {
                    any_idle = true;
                }
            }
        }
        if !found {
            return "no";
        }
        let both = units.at(u).get("least") + units.at(u).get("most");
        cost += (ctx.cost(action, "money") ?? 0) * both / 2;
    }
    let share = ctx.data.get("values").get("team_resources_to_start");
    if this.seen.money < (share * cost).floor() {
        return "money";
    }
    if any_idle || !idle { "yes" } else { "no" }
}

// Queues an instance of the team `t` to build, as `AIPlayer::buildSpecificAITeam`, `first` for a
// script's build, which goes before the queue and may train at a busy factory: nothing when a
// type has no factory; its work orders, the types' least required first; and, for a team whose
// production condition acts, its actions run for the new team.
fn build_team(ctx, t, first) {
    if this.possible(ctx, t, false) == "no" {
        return;
    }
    let units = this.seen.ai.get("teams").at(t).get("units");
    let orders = [];
    for u in 0..units.len() {
        let entry = units.at(u);
        orders.push(#{
            kind: entry.get("kind"), need: entry.get("least"), done: 0, factory: -1,
            required: true,
        });
    }
    for u in 0..units.len() {
        let entry = units.at(u);
        let count = entry.get("most") - entry.get("least");
        if count > 0 {
            orders.push(#{
                kind: entry.get("kind"), need: count, done: 0, factory: -1, required: false,
            });
        }
    }
    let team = this.new_team(t, 0, orders, first);
    if first {
        this.teams.insert(0, team);
    } else {
        this.teams.push(team);
    }
    let i = this.names.index_of(this.seen.ai.get("teams").at(t).get("production_condition"));
    if this.seen.ai.get("teams").at(t).get("executes_actions_on_create") && i >= 0 {
        this.act_for(ctx, this.script_at(i), team.id);
    }
}

// Recruits an instance of the team `t` within `radius` of the base, below 1 the whole map, as
// `AISkirmishPlayer::recruitSpecificAITeam`: up to its most of each type, ready at once; nothing
// with none recruited. The original gathers them at the team's home, which a skirmish team lacks,
// so the map's origin; the bot gathers them at its start, as `queueUnits` does a team of no home.
fn recruit_team(ctx, t, radius) {
    let reach = if radius < 1 { 99999 } else { radius };
    let team = this.new_team(t, 1, [], false);
    this.teams.push(team);
    let units = this.seen.ai.get("teams").at(t).get("units");
    let recruited = 0;
    for u in 0..units.len() {
        for n in 0..units.at(u).get("most") {
            let unit = this.recruit(t, units.at(u).get("kind"), reach);
            if unit == () {
                break;
            }
            this.join(unit.id, team.id);
            let home = this.seen.home;
            ctx.order([unit], #{ orders: #{ move: #{ to: [home.x, home.z] } } });
            recruited += 1;
        }
    }
    if recruited == 0 {
        this.delete_team(team.id);
    }
}

// A unit of the type `kind` for a team `t` to take, as `Team::tryToRecruit`, from the bot's start:
// of an active team of a lower priority that its team, or the instance itself, lets recruit, the
// default team always, and never a hole's rebuilder, which no order moves; the first of the
// default team whatever its distance, and else the nearest within `reach`; `()` for none.
fn recruit(t, kind, reach) {
    let home = this.seen.home;
    let mine = this.priority[t];
    let teams = this.seen.ai.get("teams");
    let found = ();
    let distance = reach;
    for unit in this.seen.own[kind] ?? [] {
        if unit.has_tag("rebuilder") {
            continue;
        }
        let id = this.seen.team_of[`${unit.id}`] ?? -1;
        let at = this.slot(id);
        let free = at < 0;
        let recruitable = free;
        if !free {
            let held = this.teams[at];
            if held.state != 2 || this.priority[held.t] >= mine {
                continue;
            }
            recruitable = held.recruitable ?? teams.at(held.t).get("recruitable");
        } else if this.seen.ai.get("default_priority") >= mine {
            continue;
        }
        if !recruitable {
            continue;
        }
        let to = unit.position.distance_to(home);
        if free && found == () {
            found = unit;
            distance = to;
        }
        if to > distance {
            continue;
        }
        distance = to;
        found = unit;
    }
    found
}

// Recruits or trains the units of each queued team's work orders, as `AIPlayer::queueUnits`: each
// order recruits while it waits, a recruit going to the bot's start, and else trains its next
// unit at a factory.
fn queue_units(ctx) {
    for id in this.instances_of_all() {
        let at = this.slot(id);
        if at < 0 || this.teams[at].state != 0 {
            continue;
        }
        let t = this.teams[at].t;
        for o in 0..this.teams[at].orders.len() {
            loop {
                let order = this.teams[at].orders[o];
                if order.factory >= 0 || order.done >= order.need {
                    break;
                }
                let reach = ctx.data.get("values").get("recruit_radius");
                let unit = this.recruit(t, order.kind, reach);
                if unit == () {
                    break;
                }
                this.teams[at].orders[o].done += 1;
                this.join(unit.id, id);
                let home = this.seen.home;
                ctx.order([unit], #{ orders: #{ move: #{ to: [home.x, home.z] } } });
            }
            let order = this.teams[at].orders[o];
            if order.factory < 0 && order.done < order.need {
                let factory = this.train(ctx, order.kind, this.teams[at].first);
                if factory != () {
                    this.teams[at].orders[o].factory = factory.id;
                }
            }
        }
    }
}

// Trains a unit of `kind` at a factory of the build list that may start it, as
// `AIPlayer::startTraining`: an idle one, else, `busy` allowed, a busy one; the factory, or `()`
// for none. The bot's money as the think began, less each train it ordered, pays it.
fn train(ctx, kind, busy) {
    let action = `train_${kind}`;
    let cost = ctx.cost(action, "money") ?? 0;
    if cost > this.seen.money {
        return ();
    }
    let pick = ();
    let busy_pick = ();
    for factory in this.seen.base {
        if factory == () || !ctx.can_start(factory, action) {
            continue;
        }
        if factory.queue.is_empty() && !this.seen.busy.contains(factory.id) {
            pick = factory;
            break;
        }
        if busy {
            busy_pick = factory;
        }
    }
    pick = pick ?? busy_pick;
    if pick != () {
        ctx.order([pick], #{ orders: #{ slot: #{ slot: action, target: "none" } } });
        this.seen.money -= cost;
        this.seen.busy.push(pick.id);
    }
    pick
}

// Reinforces a team, as `AIPlayer::selectTeamToReinforce`: of the teams that reinforce
// themselves, of a priority above `least` and none queued, the last instance with a living member
// that holds fewer of a type than its most, of a type an idle factory may train, is reinforced by
// one unit, recruited or trained; whether one was.
fn reinforce(ctx, least) {
    let teams = this.seen.ai.get("teams");
    let pick = -1;
    let kind = ();
    let high = least;
    for t in 0..this.team_names.len() {
        let team = teams.at(t);
        if !team.get("auto_reinforce") || this.priority[t] <= high {
            continue;
        }
        let held = this.instances_of(t);
        let busy = false;
        for id in held {
            if this.teams[this.slot(id)].state == 0 {
                busy = true;
            }
        }
        if busy {
            continue;
        }
        for id in held {
            let units = this.units_of(id);
            if units.is_empty() {
                continue;
            }
            let types = team.get("units");
            for u in 0..types.len() {
                let entry = types.at(u);
                if entry.get("most") < 1 {
                    continue;
                }
                let count = 0;
                for unit in units {
                    if unit.unit_type == entry.get("kind") {
                        count += 1;
                    }
                }
                if count < entry.get("most") && this.idle_factory(ctx, entry.get("kind")) {
                    pick = id;
                    kind = entry.get("kind");
                    high = this.priority[t];
                }
            }
        }
    }
    if pick < 0 {
        return false;
    }
    let t = this.teams[this.slot(pick)].t;
    let order = #{ kind: kind, need: 1, done: 0, factory: -1, required: true };
    let queued = this.new_team(t, 0, [order], false);
    queued.reinforce = pick;
    this.teams.insert(0, queued);
    let unit = this.recruit(t, kind, ctx.data.get("values").get("recruit_radius"));
    if unit != () {
        this.join(unit.id, queued.id);
        this.teams[0].orders[0].done = 1;
        ctx.order([unit], #{ orders: "stop" });
    } else {
        let factory = this.train(ctx, kind, false);
        if factory != () {
            this.teams[0].orders[0].factory = factory.id;
        }
    }
    true
}

// Whether a factory of the build list that idles may start the train of `kind`.
fn idle_factory(ctx, kind) {
    for factory in this.seen.base {
        if factory != () && factory.queue.is_empty() && !this.seen.busy.contains(factory.id)
            && ctx.can_start(factory, `train_${kind}`) {
            return true;
        }
    }
    false
}
