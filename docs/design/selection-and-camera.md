# Selection and camera

A slice's proposal, R1a of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish selects and finds units with the original's keys:

- control groups: Ctrl+n makes one, n selects it, a second n centers on it, Shift+n adds it, Alt+n views it;
- select all (Q), all aircraft (W) and matching units (E), on the screen first and then across the map;
- the next and previous unit (Ctrl+Right, Ctrl+Left) and worker (Ctrl+Up, Ctrl+Down);
- the idle worker's button, and Ctrl+I;
- the hero (Ctrl+H);
- the command center's view (H);
- eight saved views: Ctrl+F1 to F8 save, F1 to F8 return.

Its plan is `.notes/PLAN.md`'s Selection and camera; its facts are [Zero Hour's selection keys](../research/zero-hour-selection-keys.md). When the slice ends, its lasting decisions fold in, and this document goes:

- the client's into `02-engine-core.md`, beside A selection of the player's own units and Keys are the mode's data;
- the import's and its losses into `09-zero-hour.md`.

## Decisions

### The keys

- **The selection's and the camera's keys are acts of the keys file.** `client/keys.toml` gains one chord list for each of:
  - select army, select aircraft, select matching;
  - next unit, previous unit, next worker, previous worker;
  - idle worker, select hero, view base.

  It also gains rows by slot, as `cast` is, for the groups' make, select, add and view and the views' save and recall. A row's slot is its group's or its view's number, so a mode has as many groups as its rows give. The engine's own keys give these none, as a MOBA has no groups and its items take the digits. A mode turns them on in its file. Refused: the original's fixed ten groups and eight views, a constant of one game.
- **A chord does one act.** A keys file whose chords, across every act and row, after the engine's fill the fields it leaves out, give one chord to two acts fails to read, naming the chord. Refused: an order of the acts that settles a pair, a rule no one sees in the file.
- **An act's key beats a panel button's.** A chord the keys file gives an act is the act's. The panel presses no button by that key, as `MetaEventTranslator` destroys a mapped key before `HotKeyTranslator` reads it, so E selects matching units over the 11 buttons the original also cannot press by E. 02-engine-core.md's A key presses a shown button now holds it, where the panel's key won. Refused: the panel's key first, under which a Zero Hour player's E pressed a button where the original selects matching units.

### Groups and views

- **Groups and saved views are the client's.** A group is a list of the player's units the client keeps, set by its make and read by its select. An order to the selection goes as every order does, its select naming its units ([Control](04-capabilities/control.md)). OpenRA's control groups and Spring's group handler are the client's too, and send nothing. Refused: groups as the players' state set by a command, as Zero Hour's hotkey squads and StarCraft II's control group events are. The sim reads no group, so the command would log every key press of the match for nothing an order does not already carry. The client's groups are lost when it leaves and joins again.
- **A unit is in one group.** A make empties its group, takes each of the selection's units out of any other group, and adds it. An empty selection empties the group, as `Player::processCreateTeamGameMessage` does. A unit the client no longer holds, or that its player sold or lost, leaves its group, as OpenRA's tick drops it. A rider stays in its group and is not selected while it rides, as the selection holds no rider.
- **A select replaces, an add adds, a view looks.**
  - A select selects the group's units alone, with the select voice; a group of no unit leaves the selection, as a click on none does, where the original empties it.
  - An add adds them with no voice. It first drops a selection of a unit that does not walk, and the whole selection when the group's first unit does not walk, as the original drops a structure.
  - A view centers the camera on the group and leaves the selection.
  - A select or an add of the same group again within the press's double click time centers the camera on the group, selecting again only when not every unit of the group is selected.

  This is `SelectionTranslator::onMetaSelectTeam`, `onMetaAddTeam` and `onMetaViewTeam` with TheSuperHackers' fix.
- **A group centers on its newest unit,** the one of the highest stable id, as the original centers on its squad's last.
- **A view is the camera's pose.** A save keeps the rig's pivot, yaw, pitch and height; a recall sets them back within the rig's limits, as `ViewLocation` keeps position, angle, pitch and zoom. A recall of a view never saved does nothing.

### What the keys select

