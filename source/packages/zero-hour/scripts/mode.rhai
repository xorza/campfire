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
