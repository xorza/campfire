// Player 0's walkers spawn at the map's markers, in the order the map lists them.
fn on_match_start(ctx) {
    let player = ctx.players[0];
    for marker in ctx.map.markers("walker") {
        ctx.spawn_unit("walker", player.team, marker.position, player);
    }
}
