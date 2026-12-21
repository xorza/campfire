# Campfire — Script API reference

Generated from the script API's registry ([One source](06-script-api.md#one-source)); do not edit it. A test fails when it differs from what the registry writes; run that test with `CAMPFIRE_BLESS=1` to write it again. A name that runs is bound by the code that runs it; a planned one is one the design gives that the release does not run yet. The rules of the API are in [Script API](06-script-api.md).

## `ctx`

| Name | Form | Roles | Capability | Status | What it is |
| --- | --- | --- | --- | --- | --- |
| `add_charge` | `(unit: Unit, action: text)`, `action` an action | every role of the sim | abilities | since 1.0 | gives `unit`'s ability `action`, of the package that names the script, a charge, up to its most |
| `add_levels` | `(unit: Unit, track: text, levels: int)`, `track` a track | every role of the sim | progression | since 1.0 | gives `unit` the experience its type needs for `levels` levels more on `track`, one of its unit type's, none past the track's last |
| `add_modifier` | `(unit: Unit, id: text)` or `(unit: Unit, id: text, duration_ms: ms)` or `(unit: Unit, id: text, given: map)` or `(unit: Unit, id: text, duration_ms: ms, given: map)`, `id` a modifier | every role of the sim | stats | since 1.0 | applies the modifier `id` of the package that names the script to `unit` from the acting unit, with the call's action at its rank, which gives each param the modifier reads and does not declare, but those `given` gives by name, each that the modifier takes from its call, and returns its handle |
| `add_player_levels` | `(player: Player, track: text, levels: int)`, `track` a track | mode | progression | since 1.0 | gives `player` the experience it needs for `levels` levels more on `track`, a player track, none past the track's last, and the points they give |
| `add_player_modifier` | `(player: Player, id: text)`, `id` a modifier | every role of the sim | stats | since 1.0 | gives `player` the modifier `id` of the package that names the script, which every living unit it owns that the modifier's `affects` selects holds from no source and with no action, so the modifier declares each param it reads |
| `add_resource` | `(player: Player, name: text, amount: int)`, `name` a player resource | every role of the sim | core | since 1.0 | adds `amount`, at least 0, of the player resource `name`, one the mode declares, to `player` |
| `add_xp` | `(unit: Unit, track: text, amount: Num)`, `track` a track | every role of the sim | progression | since 1.0 | gives `unit` `amount` of experience on `track`, one of its unit type's |
| `after` | `(name: text, ms: ms)` or `(name: text, ms: ms, data: any)`, `name` a timer | mode | core | since 1.0 | calls `on_timer` with `name`, one the mode declares, and `data`, `()` if not given, `ms` from the call, rounded up to whole ticks, at least one; in place of the timer of `name` the call's script holds, if any |
| `aim` | `(action: text)` | bot | orders | since 1.0 | what the action `action`, of any package, the first of its name, aims at: "none", "point", "direction" or "unit"; `()` for a name no package gives an action |
| `all_avatars` | `()` or `(team: text)`, `team` a team | every role of the sim | core | since 1.0 | the avatars, living or dead, of every team or of `team`, by stable id |
| `all_units_tagged` | `(tag: text)`, `tag` a tag | every role of the sim | core | since 1.0 | the units of a tag, living or dead, by stable id |
| `allow_action` | `(player: Player, type: text, action: text)`, `type` a unit type, `action` an action | mode | core | since 1.0 | `player` may order `action` of its units of `type` again |
| `allow_command` | `(player: Player, type: text, command: UnitCommand)`, `type` a unit type, `command` a `UnitCommand` | mode | core | since 1.0 | `player` may give its units of `type` the `UnitCommand` `command` again |
| `allow_making` | `(player: Player, filter: text)`, `filter` a filter | mode | production | since 1.0 | `player` may order the trains and builds `filter` barred again |
| `allow_perk` | `(player: Player, id: text)`, `id` a perk | mode | progression | since 1.0 | `player` may learn the perk `id` again, for its cost |
| `attack_hit` | `(target: Unit)` | action, modifier, AI | combat | since 1.0 | an extra attack of the acting unit on `target`, with the weapon it would choose against `target` at any distance, struck at once: no crit, no `on_attack`, and nothing when no weapon selects it |
| `avatars` | `()` or `(team: text)`, `team` a team | every role of the sim | core | since 1.0 | the living avatars of every team or of `team`, by stable id |
| `bar_action` | `(player: Player, type: text, action: text)`, `type` a unit type, `action` an action | mode | core | since 1.0 | `player` may not order `action` of its units of `type`, until it is allowed |
| `bar_command` | `(player: Player, type: text, command: UnitCommand)`, `type` a unit type, `command` a `UnitCommand` | mode | core | since 1.0 | `player` may not give its units of `type` the `UnitCommand` `command`, until it is allowed |
| `bar_making` | `(player: Player, filter: text)`, `filter` a filter | mode | production | since 1.0 | `player` may not order a train or a build of a unit type whose own tags `filter`, of the relations `all`, selects, until the filter is allowed; the mode's own orders it may |
| `bar_perk` | `(player: Player, id: text, bar: PerkBar)`, `id` a perk, `bar` a `PerkBar` | mode | progression | since 1.0 | `player` may not learn the perk `id`, which its panel shows as the `PerkBar` `bar` says, until it is allowed |
| `begun` | `(unit: Unit)` | bot | orders | since 1.0 | the name of the action `unit`, the bot's own, had begun as the think began: an attack, or a cast, a charge or a channel past its walk in range; `()` with none |
| `can_choose` | `(player: Player, choice: text, value: text)`, `choice` a choice | mode | core | since 1.0 | whether `player` may choose `value` of `choice`: no other player chose it in a unique choice |
| `can_ride` | `(rider: text, container: text)`, `rider` a unit type, `container` a unit type | every role of the sim | interaction | since 1.0 | whether a unit of the type `rider` rides an empty container of the type `container` of its own team, by the container's entry alone |
| `can_start` | `(unit: Unit, action: text)` | mode, bot | orders | since 1.0 | whether `unit` may start the train, the build or the cast of its slot that holds the action `action`, of any package, as the order's own checks find it: a bot's own, as the think began; of the mode, a unit of a player it plays, its trains, researches and builds alone, as the tick began; a build's place and a cast's point or unit its order finds, so a cast at a unit is ready but for its target |
| `can_start_unpaid` | `(unit: Unit, action: text)` | mode, bot | orders | since 1.0 | whether `unit` may start the action `action` as `can_start` finds it, whatever its player's resources, as a computer side finds a factory for a team it trains as its money comes |
| `cancel_timer` | `(name: text)`, `name` a timer | mode | core | since 1.0 | ends the timer of `name` the call's script holds, one the call set before among them |
| `cancel_trains` | `(player: Player, filter: text)`, `filter` a filter | mode | production | since 1.0 | cancels each train `player`'s units queue of a unit type whose own tags `filter`, of the relations `all`, selects, as the call ends, each giving back what it paid as a cancel does |
| `cap_player_level` | `(player: Player, track: text, level: int)`, `track` a track | mode | progression | since 1.0 | `player` gains on `track`, a player track, no experience past what `level`, from 1, or the track's last below it, needs, in place of the cap before; what it holds stays |
| `capture` | `(unit: Unit, by: Unit)` or `(id: int, player: Player)` or `(id: int, player: Player, team: text)` or `(id: int, team: text)`, `team` a team | every role of the sim | interaction | since 1.0 | gives `unit` the side of the unit `by`, its player and team, or the unit of the stable id `id`, one inside a container too, that of `player`, of its own team or of `team`, or of `team` alone with no player; nothing to a unit of that side, a container that takes its riders' side, or an id of no unit |
| `carry` | read | mode | core | planned | the carry the session loaded, which the mode writes for the next session |
| `cast` | `(unit: Unit, action: text)` or `(unit: Unit, action: text, target: Vector or Unit)`, `action` an action | mode | abilities | since 1.0 | `unit` casts its action `action`, of the package that names the script, at `target` in the next Hit stage, whatever its cooldown, cost, range and `when`, and its cooldown starts; a unit its tags keep from casting casts nothing |
| `chance` | `(p: Num)` | every role of the sim | core | since 1.0 | true with probability `p`, from 0 to 1, from the secret stream |
| `charged` | read | action | abilities | since 1.0 | the share of its most a charged action charged, from 0 to 1 |
| `choose` | `(player: Player, choice: text, values: array or text)`, `choice` a choice | mode's own script | core | since 1.0 | records `values`, as many as `choice` takes, each a value it offers, none twice and, in a unique choice, none another player chose, as what `player` chose of it; one value may be given alone |
| `chosen` | `(player: Player, choice: text)`, `choice` a choice | mode, bot | core | since 1.0 | the values `player` chose of `choice`, in order; empty before the player chose |
| `container_of` | `(id: int)` | every role of the sim | interaction | since 1.0 | the container the unit of the stable id `id` rides or garrisons in, as `unit.id` gives it, a unit out of the world that `ctx.unit` does not give; `()` for a unit that rides nothing, an id of no unit, or a container whose riders the caller does not receive |
| `cost` | `(action: text, resource: text)`, `resource` a player resource | mode, bot | orders | since 1.0 | what the action `action`, of any package, the first of its name, costs of the player resource `resource` at its first rank, 0 when it costs none of it; `()` for a name no package gives an action |
| `cut_cooldown` | `(unit: Unit, action: text, ms: ms)`, `action` an action | every role of the sim | abilities | since 1.0 | takes `ms` off the cooldown of `unit`'s action `action`, of the package that names the script |
| `damage` | `(unit: Unit, kind: text, amount: Num)` or `(unit: Unit, kind: text, amount: Num, source: Unit)`, `kind` a damage kind | every role of the sim | combat | since 1.0 | deals `amount` of `kind`, one of the mode's `[combat] damage_kinds`, to `unit`, from `source`, else from the acting unit |
| `dash` | `(unit: Unit, to: Vector or Unit, speed: Num)` | every role of the sim | navigation | since 1.0 | moves `unit` on the ground plane at `speed` meters a second to `to`: a point, or a unit it follows until their bodies touch |
| `data` | read | bot | orders | since 1.0 | the bot's data file, a table, `()` for a bot of none |
| `draw` | `()` | mode's own script | core | since 1.0 | ends the match with no winner; a call once it ended does nothing |
| `drop` | `(unit, slot)` | every role of the sim | items | planned | drops the item in `unit`'s inventory slot `slot` at its feet |
| `end_reveal` | `(team: text)` or `(position: Vector, radius: Num, team: text)`, `team` a team | every role of the sim | vision | since 1.0 | ends the first reveal `hold_reveal` made of the same team, place and radius; nothing when none holds |
| `enemies` | `(team: text)`, `team` a team, gives a list of team names | every role | core | since 1.0 | the playing teams' names that `team` may attack, hostile or neutral, in order |
| `every` | `(name: text, ms: ms)` or `(name: text, ms: ms, data: any)`, `name` a timer | mode | core | since 1.0 | calls `on_timer` as `after` does, and again each `ms` after, until its cancel |
| `explore` | `(team: text)` or `(position: Vector, radius: Num, team: text)`, `team` a team | every role of the sim | vision | since 1.0 | marks the cells within `radius` of `position`, else every cell of the play area, explored by `team`'s players, on a map that starts shrouded |
| `fade` | `(blend: FadeBlend, fade: map)`, `blend` a `FadeBlend` | mode | core | since 1.0 | sets the match's one fade over every player's view by `blend`, in place of any: `fade` is a table of `from` and `to`, levels from 0 to 1, and `rise_ms`, `hold_ms` and `fall_ms`, each rounded up to whole ticks, 0 for 0; it rises from `from` to `to`, holds `to`, then falls back |
| `find` | `(of: Unit, position: Vector, radius: Num, filter: text)`, `filter` a filter | every role of the sim | core | since 1.0 | the living targets whose bodies come within `radius` of `position`, as an area's, that `filter` selects for `of`, seen or not, by stable id |
| `find_visible` | `(of: Unit, position: Vector, radius: Num, filter: text)`, `filter` a filter | every role | core | since 1.0 | as `find`, of the units `of`'s team sees, every unit in a match with no vision; a bot's `of` is of its team's vision group |
| `generate` | `(region)` | mode | core | planned | builds the map's region `region` through `on_generate` |
| `give_item` | `(unit, id)` | every role of the sim | items | planned | gives `unit` the item `id`, in its first slot that takes it |
| `give_target_priorities` | `(id: int, set: int)` | mode | orders | since 1.0 | the unit of the stable id `id`, one inside a container too, ranks its targets by the set of target priorities `set`; nothing for an id of no unit |
| `grant` | `(unit: Unit, kind: text, ids: array)`, `kind` a slot kind | mode | abilities | since 1.0 | puts the actions `ids`, loadout entries the mode depends on, in the slot kind `kind` of `unit`, after its slots of that kind, at the kind's first rank |
| `grant_perk` | `(player: Player, id: text)`, `id` a perk | mode | progression | since 1.0 | gives `player` the perk `id`, with no point and no requirement, and its modifier |
| `heal` | `(unit: Unit, amount: Num)` | every role of the sim | combat | since 1.0 | heals `unit`'s life pool, times one plus its `heal_scale` stat |
| `hold_reveal` | `(team: text)` or `(position: Vector, radius: Num, team: text)`, `team` a team | every role of the sim | vision | since 1.0 | shows `team` alone, not those that share its vision, the cells within `radius` of `position`, else every cell of the play area, from this tick's Vision stage until `end_reveal` of the same ends it; no hidden unit |
| `input` | `(name: text, value: any)` | bot | orders | since 1.0 | sends the mode input `name` of `value`, an integer, a text or a list of texts, as a player sends one, once the think returns; the mode declares its name and its value's type |
| `is_idle` | `(unit: Unit)` | mode, bot | orders | since 1.0 | whether `unit`, a bot's own, stood idle as the units were read: no action under way, no target, nowhere to walk, no gather, no build, no guard, no hunt and no wander |
| `kill` | `(unit: Unit)` | mode | combat | since 1.0 | takes `unit`'s life whole: it dies as the next tick's deaths find it, with no killer; nothing for a unit that does not live |
| `knock_back` | `(unit: Unit, from: Vector, distance: Num, ms: ms)` | every role of the sim | navigation | since 1.0 | moves `unit` `distance` straight away from `from` over `ms` |
| `land` | `(position: Vector)` | action | areas | since 1.0 | lands one more of the action's areas at `position`, its own cast; the new area, which spawns later in the tick |
| `launch` | `(from: Vector, to: Vector)` or `(from: Vector, unit: Unit)` | action | projectiles | since 1.0 | launches one more of the action's projectiles from `from`, its own cast: along the direction `to` for a line type, homing on `unit` for a homing type, or on a curve or steered to `unit`'s center or to the point `to` for a curve or a steered type; the new projectile, which spawns later in the tick |
| `learn` | `(avatar: Unit, slot: int)` | mode | abilities | since 1.0 | the ability in `slot` a rank more, up to its last |
| `learn_perk` | `(player: Player, id: text)`, `id` a perk | mode | progression | since 1.0 | `player` learns the perk `id` for its cost, as its order to learn it would; nothing when it may not |
| `map` | read | every role | core | since 1.0 | the map: its paths and its markers |
| `mark_minimap` | `(mark: MinimapMark, at: Vector)`, `mark` a `MinimapMark` | mode | core | since 1.0 | makes `mark` on every player's minimap at the place `at`, the last event a player looks at by its key |
| `move_camera` | `(change: map)` | mode | core | since 1.0 | moves every player's camera from where it stands by `change`, a table of what it changes: `at`, a place or a unit's id, which its pivot goes to and stays over; one of `yaw`, to so many degrees counter-clockwise from looking north, `turn`, by so many, and `toward`, to see a place or a unit's id; `height`, of its eye over the map's 0; and `tilt`, of the slope it looks down by, 1 at rest and 0 level; over `ms`, 0 for at once, of which it speeds up for `ease_in_ms` and slows down for `ease_out_ms`, and then toward a unit for `hold_ms` more; a player moves it on as it pleases |
| `nearest_visible` | `(of: Unit, radius: Num, filter: text)`, `filter` a filter | every role | core | since 1.0 | the nearest living target, center to center, whose body `radius` from the edge of `of`'s reaches, as a weapon's range, that `filter` selects and `of`'s team sees, every unit in a match with no vision, `()` with none; a bot's `of` is of its team's vision group |
| `offers` | `(choice: text)`, `choice` a choice | mode, bot | core | since 1.0 | the values `choice` offers, in order: the avatars in the order of the mode's dependencies, the loadout entries by id, or the values it lists |
| `order` | `(units: array, directive: map)` | mode, bot | orders | since 1.0 | gives `units` the order `directive`, a table as an order script's `directive` writes it: a bot's to a list of its own, once the think returns; the mode's to each living unit of the list that a player owns, as its owner's command after the players' own at the next Inputs, its units named by id, its locations by their points and a slot by its action, of the package that names the script, as each unit holds it |
| `order_action` | `(slot, target)` | AI | orders | planned | the unit that thinks casts the action in its slot `slot` at `target`, as a player's action order does |
| `order_attack` | `(target: Unit)` | AI | orders | since 1.0 | the unit that thinks attacks `target`, a living enemy that one of its weapons selects |
| `order_follow_path` | `()` | AI | orders | since 1.0 | the unit that thinks drops its target and walks its path again |
| `order_move` | `(position: Vector)` | AI | orders | since 1.0 | the unit that thinks drops its target and walks to `position`, within the map, off its path |
| `order_reset` | `()` | AI | orders | since 1.0 | the unit that thinks drops its target and walks home, taking no order until there, where its pools fill |
| `origin` | read | action | abilities | since 1.0 | where the action's unit stood as it started |
| `own_units` | `(type: text)`, `type` a unit type | bot | orders | since 1.0 | the bot's own living units of `type`, by stable id, its sites among them |
| `params` | read | every role | core | since 1.0 | the params: an ability's at its rank, a modifier's then its ability's, the mode's, or a bot's then the mode's |
| `pick` | `(list: array)` | every role of the sim | core | since 1.0 | an entry of `list`, each as likely, from the secret stream |
| `play_music` | `(music: text, fall_ms: int, rise_ms: int)`, `music` a piece of music | mode | core | since 1.0 | plays `music`, one the mode declares, again and again to every player in place of the music playing, which falls silent over `fall_ms` while `music` rises over `rise_ms`, 0 for at once |
| `play_player` | `(player: Player)` | mode | core | since 1.0 | the mode plays `player` from the call's end on, as a mission's computer side: `ctx.can_start` reads what its units may start |
| `play_sound` | `(sound: text)`, `sound` a sound | mode | core | since 1.0 | plays `sound`, one the mode declares, flat for every player; one that loops for as long as it is held plays until `stop_sound` |
| `play_sound_at` | `(sound: text, at: Vector)`, `sound` a sound | mode | core | since 1.0 | plays `sound`, one the mode declares, at the place `at`, as each player hears it there, one that loops for as long as it is held until `stop_sound` |
| `player` | read | bot | orders | since 1.0 | the bot's own player |
| `players` | read | every role | core | since 1.0 | the session's players, by slot, whatever controls each |
| `purge` | `(unit, tag)` | every role of the sim | stats | planned | ends every modifier on `unit` that grants `tag` |
| `quest` | `(player, id)` | every role of the sim | quests | planned | the stage of `player`'s quest `id`, `()` before it starts |
| `quest_stage` | `(player, id, stage)` | every role of the sim | quests | planned | sets the stage of `player`'s quest `id` |
| `raise_player_level` | `(player: Player, track: text, level: int)`, `track` a track | mode | progression | since 1.0 | gives `player` the experience it needs to reach `level`, from 1, on `track`, a player track, or the track's last below it, as `add_player_levels` gives it; nothing for a player at it or past |
| `random_int` | `(min: int, max: int)` | every role of the sim | core | since 1.0 | a whole number from `min` to `max`, both possible, each as likely, from the secret stream |
| `range` | read | action | abilities | since 1.0 | the ability's range at its rank in meters, `()` for a global one |
| `relation` | `(a: text, b: text)`, `a` a team, `b` a team | every role of the sim | core | since 1.0 | how team `a` regards team `b`, as the match began the call |
| `remove_modifier` | `(m: Modifier)` | every role of the sim | stats | since 1.0 | ends the modifier of `m` at once |
| `remove_player_modifier` | `(player: Player, id: text)`, `id` a modifier | every role of the sim | stats | since 1.0 | takes the modifier `id` of the package that names the script from `player`, and so from each unit it owns, if it holds it |
| `remove_unit` | `(unit: Unit)` | mode | core | since 1.0 | takes `unit` out of the match as the tick ends, with no death, as a timed life ends; nothing for a dead unit |
| `reset_sound_volume` | `(sound: text)`, `sound` a sound | mode | core | since 1.0 | sets the volume of each play of `sound`, one the mode declares, to its event's again |
| `reset_sound_volumes` | `()` | mode | core | since 1.0 | sets the volume of each sound's plays to its event's again |
| `reset_wreck_times` | `()` | mode | core | since 1.0 | each wreck thrown from now on stays and sinks its look's times again |
| `respawn` | `(unit: Unit, ms: ms)` | mode | combat | since 1.0 | brings back `unit`, dead and of a type that stays, `ms` from the call |
| `restore` | `(unit: Unit, pool: text, amount: Num)`, `pool` a pool | every role of the sim | stats | since 1.0 | gives `unit` back `amount` of its `pool`, unscaled, when it lives |
| `result` | read | mode | core | since 1.0 | how the match ended, before the call or by its `ctx.win` or `ctx.draw`; `()` while it runs |
| `reveal` | `(position: Vector, radius: Num, ms: ms)` or `(position: Vector, radius: Num, ms: ms, team: text)`, `team` a team | every role of the sim | vision | since 1.0 | shows `team`'s vision group, else the acting unit's, the cells within `radius` of `position` for `ms`, from this tick's Vision stage; no hidden unit |
| `room_around` | `(type: text, position: Vector, radii: array, gap: Num)`, `type` a unit type | mode | core | since 1.0 | the first point of rings about `position`, from the first of `radii` through the second, `gap` apart, where a unit of `type` spawns, as Zero Hour's `findPositionAround` takes it: the inner ring at an angle drawn from the secret stream alone, then each ring at angles `gap` × 60° over its radius plus 1 apart, from that angle each way in turn, at most 4096 a ring; `()` with none |
| `room_near` | `(type: text, position: Vector, gap: Num, steps: int)` or `(type: text, position: Vector, gap: Num, steps: int, angle: Num)`, `type` a unit type | mode | core | since 1.0 | the nearest point to `position`, of the grid of `gap` round it, within `steps` gaps, at most 128, where a unit of `type`, facing `angle` degrees from +x, 0 if not given, spawns `gap` clear of each body and wall; by distance, then by angle from +x as a facing turns; `()` with none |
| `save` | `()` | mode | core | since 1.0 | asks for a save at the end of the tick |
| `scale_cooldowns` | `(unit: Unit, kind: text, fraction: Num)`, `kind` a slot kind | every role of the sim | abilities | since 1.0 | takes `fraction` of what is left off the cooldowns of `unit`'s abilities in the slot kind `kind` |
| `scale_player_xp` | `(player: Player, scale: Num)` | mode | progression | since 1.0 | what deaths give `player` on its tracks is scaled by `scale`, not negative, rounded up, in place of the scale before, 1 as the match starts |
| `set_announcer` | `(speaks: bool)` | mode | core | since 1.0 | lets each player's announcer tell its events while `speaks`, as it does as the match starts |
| `set_bounty_share` | `(player: Player, share: text)` | mode | core | since 1.0 | sets `player`'s share of the cost of each unit its units kill that a death pays, `share` the text of a decimal from 0 to 1, as a power raises it, of a mode of a `[bounty]` |
| `set_cooldown` | `(unit: Unit, action: text, ms: ms)`, `action` an action | every role of the sim | abilities | since 1.0 | sets the cooldown of `unit`'s action `action`, of the package that names the script, to end `ms` from the call, rounded up to whole ticks, at the call for 0 |
| `set_default_target_priority` | `(set: int, priority: int)` | mode | orders | since 1.0 | the units of each type the set of target priorities `set` names none of take `priority`, 1 until set |
| `set_node_amount` | `(unit: Unit, amount: int)` | mode | production | since 1.0 | sets what the node `unit` holds to `amount`, a whole number from 0, as the call ends; nothing for a unit that is no node |
| `set_out` | `(player: Player, out: bool)` | mode | core | since 1.0 | holds `player` out of play while `out`, as when every avatar it holds is dead |
| `set_play_area` | `(corner: Vector, opposite: Vector)` | mode | core | since 1.0 | plays in the rectangle of the ground between two opposite corners within the map's bounds, in place of the map's `[play]`: no team sees past it, the minimap shows it, and each player's camera stays over it |
| `set_pool` | `(unit: Unit, pool: text, amount: Num)`, `pool` a pool | mode | stats | since 1.0 | sets `unit`'s `pool` to `amount`, 0 or more, at most its maximum, when it lives; a unit whose life it sets to 0 dies as `kill` ends it |
| `set_relation` | `(a: text, b: text, relation: Relation)`, `a` a team, `b` a team, `relation` a `Relation` | every role of the sim | core | since 1.0 | sets how team `a` regards team `b`, not how `b` regards `a`, their vision as it was |
| `set_resource` | `(player: Player, name: text, amount: int)`, `name` a player resource | mode | core | since 1.0 | sets what `player` holds of the player resource `name` to `amount`, at least 0, which counts as no gain |
| `set_score_shown` | `(player: Player, shown: bool)` | mode | core | since 1.0 | sets whether the match's end shows `player`'s score, as it does until a call leaves it out |
| `set_sight` | `(unit: Unit, range: Num)` | every role of the sim | vision | since 1.0 | gives `unit` a sight of `range` in meters in place of its type's, which its stats scale as they scale its type's, from this tick's Vision stage |
| `set_sound_volume` | `(sound: text, volume: Num)`, `sound` a sound | mode | core | since 1.0 | sets the volume of each play of `sound`, one the mode declares, those playing and those to come, to `volume`, 0 or more, in place of its event's; at 0 none starts |
| `set_stage` | `(change: map)` | mode | core | since 1.0 | changes how a scene stands on every player's screen by `change`, a table of what it turns on or off: `letterbox`, the view in a frame of 16 to 9 with the panels out of it, and `gray`, the world in shades of gray, off at the start, each over `ms`, at once without it; `input`, whether a player's clicks and keys do anything, `marks`, whether the marks over units show, and `sky`, whether the map's sky does, on at the start; `border`, whether the ground past the play area shows unshrouded, off at the start; `minimap`, whether the minimap may show, on at the start, and `minimap_forced`, whether it shows with no radar and past `minimap`, off at the start; `weather`, whether the map's weather falls, on at the start |
| `set_stance` | `(id: int, stance: text)`, `stance` a stance | mode | orders | since 1.0 | the unit of the stable id `id`, one inside a container or made in the call too, holds back as the mode's `stance` says while it keeps the owner it has as the call ends; nothing for an id of no unit |
| `set_tag_target_priority` | `(set: int, tag: text, priority: int)`, `tag` a tag | mode | orders | since 1.0 | the units of each type whose own tags hold `tag` take `priority` in the set of target priorities `set`, as `set_target_priority` gives a type's |
| `set_tally_counting` | `(tally: text, counting: bool)`, `tally` a tally | mode | core | since 1.0 | sets whether `tally`, one of the mode's of units made, lost or killed, counts from now on, its count so far kept; one of gains fails the call |
| `set_target_priority` | `(set: int, type: text, priority: int)`, `type` a unit type | mode | orders | since 1.0 | the units of `type` take `priority` in the set of target priorities `set`, from 0 to 255: a scan of a unit of the set takes the greatest priority, less a point each step of the mode's `[target_priority]` of its distance, but at least 1, never one of 0 |
| `set_volume` | `(part: MixPart, volume: Num)`, `part` a `MixPart` | mode | core | since 1.0 | sets what the sounds of `part` play at to `volume`, 0 or more, times their own, 1 as the match starts |
| `set_watch` | `(unit: Unit, range: Num)` | every role of the sim | vision | since 1.0 | gives `unit` a watch of `range` in meters in place of its type's, the range its guard's and its retaliation's ranges scale, which its stats scale as they scale its type's, from this tick's Vision stage |
| `set_wreck_times` | `(stay_ms: int, sink_ms: int)` | mode | core | since 1.0 | each wreck thrown from now on that would stay a time of its look's stays `stay_ms`, then sinks for `sink_ms` and is gone, each 0 or more; a piece that goes as it rests keeps its own |
| `shake` | `(strength: Num)` or `(strength: Num, at: Vector)` | mode | core | since 1.0 | shakes every player's view, as an effect's shake of `strength` world units does, at the place `at`, or whole wherever each player looks |
| `show_caption` | `(caption: text, ms: ms)`, `caption` a caption | mode | core | since 1.0 | shows every player `caption`, a message of the mode's text it declares, for `ms` milliseconds, in place of any |
| `shroud` | `(team: text)` or `(position: Vector, radius: Num, team: text)`, `team` a team | every role of the sim | vision | since 1.0 | marks the cells within `radius` of `position`, else every cell of the play area, explored by none of `team`'s players, but those it sees, on a map that starts shrouded |
| `spawn_group` | `(team: text, path: text, from: PathEnd, types: array)`, `team` a team, `path` a path, `from` a `PathEnd` | mode | core | since 1.0 | spawns `types` of `team` in order at the end `from` of `path`, walking it from there |
| `spawn_rider` | `(container: Unit, type: text)`, `type` a unit type | mode | interaction | since 1.0 | a new unit of `type` inside `container`, a unit the call spawned or one standing, of its team and its player, which spawns as the call applies; `()` when the container's entry does not take it, or has no room left for it, less the riders the call put in it already |
| `spawn_unit` | `(type: text, team: text, position: Vector)` or `(type: text, team: text, position: Vector, angle: Num)` or `(type: text, team: text, position: Vector, player: Player)` or `(type: text, team: text, position: Vector, player: Player, angle: Num)`, `type` a unit type, `team` a team | mode | core | since 1.0 | spawns a unit of `type` on `team` at `position`, within the map's bounds, owned by `player` if given, who plays on `team`, facing `angle` degrees from +x as a facing turns, 0 if not given, when the call ends, refused where its body would overlap a wall, a body that stands or one the call spawns; the new unit, for `grant` and its `.state` |
| `speak` | `(sound: text)`, `sound` a sound | mode | core | since 1.0 | plays `sound`, one the mode declares, flat for every player, a speech alone: the speech playing stops, and none other plays until it ends |
| `state` | read | mode's own script | core | since 1.0 | the mode's state fields, by name, to read and write |
| `stop_camera` | `()` | mode | core | since 1.0 | leaves every player's camera over the place it stands at, as it goes to one or stays over a unit |
| `stop_music` | `(fall_ms: int)` | mode | core | since 1.0 | falls every player's music silent over `fall_ms`, 0 for at once, until `play_music` |
| `stop_silenced_sounds` | `()` | mode | core | since 1.0 | stops each play of a sound the mode set the volume of to 0 |
| `stop_sound` | `(sound: text)`, `sound` a sound | mode | core | since 1.0 | stops each play of `sound`, one the mode declares |
| `take_resource` | `(player: Player, name: text, amount: int)`, `name` a player resource | every role of the sim | core | since 1.0 | takes `amount`, at least 0, of the player resource `name` from `player`, which must hold it |
| `teams` | read, gives a list of team names | every role | core | since 1.0 | the playing teams' names, the teams with slots |
| `teleport` | `(unit: Unit, position: Vector)` | every role of the sim | navigation | since 1.0 | puts `unit` at `position` at once, or at the nearest place it may stand |
| `time_ms` | read | bot | orders | since 1.0 | the match's time as the think began, in ms from its first tick, rounded down |
| `tremble` | `(at: Vector, tremor: map)` | mode | core | since 1.0 | turns the view of every player whose camera is near the place `at` to and fro: `tremor` is a table of `radius`, within which it does, `degrees`, the most it turns, less the further the camera is, and `ms`, over which it dies away |
| `unit` | `(id: int)` | every role of the sim | core | since 1.0 | the unit of the stable id `id`, as `unit.id` gives it, living or dead; `()` for a unit gone, one out of the world inside a container, or an id of no unit, as a script keeps its units by their ids from one call to the next |
| `unit_count` | `(player: Player, type: text)`, `type` a unit type | mode | production | since 1.0 | how many living, complete units of the unit type `type` `player` owns, those inside a container among them, as the tick's start counted them, or its trains' start since |
| `units_tagged` | `(tag: text)`, `tag` a tag | every role of the sim | core | since 1.0 | the living units of a tag, by stable id |
| `win` | `(team: text)`, `team` a team | mode's own script | core | since 1.0 | ends the match, which `team` wins; a call once it ended does nothing |

