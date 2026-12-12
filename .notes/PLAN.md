# Plan

The open steps, in the order they are done, what the user plays to review, the mechanisms several slices share, and the foundations. The rules are in [AGENTS.md](../AGENTS.md#workflow); a decision goes to the design document of its slice or its system, never to this plan.

## To play

What the user plays to review a slice that ended without them, in the client; none is a step of the plan.

- **Power.** A player of Tournament Desert as America against the China builder bot builds a war factory, a supply center and two Patriot batteries on one power plant, sees the bar red, the batteries grey, still and silent and the minimap out, builds a second power plant and sees each come back; then as GLA trains a Rebel in 10 s ([Power](../docs/design/04-capabilities/production.md#power)).
- **Model meshes.** A player of Tournament Desert as America against a bot sees its base, its units, their team colors and their blended parts as before, and picks a unit and a building under the cursor.
- **Orders.** A player of Tournament Desert as America against a bot holds Alt and right-clicks three points for a Crusader, which walks them in turn as the path shows; Ctrl+right-clicks the ground for a Crusader, which shells it until stopped, and a friendly Ranger, which it kills; presses the Guard button and clicks a point, where the unit fights off a Rebel and walks back; presses X with two tanks selected, which step apart; and presses Ctrl+F with a Crusader and a Humvee, which then move together at the Crusader's pace ([Orders](../docs/design/04-capabilities/control.md#orders)).
- **Repair and heal.** A player of Tournament Desert as America against a bot shells its own barracks with a Crusader's attack on the ground, right-clicks the barracks with a dozer, which repairs it; right-clicks the war factory with a hurt Crusader, which drives to its repair bay's side and leaves whole in 5 s while a second waits beside it; sends a hurt Ranger into the barracks, which lets it out whole; stands a hurt Ranger by an ambulance; and sees a hurt building regenerate 3 s after its last hit ([Repair](../docs/design/04-capabilities/production.md#repair)).
- **Weapon sets and bonuses.** A player of Tournament Desert as China against a bot evacuates a Troop Crawler and sees its Red Guards fire half again as fast together than one walked off alone, and faster still once Nationalism is researched; as America researches the flash bang, selects a Ranger, presses its flash bang button, sees it throw flash bangs alone, and presses its machine gun button to fire its rifle again; as GLA switches a Scud Launcher between its warheads ([Zero Hour](../docs/design/09-zero-hour.md#decisions)).
- **Crates and salvage.** A player of Tournament Desert as GLA against America's bot kills an American vehicle with a Technical, sees a salvage crate where it died, drives over it and sees the Technical fire its cannon, then over a second and sees it fire its rockets; a Battle Bus's armor rises alike, a Rebel takes none, and once the Technical holds its rockets a crate pays 25 to 75 dollars or, a quarter of the time, a level ([Zero Hour](../docs/design/09-zero-hour.md#decisions)).
- **Stealth and detection.** A player of Tournament Desert from a base start as GLA against America sees its Jarmen Kell turn half seen, a checkerboard of his pixels, 2 s into the match, and walks him beside an American Ranger, which does not shoot him until a Sentry Drone comes near; researches camouflage and sees its Rebels hide while they hold fire; as China sees a Listening Outpost hide while still and show hidden GLA units within 300 m ([Hidden units](../docs/design/04-capabilities/vision.md#hidden-units)).
- **Line of sight and reveals.** A player of Tournament Desert as America orders a Crusader at a GLA unit behind a ridge and sees it drive on until the ground no longer stands between them before it fires; sees the shroud lift round each unit by whole 40 m cells; as GLA, researches the Radar Van's scan and casts it, and as America casts the Spy Satellite from its command center, each lifting the shroud of its area for about 8 s and 11 s and showing a hidden unit there ([A blocked target is out of reach](../docs/design/04-capabilities/combat.md#weapons); [A ping is a scan](../docs/design/09-zero-hour.md#the-importer)).
- **Crush and topple.** A player of Eastern Everglades as America from a base start drives a Crusader through GLA's Rebels and sees it drive over them and kill them; drives it into a palm and sees the palm fall away from it, bounce, lie and sink; and sees a destroyed building sink and a civilian tower collapse, shuddering, into the ground ([Crush and topple](../docs/design/04-capabilities/navigation.md#crush-and-topple)).
- **Streams, fire and poison.** A player of Tournament Desert as GLA against America's bot orders a Toxin Tractor at a Ranger and sees its green stream, the Ranger poisoned and dying after the stream stops, and a stream at a garrisoned building kill the soldiers inside; learns the Scud Launcher, switches one to its toxin warhead and sees the field it leaves hurt what stands in it for 30 s; as China sees a Dragon Tank's flame set a vehicle aflame, burning for 5 s ([Zero Hour](../docs/design/09-zero-hour.md#the-importer); [Weapons](../docs/design/04-capabilities/combat.md#weapons)).
- **Projectiles that can be shot.** A player of Tournament Desert as America against China's bot stands an Avenger beside a Crusader and sees its lasers' beams shoot down a Tank Hunter's missiles, then a Paladin do the same; sees the Avenger's designator mark a tank, at which its other units fire half again as fast; sees a Patriot battery call its neighbours to fire at what it fires at; researches countermeasures and sees a Comanche throw flares that draw a Stinger's missiles off; and sees a missile coast from its launcher before it ignites ([Projectiles](../docs/design/04-capabilities/actions.md#deliveries); [Weapons](../docs/design/04-capabilities/combat.md#weapons)).
- **Selection and camera.** A player of Tournament Desert as America against a bot makes, selects, adds to and views control groups, selects all, all aircraft and matching units, steps through its units and workers, takes the idle worker by its key and its button, selects the hero, views the command center and saves and recalls views, each by the original's keys.
- **Capture, hack and sabotage.** A player of Tournament Desert as America from a base start against China researches the capture at its barracks and orders a Ranger at a free oil derrick, which takes it after 23 s beside it; orders a Missile Defender's laser lock at a Chinese tank and sees it fire its laser-guided missiles until the tank dies; as China, orders the Black Lotus to steal from an American supply center, to hack a vehicle and to capture a building, and the Hacker to disable one; as GLA, walks the Saboteur into a power plant and sees its player's power cut, orders the stealth general's Hijacker at a Crusader, which turns GLA's as he goes, and Jarmen Kell's pilot shot at a vehicle, which stands neutral until a Rebel walks into it.

## Steps

- [ ] **R11. Demolitions and mines**, as [its proposal](../docs/design/demolitions-and-mines.md) ends it, in 9 batches:
  - [ ] **Batch 4: charges.** A spawn's `stick`, the stuck unit's pass and its host's death; Burton's timed and remote charges, the detonate button and the Tank Hunter's TNT. Units, actions and the import.
  - [ ] **Batch 5: booby traps.** A trap's trigger by its host's entry, capture, charge and death; the Rebel's booby trap. Interaction and the import.
  - [ ] **Batch 6: demo traps.** A defense that spends its unit and the trap's modes. Combat and the import.
  - [ ] **Batch 7: mines.** A type's `mine`, its life as its mines, its regeneration and drain, a detection of mines alone and a dozer's clearing; `GenerateMinefieldBehavior` at an upgrade and a death. Interaction, vision and the import.
  - [ ] **Batch 8: the disguise.** A disguise's hiding and its look to the others; the Bomb Truck's disguise. Vision, the client and the import.
  - [ ] **Batch 9: the end.** The Zero Hour check plays a death weapon, a Terrorist, a charge and a mine; the slice's decisions fold.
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

- **R11 Batch 3: car bombs.** The car bomb is the Terrorist's cast, as the hijack is, not a use of the vehicle's: a type holds one use, which the crew takes on every vehicle, and the game gives the car bomb as the Terrorist's `CONVERT_TO_CARBOMB` button; the capture effect of the import takes an optional team and modifier, which the pilot's shot and the car bomb share.
- **R11 Batch 2: suicide.** A suicide is an amount the data names, dealt through its unit's armor, not a kill past any life, as the game's `attemptDamage` passes armor and `Num` holds no infinite damage; an attack of no splash that spends its unit strikes no target, as the game's weapon of no radius returns; a suicide converts with a period of one frame, as its unit fires it once, which takes the Terrorist's and the car bombs' delay of 0 off the drops; and a suicide's radius about its target stays a drop.
- **R11 Batch 1: death kinds and death weapons.** A death weapon's `FireOCL` converts too, as its death action's spawns of the fields it leaves, as R8 left it to this slice; a death weapon fires once, so it needs no delay and its `SUICIDE` changes nothing; a structure's death weapon tests that it is no site, as `onDie` skips a building under construction; and the crates' death actions now follow the death weapons' where they replaced them. Action ids are named before the actions load, so an effect list names an action of its package.
- **R10 Batch 7: the end.** The capture play's Ranger takes the free oil derrick nearest America's start, not China's barracks, whose base would kill it in its 23 s windup; the Black Lotus's steal plays from America's standard start, whose dozer builds the power plant and the supply center she robs, as a base start's defenses kill her before she reaches it; and the Hijacker is the stealth general's, as only that general's base trains one. The slice ended with no run of the client: another program held the GPU's memory, so the client could not start.
- **R10 Batch 4: hijack and pilot.** Split in two, the hijack and the pilot, as the pilot needed a capture of a named team, a use its object's tags open and a right click that uses by any selected unit. Kell's pilot rifle is a cast of its weapon's numbers, not an attack whose `on_hit` unmans, as no order fires one slot's weapon once; the other `FIRE_WEAPON` buttons drop.
- **R9 Batch 9: the end.** The shield play found that the books of the types' stats, pools, armors and deaths read the standing types alone, so no projectile of the import had life in a match and no defense fired; they read every type now. The play's target is a Crusader, not a medic, which drives off to heal, and the Paladin's laser downs every missile of the volley, not one of two, as it fires once a second, as the hunter does.
- **R9 Batch 8: decoys.** The decoys are the projectiles' section, not combat's, as only the projectiles write a projectile; they reload after a time of their own as well as at home, which the Comanche's `ReloadTime` needs; a jet's refill at its place is a server system of the airfields, as decoys are the server's alone and the sortie's step is predicted.

- **R8 Batch 2: damage over time.** A modifier's interval casts an action of the `interval` kind in place of a list of its own, as the actions already hold every list; poison needs no response, so combat's `responses` moved to the fire batch, the one that needs a limit.
- **R8 Batch 3: splash and pulses.** The splash of an attack of no projectile went first, a commit of its own, as it alone touches the weapons units wield; the pulses stay the batch.
- **R8 Batch 4: objects a weapon leaves.** Only an attack of a projectile takes `on_end`, as Zero Hour's `FireOCL` creates its objects at the attacker as it fires, a death weapon's or a power's, so it waits for R11's `FireWeaponWhenDeadBehavior` and drops meanwhile; the spare of the airborne is a splash's filter of tags, not a flag; a projectile's `SUICIDE`, which kills the detonating projectile alone, converts, so the Nuke Cannon's field comes too.
- **R8 Batch 5: fire.** A response answers no unit that holds one of its modifiers, in place of a tag filter `when`, which reads a modifier's tags only at the stats' refresh; the trees' spread and touch wait for a `HighlanderBody`'s life and the fire wall for a `FIRE_WEAPON` button and a `LIKE_EXISTING` disposition, which the issue log holds, as no slice of the plan takes them.
- **R9 Batch 5: a missile's flight.** A steer falls as its fuel runs out alone, not as its target is lost, as Zero Hour's `airborneTargetGone` destroys a missile with no detonation and no fall; the fall's gravity is the steer's `fall_gravity`, as the engine holds no match's gravity; the coast is inert, as the original's missile is armed at its ignition.
- **R9 Batch 7: assists.** A type's assist names no weapon: it holds a modifier while it assists, the lock tag of its slot as a switch's, so the choice of weapon stays the tags'. Of the 34 weapons dropped as `Locked`, 3 were assists, not 29: the import keeps the Patriot's, and the laser and superweapon generals' still drop, by their scatter and their detonation's objects, so their batteries lose their assist; the other 31 are fired by buttons, a later slice's.
- **R9 Batch 6: designation.** A unit's target gains are set by a server system after the strike, from the strike's list of units that fired, now with their targets, as a predicting client's strike may read no server part; the streak's and the gains' grants go through one trait of a part that decides a hold, `PartHold`, in one order.
- **Model meshes and Selection and camera: the ends.** Their decisions folded and their documents went with no run of the client: another program held the GPU's memory, so the client could not start; their checks stay in To play.

## Shared mechanisms

What several slices need and the engine lacks, found by reading the slices' *Takes* against the code on 11 December 2026. The first slice that needs one designs it for every slice listed, which its proposal names; the entry goes when it is built.

- **Objects a list creates.** A death's actions and a weapon's end list what they leave (04-capabilities/combat.md, A death runs its type's death actions; 04-capabilities/combat.md, A weapon's end may run a list), but no object of gameplay comes of a power or an upgrade (09-zero-hour.md, Wrecks; 09-zero-hour.md, A supply drop zone's crates are lost). R11's mines, R12's ejected pilots, R16's to R18's powers, R20's holes, R27's deaths.
- **Conditions as tags.** Of the original's object statuses and weapon set conditions only a few are tags: garrisoned, prone, detected, hijacked and each kind of disabled are not. R3, R10, R12, R15, R18.
- **Deliveries from the map's edge.** No unit enters from the map's edge to deliver and leave. R16's strikes, R18's drops, R20's supply drop.
- **Layers of the ground.** A walker walks one ground. R19's bridges, R21's pathfinder.

## Issue log

The open items of [the issue log](ISSUES.md), by the cause they share and not one by one: each batch is one commit, an item a step takes carries its tag, and an item no step takes waits in the log. A batch whose first step investigates or asks a decision writes its later steps again once that step ends.

## Foundations
