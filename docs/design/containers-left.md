# Containers left

A slice's proposal, R14 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish sees:

- America's Avenger shoot aircraft down with the lasers of its turret;
- GLA's tunnel network take units in at one tunnel and let them out at another, heal them inside, and lose them all as its last tunnel falls;
- GLA's combat cycle take the weapon of its rider, and fall once its rider gets off;
- China's Internet Center earn money by the hackers inside it;
- a transport's riders fire at the target its player orders it to attack, and riders leave a container by its exit path.

The Overlord's and the Helix's bunkers and portable structures already convert (09-zero-hour.md, An Overlord's bunker opens by its upgrade's tag; 09-zero-hour.md, A portable structure is a part of its carrier): of the roadmap's *Overlords*, the Avenger's turret is what is left. The railed transport, a map's train, waits for the slice that runs maps' scripts; parachutes and combat drops wait for R16.

Its plan is `.notes/PLAN.md`'s R14. Its facts are [Zero Hour's containers left](../research/zero-hour-containers-left.md). When the slice ends, its lasting decisions fold into `04-capabilities/interaction.md` and `09-zero-hour.md`, and this document goes.

## Decisions

### The Avenger's turret

- **A payload's portable structure is a part of its carrier.** The import folds the portable structure an `OverlordContain` makes inside its carrier as its payload, as the Avenger's laser turret, into the carrier as it folds one an upgrade makes (09-zero-hour.md, A portable structure is a part of its carrier), armed always, as the payload comes with its carrier, its weapons in the carrier's slots past its own and its model at its bone. Refused: the turret as a unit of its own riding the Avenger, the original's, a container of a unit that fights, which the slice of portable structures refused already.

### The tunnel network

- **A container may share its riders with its player's others.** A container's `enter` of `network = true` shares its riders with every container of a network its player holds: a unit enters any of them while their riders together leave room, and leaves by the one ordered to let it out, as `TunnelTracker` holds a player's riders whatever tunnel they entered. Each rider stays in the `Riders` of the container it entered, the one place it is held, and the network is the player's network containers in stable-id order. Refused: a list of the player's own, a second place a rider is held, which every capability that reads a container's riders would have to read beside it.
- **A network's fallen container passes its riders on.** A network container that dies or leaves passes its riders to the first other network container of its player, and the last one takes them out of the match with no death, as `TunnelTracker::onTunnelDestroyed` destroys them; a sale of the last one lets them out, as `onSelling`, and one that changes player passes them to its old player's network, as a capture takes the tunnel out of its old player's tracker. An exit or an evacuation ordered to a network container first moves the riders it lets out into it from the container they ride in, so the exits keep one container's order.
- **A tunnel heals by its riders' modifier.** The import converts `TimeForFullHeal` to the container's rider modifier of regen, a share of `1000 / TimeForFullHeal` of the most life a second, as a transport's `HealthRegen%PerSec` converts (04-capabilities/stats.md, A rider regenerates), which heals a rider whole in the time; the network's riders heal once whatever the count of its containers, as TheSuperHackers' fix of the stacked heal.
- **The network's capacity is its containers'.** The import gives a tunnel's entry the capacity `MaxTunnelCapacity` of `GameData.ini`, 10, which the network counts whole.

### The combat cycle

- **A rider may change its container.** A container's `enter` of `changes = [{ unit, modifier }]` holds on its unit, each tick, the modifier of the change of its first rider's type, from the rider, as `RiderChangeContain` sets the conditions of the rider's template while it rides; it takes a rider of a change alone, in place of the one inside, as the original kicks its rider out. The import converts each `RiderN` to a change of the rider's type and a modifier that grants the tag of its `WEAPON_RIDERn`, which its weapon sets and its looks' `RIDERn` test. Refused: a filter of tags, where the original matches the rider's template; a tag the container gives itself, where a package's tags come to a unit by its modifiers alone.
- **An empty container may fall.** A container's `enter` of `scuttle_ms` gives its unit a timed death that long after its last rider left it alive, and takes no rider while it waits, as `RiderChangeContain` topples the bike `ScuttleDelay` after its rider got off and refuses one that is scuttled.
- **A container may hide as its rider does.** A type's stealth of `rider = true` takes, while one rides it, its first rider's delay, breaks and required tags, which the rider's tags pass, and shows while that rider has no stealth; empty, it hides by its own, as `UseRiderStealth` takes the rider as the stealth's owner and falls back to the container. The breaks are the container's doing and a step past its own speed, as the original tests its own firing and its own velocity against its own threshold. The first rider reaches vision by a contract of units that interaction writes after the tick's exits, as vision reads no container's riders.