## Damage `d`

| Name | Form | Capability | Status | What it is |
| --- | --- | --- | --- | --- |
| `action` | read, gives an action | combat | since 1.0 | the action that dealt it: an ability, or an attack's weapon; `()` for none |
| `amount` | read | combat | since 1.0 | raw in `calc_damage`, final in a hook |
| `hit` | read | combat | since 1.0 | how its projectile or area reached the target, `()` for damage none delivered |
| `is_action` | `(action: text)`, `action` an action | combat | since 1.0 | whether `action`, an action of the package that names the script, dealt it |
| `is_attack` | read | combat | since 1.0 | whether an attack dealt it |
| `is_extra` | read | combat | since 1.0 | whether `ctx.attack_hit` dealt it |
| `kind` | read, gives a damage kind | combat | since 1.0 | one of the mode's `[combat] damage_kinds` |
| `roll` | read | combat | since 1.0 | its attack's random number, at least 0 and less than 1, `()` for other damage |
| `source` | read | combat | since 1.0 | the unit that dealt it, `()` when gone or none |
| `target` | read | combat | since 1.0 | the unit it is dealt to |

## Data, `ctx.data` and `ctx.map.data`

| Name | Form | Capability | Status | What it is |
| --- | --- | --- | --- | --- |
| `at` | `(index: int)` | core | since 1.0 | the value of its list's item at `index`, from 0, a table or a list as a `Data`; `()` past its items, or of a table |
| `get` | `(key: text)` | core | since 1.0 | the value of its table's entry `key`, a table or a list as a `Data`; `()` for a key it lacks, or of a list |
| `keys` | `()` | core | since 1.0 | its table's keys, in order; none of a list |
| `len` | `()` | core | since 1.0 | the count of its table's entries or its list's items |
| `text_at` | `(index: int)` | core | since 1.0 | its list's item at `index` when it is a text; `()` for any other value, past its items, or of a table |

