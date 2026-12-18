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

// One think of the skirmish AI `ai`, whose state its memory keeps (skirmish-ai.md, A bot keeps a
// memory between thinks): what it holds as the think began, its enemy, its scripts as
// `ScriptEngine::update` runs a player's each frame, its gatherers, and then its build list as
// `AISkirmishPlayer::processBaseBuilding` builds it, whose order of a gatherer comes last and so
// holds. Times count the original's logic frames, 30 a second, so its frames and seconds read as
// its own.
fn skirmish(ctx, me, faction, home, ai) {
    if !("level" in this) {
        this.begin(ctx, ai);
    }
    this.frame = ctx.time_ms * 3 / 100;
    this.seen = #{ ai: ai, me: me, foe: (), own: #{}, own_n: #{}, foe_n: (), base: [] };
    for unit in me.units {
        let kind = unit.unit_type;
        if kind in this.seen.own {
            this.seen.own[kind].push(unit);
            this.seen.own_n[kind] += 1;
        } else {
            this.seen.own[kind] = [unit];
            this.seen.own_n[kind] = 1;
        }
    }
    this.acquire_enemy(ctx, me, home);
    this.match_base(ctx, home, ai.get("build_list"));
    this.run_scripts(ctx, ai.get("scripts"), 0);
    let groups = ai.get("groups");
    for g in 0..groups.len() {
        if this.groups[g] && !this.group_sub[g] {
            this.run_scripts(ctx, groups.at(g).get("scripts"), this.first[g]);
        }
    }
    gather(ctx, faction, ai.get("gatherers").at(this.level));
    this.build_base(ctx, me, faction, home, ai.get("build_list"));
    this.seen = ();
}

