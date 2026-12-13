# Zero Hour's containers left

What the released source of Zero Hour (GeneralsX, `GeneralsMD/Code/GameEngine`) and its INI data (`INIZH.big`) say about the containers the import does not convert yet: the tunnel network, the Avenger's turret, the combat cycle's rider, the Internet Center, the transports' attacks, the rider's stealth and the exit paths. Read on 2026-12-13.

## The tunnel network

- **One list a player.** `TunnelContain` keeps no riders of its own: each of its calls goes to its controlling player's `TunnelTracker`, whose list holds every rider of every tunnel the player holds, so a rider that entered one tunnel leaves by any (`TunnelContain::addToContainList`, `getContainedItemsList`).
- **Its capacity is the game's.** `TunnelTracker::getContainMax` is `GameData.ini`'s `MaxTunnelCapacity`, 10, "how many can be in a player's tunnel network", whatever the tunnel; `isValidContainerFor` refuses an aircraft and a full network, nothing else.
- **A tunnel counts once built.** `TunnelContain::onObjectCreated` registers the tunnel with its player's tracker, `onDie`, `onDelete` and a sale take it out, and a capture moves it from the old owner's tracker to the new one's.
- **The last tunnel takes its riders with it.** `TunnelTracker::onTunnelDestroyed` destroys every rider, with no death, once the player holds no tunnel; otherwise the riders that entered the fallen tunnel count as contained by the first tunnel left, and stay in the network. A sale of the last tunnel lets the riders out at once (`TunnelContain::onSelling`).
- **A rider heals inside.** Each frame each rider heals `1 / TimeForFullHeal` of its most life, its whole life once it has been inside `TimeForFullHeal`, 5000 ms on every tunnel network of the data; with TheSuperHackers' fix the time is the least of the player's tunnels', once a frame, where the retail game heals once a frame for each tunnel (`TunnelTracker::healObjects`, `PRESERVE_TUNNEL_HEAL_STACKING`).
- **A rider leaves at the tunnel it is ordered out of,** at a point drawn between the tunnel's bounding radius and half again round it (`TunnelContain::scatterToNearbyPosition`); a rider inside is `DISABLED_HELD`.
- **The tunnel's defenders.** `GLATunnelNetwork` and its generals' copies hold a `SpawnBehavior` of 2 `GLAInfantryTunnelDefender`, `OneShot = Yes`, `SlavesHaveFreeWill = Yes`, `SpawnReplaceDelay = 9999`, and a turret of its own of 180 °/s.
- **The objects.** 12 objects hold a `TunnelContain`: `GLATunnelNetwork`, `GLATunnelNetworkNoSpawn`, `GLASneakAttackTunnelNetwork` and the copies of the Demolition, Toxin, Stealth and Boss generals.

## The Avenger's turret

- **A payload of its own.** `AmericaTankAvenger` holds an `OverlordContain` of `Slots = 1`, `AllowInsideKindOf = PORTABLE_STRUCTURE`, `PassengersAllowedToFire = Yes`, `PayloadTemplateName = AmericaTankAvengerLaserTurret` and `ExperienceSinkForRider = Yes`; `OverlordContain::onObjectCreated` makes the payload inside it at once.
- **The turret fires the air lasers.** `AmericaTankAvengerLaserTurret`, "separate turret object so it can attack independently", a `PORTABLE_STRUCTURE` of `InvulnerableAllArmor`, fires `AvengerAirLaserOne` and `AvengerAirLaserTwo` from a turret of 180 °/s that pitches, `AutoAcquireEnemiesWhenIdle` with a `MoodAttackCheckRate` of 500 ms; the Avenger's own set holds `AvengerTargetDesignator` and `AvengerAirLaserDummy`, a weapon of no damage that makes the Avenger take an aircraft as its target.
- **The objects.** 6 objects hold an `OverlordContain` of a payload and no upgrade that makes one: the Avenger and its copies of the Air Force, Laser, Superweapon and Boss generals.

## The combat cycle

- **A rider changes its bike.** `RiderChangeContain` takes one rider of its `Rider1` to `Rider8`, each a type, a model condition, a weapon set condition, an object status, a command set and a locomotor set; as the rider enters, the bike takes all five, its veterancy level becomes the rider's and the rider's experience goes to 0, and as it leaves the bike clears them and the rider takes the bike's level (`RiderChangeContain::onContaining`, `onRemoving`).
- **An empty bike falls.** A rider that leaves alive scuttles the bike: unselectable, `TOPPLED`, and killed `ScuttleDelay`, 1500 ms, later, of `DEATH_TOPPLED`; a bike that dies deletes its rider (`RiderChangeContain::update`, `onRemoving`).
- **It starts ridden.** `GLAVehicleCombatBike` holds `InitialPayload = GLAInfantryRebel 1`, of 7 riders: the worker, the Rebel, the tunnel defender, Jarmen Kell, the Terrorist (`SET_SLUGGISH`), the Hijacker and the Saboteur, each `WEAPON_RIDERn` a weapon set of the bike.
- **It hides as its rider does.** Its `StealthUpdate` of `UseRiderStealth = Yes` takes its first rider as the stealth's owner and puts its effects on the bike (`StealthUpdate::update`).
- **The objects.** 9 objects hold a `RiderChangeContain`: the combat cycle, its rocket and Terrorist copies, and the generals' copies.

## The Internet Center

- **A rider hacks.** `InternetHackContain` is a `TransportContain` whose `onContaining` orders its rider to hack the internet (`aiHackInternet`); the center holds 8 hackers.
- **The objects.** 4 objects: `ChinaInternetCenter` and the Infantry, Nuke and Tank generals' copies.

## The transport's attack

- **Its riders attack its target.** `TransportAIUpdate::privateAttackObject`, `privateForceAttackObject` and `privateAttackPosition` pass a player's or a script's attack to each rider of a container whose riders may fire, but a portable structure that is hacked, EMPed, subdued or paralyzed, then attack as any unit does.

## Exits

- **By its exit paths.** `OpenContain::exitObjectViaDoor` puts a rider at the bone `ExitStart`, faced as the container, and walks it to `ExitEnd`, twice, then to the rally point; `NumberOfExitPaths` over 1 cycles `ExitStart01`… in turn, and 0 leaves the rider where the container stands.
- **By its door.** An exit opens the door, `DOOR_1_OPENING`, for `DoorOpenTime`, 1 frame by default, before it closes.