## Heal `h`

| Name | Form | Capability | Status | What it is |
| --- | --- | --- | --- | --- |
| `action` | read, gives an action | combat | since 1.0 | the action that gave it, `()` for none |
| `amount` | read | combat | since 1.0 | before `calc_heal` and the heal scale |
| `is_action` | `(action: text)`, `action` an action | combat | since 1.0 | whether `action`, an action of the package that names the script, gave it |
| `is_leech` | read | combat | since 1.0 | whether its source's leech gave it |
| `source` | read | combat | since 1.0 | the unit that gave it, `()` when gone or none |
| `target` | read | combat | since 1.0 | the unit it heals |

## Hit `hit`

| Name | Form | Capability | Status | What it is |
| --- | --- | --- | --- | --- |
| `aimed` | read | core | since 1.0 | the unit the action aimed at, `()` with none |
| `delivery` | read | core | since 1.0 | the projectile or area unit that delivered it, `()` when at once or gone |
| `direction` | read | core | since 1.0 | the direction its delivery flew in, `()` for an area or a delivery that did not move |
| `distance` | read | core | since 1.0 | how far its delivery flew |
| `part` | read | hitboxes | planned | the body part a ray or a sweep struck, `()` with none |
| `position` | read | core | since 1.0 | where it hit, or where its delivery ended |

