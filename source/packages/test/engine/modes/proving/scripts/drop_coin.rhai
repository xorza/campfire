// A creep's death action acts as the creep, dead, at the tower that killed it.
fn on_resolve(ctx, caster, target) {
    if caster.is_alive || !caster.has_tag("creep") || !target.has_tag("tower") {
        throw "a death action acts as its dead unit, at its killer";
    }
}