- **The mode names what each key takes.** A new `client/selecting.toml` gives a filter of the match's tags for each of these:
  - the army, which select army takes;
  - the aircraft;
  - the workers, which next and previous worker and the idle worker take;
  - the heroes;
  - the bases, a list of tiers as the picking's: view base takes the first unit of the first tier that holds one.

  Each is resolved against the match's tags at the load, as `client/picking.toml`'s tiers are. An act whose filter the file leaves out logs at the load and does nothing. Practice: StarCraft II's select army and idle worker, Warcraft III's hero keys, each a set the game's data defines. Refused: the engine naming army, worker or hero, which a mode of no workers would not want; Zero Hour's `KindOf` in the engine.
- **A key's set is the player's own units in the world.** Every act takes the player's own units, not riders, not sold, as a click takes them. Select army and select aircraft start from an empty selection when the selection holds a unit their filter does not take, as the original's 1.03 fix clears it.
- **The screen first, then the map.** Select army, select aircraft and select matching add the units of their set that the screen shows and that are not selected. When the screen adds none, they add those across the map, as `InGameUI::selectAllUnitsByType` and `selectUnitsMatchingCurrentSelection` do. Select matching takes the types of the selection's units that walk, as a double click takes a type, with no voice; the others answer with the select voice.
- **Next and previous go by stable id.** Next unit takes the player's walking unit of the least stable id above the selection's first, wrapping, and the least with nothing selected. Previous goes down, from the greatest. Next and previous worker do the same among the workers, walking or not. Each selects the unit alone, with its voice, and centers the camera on it. The original steps through its drawables in creation order, which stable ids keep.
- **The hero and the base.**
  - Select hero selects the player's hero of the least stable id, or the container it rides, and centers on it.
  - View base centers on the first unit of the bases' first tier that holds one, by the least stable id, and leaves the selection.
- **An idle worker is production's idle.** A worker is idle when production's `Activity` of the parts its owner's client holds is `Idle`: no action under way, no destination, no gather or build order. That is the original's `ai->isIdle()` of its dozer state. `AtWork`, the server's alone, holds only while a build order does, so the client's parts give the same answer. Refused: an idle list sent by the server, a second copy of what the client derives.
- **The idle worker key and button take the next idle worker.**
  - With one unit selected, it takes the idle worker of the least stable id above it, wrapping.
  - Otherwise, it takes the least, or the container the worker rides.
  - It selects it alone, with its voice, and centers on it.

  The HUD shows a button with the count of idle workers, dimmed at 0, which a click presses, as StarCraft II's idle worker button counts them. The original's art and place come with R26's control bar.

### The import

- **The import writes the original's key map.** It reads `Data\<language>\CommandMap.ini`, then `Data\INI\CommandMap.ini` over it, as `GameEngine::init` loads them. It writes each block of a selection's or a view's event and `STOP` as its act's chord, its `Modifiers` as the chord's.
  - Blocks not `UseableIn = GAME`, or of a transition other than `DOWN`, are passed over.
  - The engine's camera keys stay, as they hold the original's keypad keys.
  - The idle worker, which no block maps, takes TheSuperHackers' Ctrl+I (`MetaMap::generateMetaMap`).

  Refused: the engine's keys, today's, under which Q cast and 1 used an item in Zero Hour.
- **A map the keys file cannot hold fails the import.** A row whose group or view the map leaves unmapped before one it maps, or keys that give one chord twice, fail it, naming the event or the chord, as a row has no empty slot and a chord does one act. Refused: ending the row at its gap, or dropping a repeated chord, which would lose keys the player set without a word.
- **The engine's acts the game lacks.** The game has no avatar, no inventory and no shop, so cast, learn, items and shop get none. An engine act the original has no event for keeps the engine's key, unless a chord the import writes or a panel button's key takes it, and then takes that key with Shift:
  - save goes to Shift+F5, as F5 recalls a view;
  - perks go to Shift+G, as 34 buttons take G.

  Each later slice that converts an event applies the same rule; Space stays the pause until R26 converts the radar event. Refused: keys of the import's own choosing, a second convention beside the engine's.