## Map, `ctx.map`

| Name | Form | Capability | Status | What it is |
| --- | --- | --- | --- | --- |
| `data` | read | core | since 1.0 | its data file, a table, `()` for a map of none |
| `markers` | `(tag: text)`, `tag` a marker with tag | core | since 1.0 | the markers with `tag`, in the map's order |
| `max` | read | core | since 1.0 | the corner of its bounds of the most `x` and `z`, on the ground, as no unit stands past |
| `min` | read | core | since 1.0 | the corner of its bounds of the least `x` and `z`, on the ground, as no unit stands past |
| `paths` | read, gives a list of path names | navigation | since 1.0 | the paths' names |
| `players` | read | core | since 1.0 | the names of the players the map declares, in their player slots' order, as its own format names them; empty for a map whose session's host gives its players |
| `unit` | `(index: int)` | core | since 1.0 | the unit the map places at `index` of `units`, from 0, as a script finds one it named by its place; `()` past them |
| `units` | read | core | since 1.0 | the units the map places at the start, in the map's order, as its file holds them for every client, whether they live or not |

## Map unit, of `ctx.map.units`

| Name | Form | Capability | Status | What it is |
| --- | --- | --- | --- | --- |
| `id` | read | core | since 1.0 | the stable id it spawned with, as `unit.id` gives it: the match's first ids go to the map's units, in the map's order |
| `name` | read | core | since 1.0 | the name the map's scripts call it by, `()` with none |
| `params` | read | core | since 1.0 | its params, a map, as a marker's |
| `position` | read | core | since 1.0 | its point as the map places it |
| `team` | read, gives a team | core | since 1.0 | its team's name |
| `unit` | read | core | since 1.0 | the unit it spawned as, living or dead, `()` once it is gone or for a unit the view does not show |
| `unit_type` | read, gives a unit type | core | since 1.0 | its unit type's name |

