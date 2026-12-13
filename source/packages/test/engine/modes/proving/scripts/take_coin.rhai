// A unit of a player takes a coin it touches: a hero gains a level more, so two from the coin.
fn on_resolve(ctx, caster, target) {
    if caster.owner == () || !target.has_tag("coin") {
        throw "a pickup's action acts as its taker, a player's unit, at its pickup";
    }
    if caster.is_avatar {
        ctx.add_levels(caster, "level", 1);
    }
}