- **The import tags what the keys select.** It reads `KindOf`'s `HERO`, `HARVESTER`, `IGNORES_SELECT_ALL` and `COMMANDCENTER` beside `DOZER`, and gives them as tags the rules package declares: `hero`, `harvester`, `ignores_select_all`, `command_center` and `dozer`. It writes `selecting.toml`:
  - the army: all units not of `structure`, `dozer`, `harvester` or `ignores_select_all`;
  - the aircraft: those of `aircraft`, not of the three;
  - the workers: `dozer`;
  - the heroes: `hero`;
  - the bases: `command_center`, then `structure`.

  A container whose `AllowInsideKindOf` or `ForbidInsideKindOf` names one of these kinds converts by the same tags, where it was dropped as of a kind of no tag.

## Losses

- **The most expensive structure.** With no command center, view base takes the player's structure of the least stable id, where the original takes its most expensive; the client holds no type's cost.
- **The idle worker's order.** The idle worker key steps by stable id, where the original steps in the order its workers fell idle.
- **The idle worker's button.** It is a plain button that shows a count, where the original's is its side's image, lit or dark, and shows none; R26 takes it.
- **Messages.** No message tells that a set was selected across the screen or the map, or that a view was saved (`GUI:SelectedAcrossScreen`, `GUI:BookmarkXSet`); R26 takes the HUD's messages.
- **The other events of the map.** Scatter, formation, force-fire, waypoints and the held modifiers go with R1b. The radar event, beacons, chat, diplomacy, the options, the control bar's toggle, the screenshot and the cheer go with R25 and R26.

## Checks

Each check states exact values, hand-computed in its test.

- The keys file's tests:
  - A file of the new acts and rows reads and writes back.
  - The engine's own keys give the new ones none.
  - A file that gives Digit1 to `group_select`'s first slot and leaves `items` the engine's fails, naming Digit1.
  - A chord in two rows fails, and so does one in an act and a row.
- The input map's tests:
  - Ctrl+1 is the first group's make and not its select.
  - A plain chord an act gives is bound, and a panel of a button of that key presses nothing while the act does.
  - A key no act gives still presses its button.
- The client's tests, of a test app of units of known ids, types and tags:
  - **Groups.** A make of units 3 and 5 into group 1, then of 5 into group 2, leaves group 1 holding 3 alone; a make with nothing selected empties it.
  - A select replaces the selection; a second within the double click time centers on the group's greatest id and selects nothing new, and one 0.501 s after selects again.
  - An add of a group to a selection of a building drops the building.
  - A sold or despawned unit leaves its group, and a rider stays and is not selected.
  - **Views.** A view saved at one pose and recalled after the camera moved gives that pose.
  - **The sets.** Select army takes the shown units of its filter, not a dozer, a harvester, a structure or a rider. With all of them selected, it takes the map's. A selection of a dozer starts it empty.
  - Select matching of a selected tank adds the tanks on the screen, then the map's.
  - **Stepping.** Next unit from unit 5, among walking units 2, 5 and 9, takes 9, then 2. Previous from nothing takes 9.
  - Next worker steps only through the workers.
  - Select hero of a riding hero selects its container.
  - View base centers on the command center, and with none on the structure of the least id.
  - **Idle workers.** A worker with a destination is not idle, and one with none, no action and no order is. The idle key from a selected idle worker takes the next, wrapping, and the button's count is the number of idle workers.
- The import's tests:
  - A `CommandMap.ini` of a block ending with `END`, of `SHIFT_CTRL` and of an `UP` transition writes the chords computed.
  - The language's file is read before `Data\INI\`'s, which overwrites the keys it gives.
  - The written keys file reads: save on Shift+F5, perks on Shift+G, cast, items and shop empty, idle worker on Ctrl+I.
  - `AmericaVehicleDozer` takes `dozer`, `GLAInfantryWorker` `dozer` and `harvester`, `AmericaInfantryColonelBurton` `hero`, `AmericaCommandCenter` `command_center`, and `AmericaInfantryPilot` `ignores_select_all`.
- The Zero Hour check passes, its golden moved by the game package's fingerprint alone.
- In the client, a player of Tournament Desert as America against a bot:
  - makes a group of two Rangers on 1 and selects it by 1, centers on it by 1 again and views it by Alt+1;
  - selects all its units by Q, its Comanche by W and every Ranger by E;
  - steps through its dozers by Ctrl+Up and finds an idle one by its button;
  - selects Colonel Burton by Ctrl+H;
  - returns to its command center by H;
  - saves a view on Ctrl+F1 and returns to it by F1.