## Marker, of `ctx.map.markers(tag)`

| Name | Form | Capability | Status | What it is |
| --- | --- | --- | --- | --- |
| `center` | read | core | since 1.0 | the middle of its region's bounds on the ground plane, `()` for a point |
| `has_entered` | `(id: int)` | core | since 1.0 | whether the living unit of the stable id `id`, one inside a container where that stands, came into its region since the tick before, of a marker the map says is `watched`, in a call of the mode's scripts |
| `has_left` | `(id: int)` | core | since 1.0 | whether the living unit of the stable id `id`, one inside a container where that stands, left its region since the tick before, of a marker the map says is `watched`, in a call of the mode's scripts |
| `has_point` | `(position: Vector)` | core | since 1.0 | whether `position` lies in its region, inside or on its edge, on the ground plane; false for a point |
| `has_unit` | `(id: int)` | core | since 1.0 | whether the living unit of the stable id `id`, one inside a container where that stands, stands in its region, as the tick's hooks found it, of a marker the map says is `watched`, in a call of the mode's scripts |
| `max` | read | core | since 1.0 | the corner of its region's bounds of the most `x` and `z`, on the ground, `()` for a point |
| `min` | read | core | since 1.0 | the corner of its region's bounds of the least `x` and `z`, on the ground, `()` for a point |
| `name` | read | core | since 1.0 | its name |
| `params` | read | core | since 1.0 | its params, by name |
| `position` | read | core | since 1.0 | its point, `()` for a region |
| `team` | read, gives a team | core | since 1.0 | its team's name, `()` with none |
| `units_of` | `(player: Player)` | core | since 1.0 | the living units `player` owns that stand in its region, inside or on its edge, on the ground plane, by stable id; none for a point |

## A match's result

| Name | Form | Capability | Status | What it is |
| --- | --- | --- | --- | --- |
| `is_draw` | read | core | since 1.0 | whether the match ended with no winner |
| `winner` | read, gives a team | core | since 1.0 | the team that won, `()` for a draw |

## Modifier `m`

| Name | Form | Capability | Status | What it is |
| --- | --- | --- | --- | --- |
| `carrier` | read | stats | since 1.0 | the unit that carries it |
| `source` | read | stats | since 1.0 | the unit that applied it, `()` when gone or none |
| `stacks` | written and read | stats | since 1.0 | its stacks, which a call may write and read back |
| `state` | read | stats | since 1.0 | its script state, by name, which a call may write and read back |

## Player

| Name | Form | Capability | Status | What it is |
| --- | --- | --- | --- | --- |
| `!=` | operator | core | since 1.0 | whether the two are two players |
| `==` | operator | core | since 1.0 | whether the two are one player |
| `can_see` | `(unit: Unit)` | vision | since 1.0 | whether its team sees the unit |
| `has_been_attacked_by` | `(player: Player)` | combat | since 1.0 | whether the side of `player` dealt damage to one of its units in the match |
| `has_perk` | `(id: text)`, `id` a perk | progression | since 1.0 | whether it has the perk `id` |
| `is_bot` | read | core | since 1.0 | whether a bot plays its slot: one held it as the match started, and no player took it since |
| `is_held` | read | core | since 1.0 | whether a player or a bot held its slot as the match started |
| `is_out` | read | core | since 1.0 | whether it is out of play, as the last tick's end derived it |
| `perk_points` | read | progression | since 1.0 | its unspent points to learn perks, which a player of a track of points has |
| `player_slot` | read | core | since 1.0 | its player slot's place, from 0 |
| `power_given` | read | production | since 1.0 | what its living, complete units give of power |
| `power_used` | read | production | since 1.0 | what its living, complete units take of power |
| `resource` | `(name: text)`, `name` a player resource | core | since 1.0 | the amount of the player resource `name` it holds, with the call's changes |
| `state` | read | core | since 1.0 | its script state, by name, as the mode's `[player_state]` declares it, which a call may write and read back |
| `supply_cap` | read | production | since 1.0 | what its living, complete units give of supply, at most the mode's `max` |
| `supply_used` | read | production | since 1.0 | what its living units and queued trains use of its supply |
| `team` | read, gives a team | core | since 1.0 | its team's name |
| `units` | read | core | since 1.0 | the living units it owns, by stable id |

## Unit

| Name | Form | Capability | Status | What it is |
| --- | --- | --- | --- | --- |
| `!=` | operator | core | since 1.0 | whether the two are two units |
| `==` | operator | core | since 1.0 | whether the two are one unit |
| `attack_range` | read | combat | since 1.0 | its attack's range |
| `attack_target` | read | combat | since 1.0 | the unit its attack aims at, `()` with none |
| `can_reach` | `(unit: Unit, range: Num)` | core | since 1.0 | whether `range` from the edge of its body reaches the other's, as a weapon's range and `nearest_visible` measure, boxes too |
| `can_see` | `(unit: Unit)` | vision | since 1.0 | whether its team sees the other unit |
| `has_destination` | read | navigation | since 1.0 | whether it has somewhere to walk to, which it drops as it arrives or gives up |
| `has_modifier` | `(id: text)`, `id` a modifier | stats | since 1.0 | whether it carries the modifier of the package that names the script |
| `has_tag` | `(tag: text)`, `tag` a tag | core | since 1.0 | whether it has the tag, of its type or a modifier |
| `id` | read | core | since 1.0 | its stable id, which names it from one call to the next, as a bot's memory keeps its units |
| `is_alive` | read | core | since 1.0 | whether it lives |
| `is_avatar` | read | core | since 1.0 | whether it is an avatar |
| `is_enemy_of` | `(unit: Unit)` | core | since 1.0 | whether its team may attack the other's, hostile or neutral |
| `is_garrison` | read | interaction | since 1.0 | whether its entry gives it its riders' side, as a garrison does; false for no container |
| `last_damaged_by` | read | combat | since 1.0 | the player whose side dealt the last damage it took, `()` before any or when that damage was of no player's side |
| `last_damaged_by_type` | read, gives a unit type | combat | since 1.0 | the unit type's name of the unit the last damage it took was from, `()` before any or when that damage was of no unit, or of one gone as it struck |
| `level` | read | stats | since 1.0 | its level |
| `load` | read | production | since 1.0 | the amount it carries, 0 with none |
| `modifier` | `(id: text)` or `(id: text, source: Unit)`, `id` a modifier | stats | since 1.0 | its instance of the modifier `id` of the package that names the script, to read or remove: the one from `source`, or the first, from no source before any, then by source; `()` with none |
| `node_amount` | read | production | since 1.0 | the amount it holds as a node, `()` when it is no node |
| `owner` | read | core | since 1.0 | its player, `()` with none |
| `params` | read | core | since 1.0 | its unit type's params, unresolved |
| `passengers` | read | interaction | since 1.0 | the stable ids of the units inside it, in the order they entered, none for no container; read as its riders are received |
| `path` | read, gives a path | navigation | since 1.0 | the name of the path it walks, `()` with none |
| `points` | read | progression | since 1.0 | its unspent points, which a unit with the `level` track has |
| `pool` | `(name: text)`, `name` a pool | stats | since 1.0 | the current amount of its pool `name` |
| `pool_max` | `(name: text)`, `name` a pool | stats | since 1.0 | the maximum of its pool `name` |
| `position` | read | core | since 1.0 | where it stands |
| `queue` | read, gives a list of unit type names | production | since 1.0 | the unit types its queue trains, first the one under way, none with no queue |
| `radius` | read | core | since 1.0 | its body's radius, 0 with no body, `()` for a box |
| `recent_attackers` | `(ms: ms)` | combat | since 1.0 | the living units that struck it within the last `ms`, rounded up to whole ticks |
| `room` | read | interaction | since 1.0 | the room its container has left, its network's for a network's, `()` for no container; read as its riders are received |
| `room_of` | `(rider: Unit)` | interaction | since 1.0 | the room `rider` would take of its container, as the container counts its riders, `()` when it is no container or `rider` rides nothing |
| `sight_range` | read | vision | since 1.0 | how far it sees, in meters on the ground plane, its stats applied, 0 for a unit of no sight |
| `site_progress` | read | production | since 1.0 | the share of its build's time its site reached, from 0 to 1, `()` when it is no site |
| `spawn_position` | read | core | since 1.0 | where it spawned, where it respawns; `()` with none |
| `stat` | `(name: text)`, `name` a stat | stats | since 1.0 | its value of a stat the mode declares |
| `state` | read | core | since 1.0 | its script state, by name, which a call may write and read back |
| `team` | read, gives a team | core | since 1.0 | its team's name |
| `track_level` | `(track: text)`, `track` a track | progression | since 1.0 | its level on `track`, one of its unit type's |
| `unit_type` | read, gives a unit type | core | since 1.0 | its unit type's name |
| `xp` | `(track: text)`, `track` a track | progression | since 1.0 | its experience on `track`, one of its unit type's |