### The Internet Center

- **A rider may work inside.** A container's `enter` of `work = [{ unit, action }]` has a rider of each type cast its action as it enters and run it inside, as `InternetHackContain` orders each rider to hack (`aiHackInternet`); the rider takes the units' `WorkingRider`, which the casts and the channels name beside the units in the world, as `FiringRider` lets a rider's attacks run, and interaction orders the work while nothing else is under way, as the entry's own cast ends after the effect that put the rider in. A rider that leaves ends its work at once, as the hacker packs nothing as it leaves a building (`HackInternetAIUpdate::getPackTime`). The import lists each hacker type its kinds let in with its own hack. Refused: `work = true` with the rider's first action of no target, a guess no rule holds.
- **A rider's work sees no script.** A work aims at nothing and runs no script, a rule of the load, as the scripts' view holds the units in the world alone; its effect lists run, which take their caster by id. Refused: the riders in the scripts' view, where every area search of a script would find the units inside a building.

### Attacks and exits

- **A container's attack is its riders'.** An attack a player or a bot orders a container whose riders fire goes, at the order's check, to each rider that fires, is the order's player's and whose weapon takes the target, and to the container only when it is armed itself, as `TransportAIUpdate` passes a player's attack to its passengers; `interaction` keeps the riders that fire in a part of the units contract, `FiringRiders`, which `orders` reads, as a capability asks another's work through a contract below both. Refused: an attack the container takes and hands on as it runs, which leaves an unarmed container an order it cannot serve and the riders one a tick late; a query of `interaction`'s riders from `orders`, which reads another capability's state.
- **A rider leaves by its container's exit path.** A container's exit paths are its type's, each a start and an end of its frame, taken in turn: its rider stands at the free cell nearest the path's start, faces as the container, and walks to its end, as `OpenContain::exitObjectViaDoor` puts it at `ExitStart`, or at `ExitStart01` on, cycled, for `NumberOfExitPaths` past 1, and walks it to `ExitEnd`; the import converts the bones as it converts a producer's, none for a garrison or a count of 0, and drops a model that lacks a numbered path. The walkers that share an end part as navigation parts any crowd at one goal, as Zero Hour's pathfinder moves each goal to a free cell (`adjustToPossibleDestination`). Refused: one path for every count, which the data's 21 transports of 3 and 6 of 5 contradict; a place of its own by the end for each rider, which `interaction` would compute where navigation parts the crowd, and under which the entry play's Red Guards lost their Helix (`.notes/ISSUES.md`).

## Losses

- **The Avenger's one aim.** The Avenger's lasers fire with its own aim, so it designates a ground target or fires at an aircraft, where the original's turret, a unit of its own, fires at an aircraft as the Avenger designates.
- **A payload on a wreck.** A carrier's wreck shows its payload's model, where the original's payload dies with its carrier.
- **A hack inside is no faster.** A hacker inside the Internet Center pays at its hack's own delay, where the original's pays at its `CashUpdateDelayFast`, as no stat scales a channel's ticks; the import's loss of the hacker's `HackInBuilding` says so.
- **A bike's own level.** A combat cycle and its rider keep their levels, where the original's bike takes its rider's and gives it its own as it leaves: a unit's level only rises, and its experience is progression's, which no capability lowers.
- **A bike falls as any death.** A scuttled bike stands until its timed death and dies of no kind, where the original's topples and dies `TOPPLED`, of its hulk.
- **A bike's rider's commands.** A combat cycle shows its own buttons whoever rides it, where the original's takes Jarmen Kell's command set while he rides.
- **A container's attack by a script.** The scripts' orders to a unit, as a bot's AI gives them one by one, pass no attack to the riders, where the original's AI attack reaches them as a player's does.
- **No door opens.** A rider leaves at once, where the original's container plays its door's animation for `DoorOpenTime` first.
- **A bike's gait.** A combat cycle of the Terrorist moves as one of any rider, where the original's takes `SET_SLUGGISH`.
