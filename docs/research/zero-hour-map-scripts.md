# Zero Hour's map scripts

What a map's own scripts are and what the multiplayer maps' scripts do. Read on 18 December 2026 from GeneralsX (`ScriptEngine.cpp`, `ScriptActions.cpp`, `ScriptConditions.cpp`, `SupplyWarehouseDockUpdate.cpp`, `SidesList.cpp`) and the install's `MapsZH.big` and `INIZH.big`; how a script is evaluated is the skirmish AI's ([How a script is evaluated](zero-hour-skirmish-ai.md#the-skirmish-scripts)).

## Where they are

- **In the map's sides.** A map's `PlayerScriptsList` chunk, of version 5, lies inside its `SidesList` chunk, not at the file's top: one `ScriptList` for each side of the map's list, in its order, each of scripts and groups as `SkirmishScripts.scb`'s. A script's condition and action name their kind by a name key of the file's table, whose id is the key's value shifted right by 8 bits, as a dictionary's keys are.
- **How many.** `MapsZH.big` holds 116 maps with 16,259 scripts of 79 condition kinds and 259 action kinds; a campaign map holds hundreds, as `MD_USA01` 291 and `GC_AirGeneral` 509. Of its 63 multiplayer maps, 9 hold scripts, 50 in all, of 5 condition kinds and 20 action kinds.

## The multiplayer maps' scripts

- **Desert Fury.** `TunnelConnections`, of `CONDITION_TRUE`, one shot, sets the cave index of the map's caves `cave01` and `cave02` to 1 and `cave03` and `cave04` to 2 (`SET_CAVE_INDEX`), so each pair is one tunnel network.
- **Eastern Everglades and Rocky Rampage.** The group `Rain` of the side list 14 starts a timer `Lightning` of 10 to 20 s, then, at each of its ends, a run of 0 to 4 flashes at 0 to 6 s apart, each a `CAMERA_FADE_ADD` of 0.6 over 1, 2 and 2 frames and the sound `ThunderStrikesStereo`, and sets `Lightning` again to 15 to 30 s; `Constantly Raining C` sets the volume of the rain's and the thunder's sounds to 200 % (`AUDIO_OVERRIDE_VOLUME_TYPE`), and `Constantly Raining`, which would play the rain's and the thunder's loops, is not active.
- **Fallen Empire.** The group `Fortress Wall Stuff` holds 22 one-shot scripts, one for each of the fortress's walls `Wall 01` to `Wall 22`: as a wall is destroyed (`NAMED_DESTROYED`), the arches beside it die (`NAMED_KILL`) and the walls beside it take 600 damage (`NAMED_DAMAGE`).
- **Golden Oasis.** `CivieWander` sends the civilians of team `Civie01` to wander along the path `MarketPath` (`TEAM_WANDER`).
- **Hovercraft.** `Script 1` reveals the whole map to `<Local Player>` for good (`MAP_REVEAL_ALL_PERM`), each human player's when the name is none of a player's.
- **Mountain Guns.** `RemoveTechStart` deletes `RemoveMeTech` (`NAMED_DELETE`); `Civ Alliances` sets the team `teamCiv_Gat` aggressive (`TEAM_SET_ATTITUDE` 2) and its relation to each skirmish and multiplayer team to 0, enemies (`TEAM_SET_OVERRIDE_RELATION_TO_TEAM`); `Civ Attack`, not one shot, sends `teamPlyrCivilian` to attack the area `CivAttackArea` while `SkirmishAmerica` holds units in it (`SKIRMISH_PLAYER_HAS_UNITS_IN_AREA`, `TEAM_ATTACK_AREA`).
- **Tournament Desert.** The group `Supply Dock Values` sets the value of its four supply docks, `Supply Dock SE Corner` and `Supply Dock NW Corner` to 20,000 and `SupplyDockNorth` and `SupplyDockSouth` to 40,000 (`WAREHOUSE_SET_VALUE`); a `SupplyDock` holds 400 boxes of `ValuePerSupplyBox` 75, 30,000, and a set value holds `ceil(value / 75)` boxes, while 400 stays its full look (`SupplyWarehouseDockUpdate::setCashValue`).

## What each does

- **A named object.** `getUnitNamed` takes the map object of the name the map gave it, and `NAMED_DESTROYED` holds when it is dead or, gone, once existed (`evaluateNamedUnitDestroyed`).
- **A kill, damage and a deletion.** `NAMED_KILL` kills the object (`Object::kill`); `NAMED_DAMAGE` deals its amount of `DAMAGE_UNRESISTABLE`, death `DEATH_NORMAL`, from no source; `NAMED_DELETE` destroys it with no death (`GameLogic::destroyObject`).
- **Its uses elsewhere.** Across all of the install's maps, `WAREHOUSE_SET_VALUE` runs 80 times, 27 of them past the start; `NAMED_DELETE` 745, 562 past it; `MAP_REVEAL_ALL_PERM` 100, 29 past it; `TEAM_SET_ATTITUDE` 111, 25 past it; `TEAM_SET_OVERRIDE_RELATION_TO_TEAM` 66, 37 past it; `NAMED_KILL` 335, all but one past it.