## Vector

| Name | Form | Capability | Status | What it is |
| --- | --- | --- | --- | --- |
| `!=` | operator | core | since 1.0 | whether the two are two vectors |
| `*` | operator | core | since 1.0 | the vector scaled by a number, on either side |
| `+` | operator | core | since 1.0 | the sum of two vectors |
| `-` | operator | core | since 1.0 | the difference of two vectors |
| `==` | operator | core | since 1.0 | whether the two are one vector |
| `direction_to` | `(position: Vector)` | core | since 1.0 | the unit vector towards `position` in the map's metric, `()` for the same point |
| `distance_to` | `(position: Vector)` | core | since 1.0 | the distance to `position` in the map's metric |
| `is_within` | `(position: Vector, radius: Num)` | core | since 1.0 | whether `position` is within `radius` in the map's metric, exactly: the reach rule between two points, which have no bodies |
| `rotated` | `(degrees: Num)` | core | since 1.0 | the vector turned by `degrees` about the vertical, counter-clockwise seen from above |
| `x` | read | core | since 1.0 | its first component, across the ground |
| `y` | read | core | since 1.0 | its height |
| `z` | read | core | since 1.0 | its third component, across the ground |

## Engine enums

Each enum's module holds its members, and the function `named`, which gives the member a text names as data does; a member has `==`, `!=` and `to_string`, its name in data.

| Enum | Members |
| --- | --- |
| `UnitCommand` | `AttackMove`, `Guard`, `Sell` |
| `PerkBar` | `Dimmed`, `Hidden` |
| `Relation` | `Hostile`, `Neutral`, `Friendly` |
| `PathEnd` | `Start`, `End` |
| `FadeBlend` | `Add`, `Subtract`, `Multiply`, `Saturate` |
| `MinimapMark` | `Attack`, `Information` |
| `MixPart` | `Effects`, `Speech`, `Music` |

## Hooks

| Hook | Role | Capability | Status |
| --- | --- | --- | --- |
| `on_channel_tick(ctx, caster, target)` | action | abilities | since 1.0 |
| `on_end(ctx, caster, hit)` | action | core | since 1.0 |
| `on_hit(ctx, caster, target, hit)` | action | core | since 1.0 |
| `on_interrupt(ctx, caster, target)` | action | abilities | since 1.0 |
| `on_resolve(ctx, caster, target)` | action | abilities | since 1.0 |
| `on_attack(ctx, m, target)` | modifier | combat | since 1.0 |
| `on_attack_hit(ctx, m, d)` | modifier | combat | since 1.0 |
| `on_damage_taken(ctx, m, d)` | modifier | combat | since 1.0 |
| `on_interval(ctx, m)` | modifier | stats | since 1.0 |
| `on_kill(ctx, m, victim)` | modifier | combat | since 1.0 |
| `on_takedown(ctx, m, victim)` | modifier | combat | since 1.0 |
| `calc_damage(ctx, d)` | mode | combat | since 1.0 |
| `calc_heal(ctx, h)` | mode | combat | since 1.0 |
| `on_generate(ctx, region)` | mode | core | planned |
| `on_input(ctx, player, name, value)` | mode | core | since 1.0 |
| `on_level_up(ctx, unit, track, level)` | mode | progression | since 1.0 |
| `on_match_start(ctx)` | mode | core | since 1.0 |
| `on_path_end(ctx, unit, path)` | mode | navigation | since 1.0 |
| `on_player_join(ctx, player)` | mode | core | since 1.0 |
| `on_player_leave(ctx, player)` | mode | core | since 1.0 |
| `on_quest_stage(ctx, player, quest, stage)` | mode | quests | planned |
| `on_site_complete(ctx, unit)` | mode | production | since 1.0 |
| `on_system(ctx, units)` | mode | core | planned |
| `on_timer(ctx, name, data)` | mode | core | since 1.0 |
| `on_unit_death(ctx, unit, killer, assisters)` | mode | combat | since 1.0 |
| `on_unit_trained(ctx, unit, producer)` | mode | production | since 1.0 |
| `on_think(ctx, unit)` | AI | orders | since 1.0 |
| `on_bot_think(ctx)` | bot | core | since 1.0 |

## Tag properties

| Property | Status |
| --- | --- |
| `blocks = ["move"]` | since 1.0 |
| `blocks = ["use"]` | since 1.0 |
| `unselectable = true` | since 1.0 |
| `attackable = true` | since 1.0 |
| `immune = [tags]` | since 1.0 |
| `blocks = ["attack"]` | since 1.0 |
| `blocks = ["target"]` | since 1.0 |
| `blocks = ["damage"]` | since 1.0 |
| `hidden = true` | since 1.0 |
| `detects = true` | since 1.0 |
| `blocks = ["cast"]` | since 1.0 |
| `blocks = ["produce"]` | since 1.0 |
| `cleared = true` | since 1.0 |

## Data fields

### A unit type, `[units.<id>]`

| Field | Capability | Status |
| --- | --- | --- |
| `tags` | core | since 1.0 |
| `params` | core | since 1.0 |
| `state` | core | since 1.0 |
| `collision` | core | since 1.0 |
| `variations` | core | since 1.0 |
| `lifespan` | core | since 1.0 |
| `bounty` | core | since 1.0 |
| `income` | core | since 1.0 |
| `slots` | core | since 1.0 |
| `barred` | core | since 1.0 |
| `pools` | stats | since 1.0 |
| `stats` | stats | since 1.0 |
| `passive` | stats | since 1.0 |
| `upgrades` | stats | since 1.0 |
| `tracks` | progression | since 1.0 |
| `experience` | progression | since 1.0 |
| `combat` | combat | since 1.0 |
| `turret` | combat | since 1.0 |
| `barrels` | combat | since 1.0 |
| `second_life` | combat | since 1.0 |
| `undying` | combat | since 1.0 |
| `navigation` | navigation | since 1.0 |
| `deck` | navigation | since 1.0 |
| `trampled` | navigation | since 1.0 |
| `remains` | navigation | since 1.0 |
| `crush` | navigation | since 1.0 |
| `railcar` | navigation | since 1.0 |
| `topple` | navigation | since 1.0 |
| `flight` | navigation | since 1.0 |
| `locomotor` | navigation | since 1.0 |
| `vision` | vision | since 1.0 |
| `stealth` | vision | since 1.0 |
| `projectile` | projectiles | since 1.0 |
| `decoys` | projectiles | since 1.0 |
| `area` | areas | since 1.0 |
| `production` | production | since 1.0 |
| `spawns` | production | since 1.0 |
| `rebuild` | production | since 1.0 |
| `supply` | production | since 1.0 |
| `node` | production | since 1.0 |
| `drop_off` | production | since 1.0 |
| `limit` | production | since 1.0 |
| `sell` | production | since 1.0 |
| `repair` | production | since 1.0 |
| `drive` | production | since 1.0 |
| `driven` | production | since 1.0 |
| `flattens` | production | since 1.0 |
| `follow` | production | since 1.0 |
| `dock` | production | since 1.0 |
| `airfield` | airfields | since 1.0 |
| `sortie` | airfields | since 1.0 |
| `inventory` | items | since 1.0 |
| `shop` | items | since 1.0 |
| `use` | interaction | since 1.0 |
| `uses` | interaction | since 1.0 |
| `enter` | interaction | since 1.0 |
| `rides` | interaction | since 1.0 |
| `pickup` | interaction | since 1.0 |
| `orders` | orders | since 1.0 |
| `acquire` | orders | since 1.0 |
| `retaliate` | orders | since 1.0 |
| `wander` | orders | since 1.0 |

### `data/mode.toml`

