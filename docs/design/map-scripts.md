# Map scripts

The proposal of the roadmap's R31: a player of an imported Zero Hour plays a multiplayer map whose own scripts run as the original runs them: on Fallen Empire a fortress wall's fall brings down the arches and hurts the walls beside it, on Tournament Desert the supply docks hold the map's values, on Mountain Guns the civilians' guns fight every player, on Hovercraft the map lies revealed, on Desert Fury the caves join in pairs, on Golden Oasis the civilians wander the market, and on Eastern Everglades and Rocky Rampage the lightning flashes with its thunder ([Zero Hour's map scripts](../research/zero-hour-map-scripts.md)).

## Decisions

- **A map's scripts run in the sim, as the rules package's mode script.** The import converts each map's `PlayerScriptsList` by the skirmish scripts' conversion into the map's data, and the Zero Hour rules package's mode script runs them by the ways of `ScriptEngine`, as its bot runs the skirmish scripts (09-zero-hour.md, The skirmish AI runs the original's scripts). Refused: the bot, which plays one player's orders, where a map's scripts change the match for every player and must log, hash and replay with it; the scripts as Rhai the import generates, a second program of each map whose names and kinds no load checks; a capability of the scripts' language, which would name Zero Hour's in the engine.
- **A map's data is a file of its package.** A map's `data` names a TOML file of its mode's package, which the load reads once into the tree a bot's data file reads into, and `ctx.map.data` is its table for every role (03-game-scripting.md, A bot reads a data file of its package). Refused: the scripts as the params of a marker, which hold no lists of tables; the mode's data keyed by each map's name, which every match would load whole for its one map.
- **A frame is a tick.** The interpreter runs every script once a tick by a timer of every tick, as the original runs them once a logic frame, so a script's delay and a timer of the original's frames run as long, while the mode's tick rate is the original's 30 frames a second, which the load of the map's data checks. Refused: a hook of each tick for every mode, which one `every` of the smallest period already serves.
- **The interpreter's memory is the mode's state.** Which scripts are active and done, and each counter's and timer's value, are lists of the mode's state, by the place the import gives each script, counter and timer in the map's data, so they hash, save and replay with the match. Refused: a map of names, which the state holds no type of and each read would search.
- **A named object is the map's unit.** A script's unit name is the name `ctx.map.units` gives the unit the map placed, which the interpreter resolves once to its id; a unit gone reads as destroyed once it was placed, as `evaluateNamedUnitDestroyed` holds for a unit that existed.
- **A kind the interpreter does not run is a loss.** Each map's script whose condition or action no batch runs yet is written down as the skirmish scripts' kinds are, by map and kind, and runs as false or as nothing, as an unknown kind runs in the bot.

## Checks

- The import's tests convert a map's scripts list read from its sides and write its data; the Zero Hour check pins each multiplayer map's scripts and what it drops by kind.
- A mode script's test reads a map's data through `ctx.map.data`.
- The Zero Hour check's plays pin each map's scripts as each batch runs them: a wall of Fallen Empire killed and what its neighbors hold after, and the amount of Tournament Desert's docks at the start.
