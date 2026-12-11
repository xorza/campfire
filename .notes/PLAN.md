# Plan

The open steps, in the order they are done, what the user plays to review, the mechanisms several slices share, and the foundations. The rules are in [AGENTS.md](../AGENTS.md#workflow); a decision goes to the design document of its slice or its system, never to this plan.

## To play

What the user plays to review a slice that ended without them, in the client; none is a step of the plan.

- **Power.** A player of Tournament Desert as America against the China builder bot builds a war factory, a supply center and two Patriot batteries on one power plant, sees the bar red, the batteries grey, still and silent and the minimap out, builds a second power plant and sees each come back; then as GLA trains a Rebel in 10 s ([Power](../docs/design/04-capabilities/production.md#power)).
- **Model meshes.** A player of Tournament Desert as America against a bot sees its base, its units, their team colors and their blended parts as before, and picks a unit and a building under the cursor.
- **Selection and camera.** A player of Tournament Desert as America against a bot makes, selects, adds to and views control groups, selects all, all aircraft and matching units, steps through its units and workers, takes the idle worker by its key and its button, selects the hero, views the command center and saves and recalls views, each by the original's keys.

## Steps

- [ ] **R1b. Orders**, as [its proposal](../docs/design/orders.md) ends it, in five batches:
  - [ ] **Batch 1: an attack's aim.** `actions`' attack target aims at an enemy, a forced unit or the ground, and `combat`'s choice, start, strike and turret, `orders`' chase and checks and the client's look read the aim; the orders gain `force_attack` and `attack_ground`. First, as each later batch's orders attack.
  - [ ] **Batch 2: waypoints, scatter and formation.** `orders` gains the waypoint path, scatter and the formation, `navigation` a walker's pace.
  - [ ] **Batch 3: guard.** `orders` gains the guard post, its scan and its chase.
  - [ ] **Batch 4: the client.** `client-files`' keys file gains the modifiers and the acts, its panel the guard; the client sends the new orders and draws the path.
  - [ ] **Batch 5: the import and the end.** The import writes the keys, `[guard]`, `[scatter]` and the guard buttons; the Zero Hour check plays the orders; the slice's decisions fold.
- [ ] **R2. Repair and heal**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R3. Weapon sets and bonuses**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R4. Crates and salvage**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R5. Stealth and detection**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R6. Line of sight and reveals**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R7. Crush and topple**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R8. Streams, fire and poison**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R9. Projectiles that can be shot**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R10. Capture, hack and sabotage**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R11. Demolitions and mines**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R12. Pilots, prone and deploy**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R13. Drones and slaves**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R14. Containers left**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R15. The remaining upgrades**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R16. Strikes from the air**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R17. Superweapons**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R18. The other powers**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R19. Bridges**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R20. Tech buildings and holes**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R21. The original's pathfinder**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R22. Locomotion and physics**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R23. Aircraft left**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R24. Teams and alliances**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R25. The shell and the lobby**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R26. The control bar and the HUD**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R27. Effects left**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R28. The world drawn**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R29. EVA and sound left**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R30. The skirmish AI**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R31. Map scripts**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R32. The campaign**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R33. Generals' Challenge**, as [the roadmap](ROADMAP.md) ends it.
- [ ] **R34. Saves and replays**, as [the roadmap](ROADMAP.md) ends it.

## Changed

- **Model meshes and Selection and camera: the ends.** Their decisions folded and their documents went with no run of the client: another program held the GPU's memory, so the client could not start; their checks stay in To play.

## Shared mechanisms

What several slices need and the engine lacks, found by reading the slices' *Takes* against the code on 11 December 2026. The first slice that needs one designs it for every slice listed, which its proposal names; the entry goes when it is built.

- **An order queue and standing orders.** A unit holds one order: no queue of orders, no order that stands and scans, as a guard, a patrol or a hold. R1b's waypoints and guard, R2's repair at a dock, R13's slaves that follow their master, R14's tunnels, R30's teams.
- **An attack at a point or at a unit of no enemy.** An attack's target is a living enemy unit. R1b's force-fire, R8's streams and fields at the ground, R11's charges and traps, R16's and R17's strikes, R18's aimed powers.
- **Objects a list creates.** No object of gameplay comes of a death, a detonation, a power or an upgrade (09-zero-hour.md, Wrecks; 09-zero-hour.md, A supply drop zone's crates are lost). R4's crates, R8's fields and fires, R11's mines, R12's ejected pilots, R16's to R18's powers, R20's holes, R27's deaths.
- **Units that touch.** Nothing happens as one unit runs over another but collision's parting. R4's crates picked up, R7's crush and squish, R11's mines.
- **Conditions as tags.** Of the original's object statuses and weapon set conditions only a few are tags: garrisoned, veteran, crate-upgraded, prone, stealthed, detected, hijacked and each kind of disabled are not. R3, R5, R10, R12, R15, R18.
- **Abilities of phases.** A unit's power that walks to its target, prepares, acts and packs, `SpecialAbilityUpdate`, has no counterpart. R10's captures and hacks, R11's charges, R18's powers.
- **Deliveries from the map's edge.** No unit enters from the map's edge to deliver and leave. R16's strikes, R18's drops, R20's supply drop.
- **Layers of the ground.** A walker walks one ground. R19's bridges, R21's pathfinder.

## Issue log

The open items of [the issue log](ISSUES.md), by the cause they share and not one by one: each batch is one commit, an item a step takes carries its tag, and an item no step takes waits in the log. A batch whose first step investigates or asks a decision writes its later steps again once that step ends.

## Foundations