| Field | Capability | Status |
| --- | --- | --- |
| `tags` | core | since 1.0 |
| `victory` | core | since 1.0 |
| `bounty` | core | since 1.0 |
| `tallies` | core | since 1.0 |
| `resources` | core | since 1.0 |
| `actions` | core | since 1.0 |
| `slots` | core | since 1.0 |
| `reach` | core | since 1.0 |
| `modifiers` | stats | since 1.0 |
| `stats` | stats | since 1.0 |
| `pools` | stats | since 1.0 |
| `tracks` | progression | since 1.0 |
| `perks` | progression | since 1.0 |
| `experience` | progression | since 1.0 |
| `combat` | combat | since 1.0 |
| `navigation` | navigation | since 1.0 |
| `supply` | production | since 1.0 |
| `power` | production | since 1.0 |
| `limits` | production | since 1.0 |
| `items` | items | since 1.0 |
| `guard` | orders | since 1.0 |
| `hunt` | orders | since 1.0 |
| `target_priority` | orders | since 1.0 |
| `retaliation` | orders | since 1.0 |
| `wander` | orders | since 1.0 |
| `stances` | orders | since 1.0 |
| `scatter` | orders | since 1.0 |
| `group_offset` | orders | since 1.0 |
| `beacons` | orders | since 1.0 |
| `name` | core | since 1.0 |
| `choices` | core | since 1.0 |
| `inputs` | core | since 1.0 |
| `timers` | core | since 1.0 |
| `sounds` | core | since 1.0 |
| `music` | core | since 1.0 |
| `captions` | core | since 1.0 |
| `marker_params` | core | since 1.0 |
| `marker_tags` | core | since 1.0 |
| `state_version` | core | planned |
| `state` | core | since 1.0 |
| `player_state` | core | since 1.0 |
| `params` | core | since 1.0 |
| `options` | core | since 1.0 |
| `teams` | core | since 1.0 |
| `relations` | core | since 1.0 |
| `players` | core | since 1.0 |
| `saves` | core | since 1.0 |
| `visibility` | core | since 1.0 |
| `scripts` | core | since 1.0 |
| `defaults` | core | since 1.0 |

### A unit type's `collision`

| Field | Capability | Status |
| --- | --- | --- |
| `radius` | core | since 1.0 |
| `box` | core | since 1.0 |
| `height` | core | since 1.0 |
| `layer` | core | since 1.0 |

### A unit type's `lifespan`

| Field | Capability | Status |
| --- | --- | --- |
| `ms` | core | since 1.0 |

### A tag's properties, `[tags.<name>]`

| Field | Capability | Status |
| --- | --- | --- |
| `blocks` | core | since 1.0 |
| `hidden` | core | since 1.0 |
| `detects` | core | since 1.0 |
| `cleared` | core | since 1.0 |
| `unselectable` | core | since 1.0 |
| `attackable` | core | since 1.0 |
| `immune` | core | since 1.0 |

### An effect of an action's `on_resolve`, `on_hit` or `on_end`

| Field | Capability | Status |
| --- | --- | --- |
| `spawn` | core | since 1.0 |
| `remove` | core | since 1.0 |
| `replace` | core | since 1.0 |
| `end_tethered` | core | since 1.0 |
| `first` | core | since 1.0 |
| `nearest` | core | since 1.0 |
| `to` | core | since 1.0 |
| `loot` | core | planned |
| `noise` | core | planned |
| `modifier` | stats | since 1.0 |
| `purge` | stats | since 1.0 |
| `restore` | stats | since 1.0 |
| `xp` | progression | since 1.0 |
| `perk` | progression | since 1.0 |
| `damage` | combat | since 1.0 |
| `attack` | combat | since 1.0 |
| `detonate` | combat | since 1.0 |
| `disarm` | combat | since 1.0 |
| `respond` | combat | since 1.0 |
| `kill` | combat | since 1.0 |
| `heal` | combat | since 1.0 |
| `move` | navigation | since 1.0 |
| `disguise` | vision | since 1.0 |
| `land` | areas | since 1.0 |
| `recharge` | abilities | since 1.0 |
| `outage` | production | since 1.0 |
| `run` | airfields | since 1.0 |
| `clear` | interaction | since 1.0 |
| `capture` | interaction | since 1.0 |
| `sweep` | orders | since 1.0 |
| `withdraw` | orders | since 1.0 |
| `resource` | core | since 1.0 |
| `steal` | core | since 1.0 |
| `bounty_share` | core | since 1.0 |

### An action, `[actions.<id>]`

| Field | Capability | Status |
| --- | --- | --- |
| `name` | core | since 1.0 |
| `script` | core | since 1.0 |
| `targeting` | core | since 1.0 |
| `when` | core | since 1.0 |
| `range` | core | since 1.0 |
| `min_range` | core | since 1.0 |
| `clear_line` | core | since 1.0 |
| `cooldown_ms` | core | since 1.0 |
| `cost` | core | since 1.0 |
| `windup_ms` | core | since 1.0 |
| `clamp_to_range` | core | since 1.0 |
| `trips` | core | since 1.0 |
| `toggle` | core | since 1.0 |
| `channel` | core | since 1.0 |
| `hold` | core | since 1.0 |
| `charges` | core | since 1.0 |
| `charging` | core | since 1.0 |
| `passive` | core | since 1.0 |
| `cooldown_holder` | core | since 1.0 |
| `cooldown_of` | core | since 1.0 |
| `starts_cooling` | core | since 1.0 |
| `cooldown_waits` | core | since 1.0 |
| `public` | core | since 1.0 |
| `params` | core | since 1.0 |
| `on_resolve` | core | since 1.0 |
| `on_hit` | core | since 1.0 |
| `on_end` | core | since 1.0 |
| `on_channel_tick` | core | since 1.0 |
| `delivery` | core | since 1.0 |
| `kind` | core | since 1.0 |
| `rate` | combat | since 1.0 |
| `rate_bonus` | combat | since 1.0 |
| `damage` | combat | since 1.0 |
| `damage_bonus` | combat | since 1.0 |
| `range_bonus` | combat | since 1.0 |
| `damage_kind` | combat | since 1.0 |
| `death_kind` | combat | since 1.0 |
| `prefers` | combat | since 1.0 |
| `amount` | combat | since 1.0 |
| `period_ms` | combat | since 1.0 |
| `period_ms_max` | combat | since 1.0 |
| `clip` | combat | since 1.0 |
| `splash` | combat | since 1.0 |
| `scatter` | combat | since 1.0 |
| `pattern` | combat | since 1.0 |
| `pitch_deg` | combat | since 1.0 |
| `speed` | combat | since 1.0 |
| `streak` | combat | since 1.0 |
| `pre_attack` | combat | since 1.0 |
| `aim_deg` | combat | since 1.0 |
| `assist` | combat | since 1.0 |
| `suicide` | combat | since 1.0 |
| `unit_type` | production | since 1.0 |
| `requires` | production | since 1.0 |
| `at_place` | production | since 1.0 |
| `construct` | production | since 1.0 |
| `start` | production | since 1.0 |
| `start_life` | production | since 1.0 |
| `cancel_refund` | production | since 1.0 |
| `placement` | production | since 1.0 |
| `life_ms` | production | since 1.0 |
| `resource` | production | since 1.0 |
| `take` | production | since 1.0 |
| `unit` | production | since 1.0 |
| `bounce` | production | since 1.0 |
| `deliver_ms` | production | since 1.0 |
| `bonus` | production | since 1.0 |
| `regroup` | production | since 1.0 |

### An action's `kind`

| Field | Capability | Status |
| --- | --- | --- |
| `interval` | stats | since 1.0 |
| `start` | stats | since 1.0 |
| `attack` | combat | since 1.0 |
| `death` | combat | since 1.0 |
| `crush` | navigation | since 1.0 |
| `cast` | abilities | since 1.0 |
| `train` | production | since 1.0 |
| `research` | production | since 1.0 |
| `build` | production | since 1.0 |
| `gather` | production | since 1.0 |
| `drop` | airfields | since 1.0 |
| `use` | interaction | since 1.0 |
| `enter` | interaction | since 1.0 |
| `pickup` | interaction | since 1.0 |

### A modifier, `[modifiers.<id>]`

| Field | Capability | Status |
| --- | --- | --- |
| `script` | stats | since 1.0 |
| `duration_ms` | stats | since 1.0 |
| `interval_ms` | stats | since 1.0 |
| `interval_revival` | stats | since 1.0 |
| `interval_action` | stats | since 1.0 |
| `start_action` | stats | since 1.0 |
| `expire_action` | stats | since 1.0 |
| `stacks_expire_ms` | stats | since 1.0 |
| `reapply` | stats | since 1.0 |
| `held_sources` | stats | since 1.0 |
| `max_stacks` | stats | since 1.0 |
| `stats` | stats | since 1.0 |
| `tags` | stats | since 1.0 |
| `shield` | stats | since 1.0 |
| `aura` | stats | since 1.0 |
| `affects` | stats | since 1.0 |
| `player` | stats | since 1.0 |
| `params` | stats | since 1.0 |
| `given` | stats | since 1.0 |
| `state` | stats | since 1.0 |

### A modifier's `aura`

| Field | Capability | Status |
| --- | --- | --- |
| `radius` | stats | since 1.0 |
| `affects` | stats | since 1.0 |
| `spares_source` | stats | since 1.0 |
| `modifier` | stats | since 1.0 |

### A track, `[tracks.<name>]`

| Field | Capability | Status |
| --- | --- | --- |
| `levels` | progression | since 1.0 |
| `level` | progression | since 1.0 |
| `holder` | progression | since 1.0 |
| `modifiers` | progression | since 1.0 |
| `points` | progression | since 1.0 |
| `scale` | progression | since 1.0 |

### A perk, `[perks.<name>]`

| Field | Capability | Status |
| --- | --- | --- |
| `cost` | progression | since 1.0 |
| `requires` | progression | since 1.0 |
| `track` | progression | since 1.0 |
| `level` | progression | since 1.0 |
| `modifier` | progression | since 1.0 |

