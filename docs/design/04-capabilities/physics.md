# Physics

- **Physics is each mover's integration.** The physics capability is no backend of its own: each capability that moves a body integrates its forces in fixed point as Zero Hour's `PhysicsBehavior` does a frame, a point mass whose mass cancels out of every force a locomotor applies, navigation's movers and flight and projectiles' steered flights each with its own state. Refused: Rapier in its enhanced-determinism mode, which promises the same floats on every platform but moves bodies by its own rigid-body and contact solver, not the original's point masses, and brings floating point into a sim held in fixed point everywhere else ([Rapier's determinism](https://rapier.rs/docs/user_guides/rust/determinism)); a crate of physics, as no two capabilities share a body's state.
- **Ragdolls and debris are presentation,** client-side alone.
- **Driven vehicles are predicted,** other bodies interpolated.