// The memory of the AI `ai` at the level `level`, from 0, easy, to 2, hard: each script's name,
// whether it is active, whether it runs, 1 in the loop, 2 as a subroutine, 0 not at the level, the
// frame it may run again, and its group, -1 for none; each group's name, whether it is active and a
// subroutine, and its first script; the flags, counters, timers and object lists the scripts set;
// each build list entry's state; its enemy; its random draws' seed; and its subroutines' depth.
// The scripts lie flat, the top ones first, as `findScript` and `findGroup` find the first of a
// name.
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
    let top = ai.get("scripts");
    for at in 0..top.len() {
        let script = top.at(at);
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
            names.push(script.get("name"));
            active.push(script.get("active"));
            runs.push(script_runs(script, level));
            next.push(0);
            owner.push(g);
        }
    }
    let base = [];
    let list = ai.get("build_list");
    for at in 0..list.len() {
        let builds = list.at(at).get("builds");
        base.push(#{
            held: false, lost: -1, ordered: -1, priority: false, builds: builds, progress: -1,
        });
    }
    this += #{
        level: level, names: names, active: active, runs: runs, next: next, owner: owner,
        group_names: group_names, groups: groups, group_sub: group_sub, first: first,
        flags: #{}, counters: #{}, timers: #{}, lists: #{}, base: base,
        enemy: (), enemy_at: 0, seed: (ctx.player.player_slot + 1) * 2654435761 % 4294967296,
        depth: 0, frame: 0, build_at: 0, seen: (),
    };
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
// delay waits it before it runs again; when its conditions hold, its actions run and a one-shot
// script ends, and else its false actions run, and a one-shot script of any ends.
fn execute(ctx, script, i) {
    let delay = script.get("delay_s");
    if delay > 0 {
        this.next[i] = this.frame + delay * 30;
    }
    if this.holds_any(ctx, script.get("conditions")) {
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

// Whether `conditions` hold: any of its lists of which each condition holds, an empty list none, as
// `evaluateConditions` passes over an empty one.
fn holds_any(ctx, conditions) {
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
// first number the condition names, as `PLAYER_HAS_CREDITS` puts the credits first.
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

// The value of the counter `name`: a timer's frames left, which stop at -1 as `ScriptEngine::update`
// counts one down, else the counter's, 0 before a script sets it.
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

// Runs each of `actions`, as `ScriptActions` runs its kind; nothing of a kind the bot does not
// run. The music, and the base's and the units' construction, which a skirmish player holds from
// its start, do nothing.
fn act(ctx, actions) {
    for at in 0..actions.len() {
        let action = actions.at(at);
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
            "ai_player_build_upgrade" => this.build_upgrade(ctx, p.at(0), p.text_at(1)),
            "no_op" | "music_set_track" | "player_enable_base_construction"
                | "player_enable_unit_construction" => (),
            _ => (),
        }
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
    let list = this.seen.ai.get("build_list");
    for at in 0..list.len() {
        let state = this.base[at];
        if list.at(at).get("kind") == kind && !state.held && state.ordered < 0 && !state.priority {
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

// The building of each entry of the build list `list`, as the think began: each takes the nearest
// building of its unit type no entry before it took, within the place search's reach of its spot,
// as a build's place is the nearest round it. An entry whose building fell is lost at the frame,
// as `processBaseBuilding` stamps one.
fn match_base(ctx, home, list) {
    let reach = ctx.params.place_gap * ctx.params.place_steps;
    let taken = [];
    for at in 0..list.len() {
        let entry = list.at(at);
        let spot = spot_of(home, entry);
        let best = ();
        let distance = 0;
        for unit in this.seen.own[entry.get("kind")] ?? [] {
            let to = unit.position.distance_to(spot);
            if to <= reach && !taken.contains(unit) && (best == () || to < distance) {
                best = unit;
                distance = to;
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
    let offset = entry.get("offset");
    vector(home.x + offset.at(0), home.y, home.z + offset.at(1))
}

// Orders a builder to build an entry of the build list `list` each 2 s, as `processBaseBuilding`
// picks one: the first marked to build first; else, while the player is short of power and no
// power plant of the list is under way, its first power plant; else its first entry built
// automatically that a builder may start and that has builds left. An entry built, ordered within
// 30 s, or lost within the rebuild delay is passed over; the order takes one of its builds. Before
// all, a site that made no progress since the last pass gets a builder, as the original gives a
// site whose dozer is gone another.
fn build_base(ctx, me, faction, home, list) {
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
    let pick = -1;
    let priority = false;
    let power = -1;
    let power_site = false;
    let stalled = -1;
    for at in 0..list.len() {
        let entry = list.at(at);
        let kind = entry.get("kind");
        let state = this.base[at];
        let unit = this.seen.base[at];
        if unit != () {
            let progress = unit.site_progress;
            if progress != () {
                power_site = power_site || plants.contains(kind);
                if stalled < 0 && progress == state.progress {
                    stalled = at;
                }
            }
            this.base[at].progress = progress ?? -1;
            continue;
        }
        if state.ordered >= 0 && this.frame < state.ordered + 900 {
            continue;
        }
        if state.lost >= 0 && this.frame < state.lost + delay {
            continue;
        }
        if state.priority && !priority {
            pick = at;
            priority = true;
        }
        if power < 0 && plants.contains(kind) && (short || entry.get("automatic")) {
            power = at;
        }
        if !entry.get("automatic") || pick >= 0 || state.builds != () && state.builds <= 0 {
            continue;
        }
        let action = `build_${kind}`;
        if builder(ctx, builders, gatherers, action, spot_of(home, entry)) != () {
            pick = at;
        }
    }
    if stalled >= 0 {
        let site = this.seen.base[stalled];
        let action = `build_${list.at(stalled).get("kind")}`;
        let unit = builder(ctx, builders, gatherers, action, site.position);
        if unit != () {
            // The site the order takes is the builder's nearest of its build's kind.
            ctx.order([unit], #{ orders: #{ build: #{ slot: action, target: #{ site: "allies" } } } });
        }
        return;
    }
    if power >= 0 && !power_site && (pick < 0 || list.at(power).get("kind") != list.at(pick).get("kind")) {
        pick = power;
    }
    if pick < 0 {
        return;
    }
    let entry = list.at(pick);
    let action = `build_${entry.get("kind")}`;
    let spot = spot_of(home, entry);
    let unit = builder(ctx, builders, gatherers, action, spot);
    if unit == () {
        return;
    }
    let near = #{ near: [spot.x, spot.z], gap: ctx.params.place_gap, steps: ctx.params.place_steps };
    let target = #{ point: #{ at: near, angle: entry.get("degrees") } };
    ctx.order([unit], #{ orders: #{ build: #{ slot: action, target: target } } });
    this.base[pick].ordered = this.frame;
    if this.base[pick].builds != () {
        this.base[pick].builds -= 1;
    }
}

// The builder of `builders` to start `action` at `spot`, as `AIPlayer::findDozer` takes one: the
// nearest idle one that may start it, else one that gathers and may, as a GLA worker; `()` with
// none.
fn builder(ctx, builders, gatherers, action, spot) {
    let best = ();
    let distance = 0;
    for unit in builders {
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
        if gatherers.contains(unit.unit_type) && ctx.can_start(unit, action) {
            return unit;
        }
    }
    ()
}