### The mode's `[combat]`

| Field | Capability | Status |
| --- | --- | --- |
| `damage_kinds` | combat | since 1.0 |
| `death_kinds` | combat | since 1.0 |
| `assist_window_ms` | combat | since 1.0 |
| `attackers_ms` | combat | since 1.0 |
| `life` | combat | since 1.0 |
| `leech` | combat | since 1.0 |
| `heal_scale` | combat | since 1.0 |
| `damage_scale` | combat | since 1.0 |
| `struck` | combat | since 1.0 |
| `target_modifiers` | combat | since 1.0 |
| `armors` | combat | since 1.0 |

### The mode's `[combat] leech`

| Field | Capability | Status |
| --- | --- | --- |
| `attack` | combat | since 1.0 |
| `other` | combat | since 1.0 |

### A unit type's `combat`

| Field | Capability | Status |
| --- | --- | --- |
| `on_death` | combat | since 1.0 |
| `armor` | combat | since 1.0 |
| `armors` | combat | since 1.0 |
| `deaths` | combat | since 1.0 |
| `pulses` | combat | since 1.0 |
| `defenses` | combat | since 1.0 |
| `mine` | combat | since 1.0 |
| `responses` | combat | since 1.0 |
| `assists` | combat | since 1.0 |
| `struck` | combat | since 1.0 |
| `deploy` | combat | since 1.0 |

### A unit type's `turret`

| Field | Capability | Status |
| --- | --- | --- |
| `turn_rate` | combat | since 1.0 |
| `tolerance_deg` | combat | since 1.0 |
| `slot` | combat | since 1.0 |
| `places` | combat | since 1.0 |
| `pivot` | combat | since 1.0 |
| `pitch` | combat | since 1.0 |
| `sweeps` | combat | since 1.0 |

### The mode's `[navigation]`

| Field | Capability | Status |
| --- | --- | --- |
| `layers` | navigation | since 1.0 |
| `surfaces` | navigation | since 1.0 |
| `spawn_tags` | navigation | since 1.0 |
| `moves` | navigation | since 1.0 |
| `crossing` | navigation | since 1.0 |
| `passing` | navigation | since 1.0 |
| `landing` | navigation | since 1.0 |
| `deck` | navigation | since 1.0 |
| `room` | navigation | since 1.0 |

### A unit type's `vision`

| Field | Capability | Status |
| --- | --- | --- |
| `sight_range` | vision | since 1.0 |
| `watch_range` | vision | since 1.0 |
| `detect_range` | vision | since 1.0 |
| `detects` | vision | since 1.0 |
| `shown` | vision | since 1.0 |
| `spies` | vision | since 1.0 |

### An action's `delivery`

| Field | Capability | Status |
| --- | --- | --- |
| `projectile` | projectiles | since 1.0 |
| `count` | projectiles | since 1.0 |
| `spread_deg` | projectiles | since 1.0 |
| `area` | areas | since 1.0 |

### A unit type's `projectile`

| Field | Capability | Status |
| --- | --- | --- |
| `speed` | projectiles | since 1.0 |
| `width` | projectiles | since 1.0 |
| `range` | projectiles | since 1.0 |
| `homing` | projectiles | since 1.0 |
| `stop_on_hit` | projectiles | since 1.0 |
| `once_per_cast` | projectiles | since 1.0 |
| `hits` | projectiles | since 1.0 |
| `gravity` | projectiles | planned |
| `curve` | projectiles | since 1.0 |
| `steer` | projectiles | since 1.0 |
| `fall` | projectiles | since 1.0 |

### A unit type's `area`

| Field | Capability | Status |
| --- | --- | --- |
| `radius` | areas | since 1.0 |
| `delay_ms` | areas | since 1.0 |
| `duration_ms` | areas | since 1.0 |
| `affects` | areas | since 1.0 |
| `inside` | areas | since 1.0 |

### An area's `inside`

| Field | Capability | Status |
| --- | --- | --- |
| `self` | areas | since 1.0 |
| `allies` | areas | since 1.0 |
| `enemies` | areas | since 1.0 |

### A unit type's `production`

| Field | Capability | Status |
| --- | --- | --- |
| `queue` | production | since 1.0 |
| `exit` | production | since 1.0 |
| `rally` | production | since 1.0 |
| `gathers` | production | since 1.0 |
| `free` | production | since 1.0 |
| `places` | production | since 1.0 |
| `doors` | production | since 1.0 |

### A unit type's `supply`

| Field | Capability | Status |
| --- | --- | --- |
| `cost` | production | since 1.0 |
| `provides` | production | since 1.0 |

### The mode's `[supply]`

| Field | Capability | Status |
| --- | --- | --- |
| `max` | production | since 1.0 |

### The mode's `[power]`

| Field | Capability | Status |
| --- | --- | --- |
| `stat` | production | since 1.0 |
| `short` | production | since 1.0 |
| `speed` | production | since 1.0 |

### The mode's `[power] speed`

| Field | Capability | Status |
| --- | --- | --- |
| `penalty` | production | since 1.0 |
| `min` | production | since 1.0 |
| `max` | production | since 1.0 |
| `empty` | production | since 1.0 |
| `slows` | production | since 1.0 |

### A train's `requires`

| Field | Capability | Status |
| --- | --- | --- |
| `units` | production | since 1.0 |
| `modifiers` | production | since 1.0 |

### A unit type's `node`

| Field | Capability | Status |
| --- | --- | --- |
| `resource` | production | since 1.0 |
| `amount` | production | since 1.0 |
| `empty` | production | since 1.0 |
| `dock` | production | since 1.0 |
| `waiting` | production | since 1.0 |
| `cripple` | production | since 1.0 |

### A unit type's `drop_off`

| Field | Capability | Status |
| --- | --- | --- |
| `resources` | production | since 1.0 |
| `dock` | production | since 1.0 |

### An item type, `[items.<id>]`

| Field | Capability | Status |
| --- | --- | --- |
| `name` | items | since 1.0 |
| `cost` | items | since 1.0 |
| `components` | items | since 1.0 |
| `stack` | items | since 1.0 |
| `uses` | items | since 1.0 |
| `modifiers` | items | since 1.0 |
| `action` | items | since 1.0 |

### A unit type's `inventory`

| Field | Capability | Status |
| --- | --- | --- |
| `slots` | items | since 1.0 |
| `kind` | items | since 1.0 |

### A unit type's `shop`

| Field | Capability | Status |
| --- | --- | --- |
| `items` | items | since 1.0 |
| `resource` | items | since 1.0 |
| `reach` | items | since 1.0 |
| `buyers` | items | since 1.0 |
| `sell_share` | items | since 1.0 |

### A use of a unit type's `use`

| Field | Capability | Status |
| --- | --- | --- |
| `action` | interaction | since 1.0 |
| `users` | interaction | since 1.0 |
| `open` | interaction | since 1.0 |

### A unit type's `uses`

| Field | Capability | Status |
| --- | --- | --- |
| `kind` | interaction | since 1.0 |

### A unit type's `orders`

| Field | Capability | Status |
| --- | --- | --- |
| `ai` | orders | since 1.0 |
| `think_ms` | orders | since 1.0 |

### A choice, `[choices.<name>]`

| Field | Capability | Status |
| --- | --- | --- |
| `name` | core | since 1.0 |
| `offers` | core | since 1.0 |
| `unique` | core | since 1.0 |
| `count` | core | since 1.0 |
| `slot` | core | since 1.0 |
| `values` | core | since 1.0 |

### A slot kind, `[[slots]]`

| Field | Capability | Status |
| --- | --- | --- |
| `name` | core | since 1.0 |
| `ranks` | core | since 1.0 |
| `levels` | core | since 1.0 |

### A team, `[teams.<team>]`

| Field | Capability | Status |
| --- | --- | --- |
| `name` | core | since 1.0 |

### A pair of teams, `[[relations]]`

| Field | Capability | Status |
| --- | --- | --- |
| `teams` | core | since 1.0 |
| `relation` | core | since 1.0 |
| `back` | core | since 1.0 |
| `vision` | core | since 1.0 |

### The mode's `[players]`

| Field | Capability | Status |
| --- | --- | --- |
| `late_join` | core | since 1.0 |
| `bot_takeover` | core | since 1.0 |
| `leaver` | core | since 1.0 |
| `control` | core | since 1.0 |

### The mode's `[saves]`

| Field | Capability | Status |
| --- | --- | --- |
| `by` | core | since 1.0 |
| `autosave_ms` | core | since 1.0 |

### An option, `[options.<name>]`

| Field | Capability | Status |
| --- | --- | --- |
| `values` | core | since 1.0 |
| `default` | core | since 1.0 |

### The mode's `[victory]`

| Field | Capability | Status |
| --- | --- | --- |
| `counts` | core | since 1.0 |
| `defeat` | core | since 1.0 |

### The mode's `[bounty]`

| Field | Capability | Status |
| --- | --- | --- |
| `killer` | core | since 1.0 |
| `victim` | core | since 1.0 |
| `share` | core | since 1.0 |

### A unit type's `bounty`

| Field | Capability | Status |
| --- | --- | --- |
| `resource` | core | since 1.0 |
| `amount` | core | since 1.0 |
| `cost` | core | since 1.0 |
