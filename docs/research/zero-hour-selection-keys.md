# Zero Hour's selection keys

How Zero Hour maps its keys and what each selection and camera key does, how other engines keep control groups, and what the engine holds of it. Read on 11 December 2026 from these sources:

- the install's `EnglishZH.big`, `W3DEnglishZH.big` and `INIZH.big` (`CommandMap.ini`, `ControlBarScheme.ini`, `Object/*.ini`);
- [GeneralsX](https://github.com/fbraz3/GeneralsX) at `0e79905d1`: `MetaEvent.cpp`, `HotKey.cpp`, `SelectionXlat.cpp`, `CommandXlat.cpp`, `LookAtXlat.cpp`, `InGameUI.cpp`, `Player.cpp`, `DozerAIUpdate.cpp`, `GameEngine.cpp`, `Object.cpp`;
- OpenRA's `ControlGroups.cs`, Spring's `GroupHandler.cpp` and Blizzard's `s2protocol`;
- the engine's code.

## The key map

- **Two files, the language's first.** `GameEngine::init` loads `Data\<language>\CommandMap.ini`, then `Data\INI\CommandMap.ini` over it; a block for a meta event already read overwrites the fields it gives (`MetaMap::getMetaMapRec`). The install's `Data\INI\CommandMap.ini` (`INIZH.big`) holds only a comment. Both `EnglishZH.big` and `W3DEnglishZH.big` hold `Data\English\CommandMap.ini`; they differ by two blank lines.
- **A block per event.** A block `CommandMap <EVENT>` gives:
  - `Key`, as `KEY_Q`, `KEY_F1` or `KEY_KP5`;
  - `Modifiers`: `NONE`, `CTRL`, `ALT`, `SHIFT`, or a joined pair or triple, as `SHIFT_CTRL`;
  - `Transition`: `DOWN` or `UP`;
  - `UseableIn`: `GAME`, `SHELL` or `OBSERVER`;
  - `Category`, `Description` and `DisplayName`, for the options screen.

  Its end is `End` or `END`; `SELECT_ALL`'s and `SELECT_ALL_AIRCRAFT`'s blocks end with `END`.
- **Names are a closed list.** `Key`, `Modifiers` and `Transition` take one name of `KeyNames`, `ModifierNames` and `TransitionNames`, of either case, as `Down`, which the install's `TAKE_SCREENSHOT` writes; `UseableIn` takes names of `SHELL`, `GAME` and `OBSERVER`. Another name throws (`INI::parseLookupList`, `INI::scanIndexList`), and so does an event `GameMessageMetaTypeNames` lacks (`MetaMap::parseMetaMap`). `ModifierNames` lists `SHIFT_CTRL`, never `CTRL_SHIFT`.
- **A key's modifiers match exactly.** `MetaEventTranslator` turns a key whose transition and modifiers match a block into that block's event and destroys the key's message (`MetaEvent.cpp:592`, `:643`).
- **A map key beats a panel button's key.** `MetaEventTranslator` runs before `HotKeyTranslator` and destroys the key it maps, so `HotKeyManager::executeHotKey` never sees it. A control bar button whose label's mnemonic is a mapped key, as E (`SELECT_MATCHING_UNITS`), cannot be pressed by its key. The imported panel holds 11 buttons on E, 6 on X and 19 on S (read from the imported package's looks).
- **Defaults TheSuperHackers add.** `MetaMap::generateMetaMap` maps an event that no file maps, among them:
  - `SELECT_NEXT_IDLE_WORKER` to Ctrl+I;
  - `TOGGLE_PAUSE_ALT` to Shift+P;
  - `INCREASE_LOGIC_TIME_SCALE` and `DECREASE_LOGIC_TIME_SCALE` to Shift+Ctrl with the keypad's plus and minus;
  - `TAKE_SCREENSHOT_PNG` to Ctrl+F12.

  They leave `SELECT_ALL_AIRCRAFT` unmapped in Generals "because it will cause key mapping conflicts with original game languages".

### The English map

Every block of `Data\English\CommandMap.ini`, all `UseableIn = GAME` and `Transition = DOWN` but where noted:

| Event | Key |
| --- | --- |
| `CREATE_TEAM0`–`9` | Ctrl+0 to 9 |
| `SELECT_TEAM0`–`9` | 0 to 9 |
| `ADD_TEAM0`–`9` | Shift+0 to 9 |
| `VIEW_TEAM0`–`9` | Alt+0 to 9 |
| `SAVE_VIEW1`–`8` | Ctrl+F1 to F8 |
| `VIEW_VIEW1`–`8` | F1 to F8 |
| `SELECT_ALL` | Q |
| `SELECT_ALL_AIRCRAFT` | W |
| `SELECT_MATCHING_UNITS` | E |
| `SELECT_NEXT_UNIT`, `SELECT_PREV_UNIT` | Ctrl+Right, Ctrl+Left |
| `SELECT_NEXT_WORKER`, `SELECT_PREV_WORKER` | Ctrl+Up, Ctrl+Down |
| `SELECT_HERO` | Ctrl+H |
| `VIEW_COMMAND_CENTER` | H |
| `VIEW_LAST_RADAR_EVENT` | Space |
| `SCATTER` | X |
| `STOP` | S |
| `CREATE_FORMATION` | Ctrl+F |
| `CHAT_ALLIES`, `CHAT_EVERYONE` | Backspace, Enter |
| `DIPLOMACY` | Tab |
| `PLACE_BEACON`, `DELETE_BEACON` | Ctrl+B, Delete |
| `OPTIONS` | Escape |
| `TOGGLE_CONTROL_BAR` | F9 |
| `TAKE_SCREENSHOT` | F12 (`UseableIn = GAME SHELL`, `Category = INTERFACE`) |
| `ALL_CHEER` | Ctrl+C |
| `BEGIN_`/`END_FORCEATTACK` | Ctrl held, no key |
| `BEGIN_`/`END_WAYPOINTS` | Alt held, no key |
| `BEGIN_`/`END_PREFER_SELECTION` | Shift held, no key |
| `BEGIN_`/`END_CAMERA_ROTATE_LEFT`, `_RIGHT` | keypad 4, keypad 6, down and up |
| `BEGIN_`/`END_CAMERA_ZOOM_IN`, `_OUT` | keypad 8, keypad 2, down and up |
| `CAMERA_RESET` | keypad 5 |
| `TOGGLE_CAMERA_TRACKING_DRAWABLE` | Shift+Alt+Ctrl+T |
| `TOGGLE_FAST_FORWARD_REPLAY` | F |
| `DEMO_INSTANT_QUIT` | Shift+Ctrl+Backspace (`GAME SHELL`) |

The arrows scroll the camera by `LookAtTranslator`'s own keys, outside the map. No block maps the idle worker.

## Control groups

- **Ten groups, the logic's.** A group is a player's hotkey squad, held by the logic and set by a network message (`MSG_CREATE_TEAM0`–`9`, `MSG_SELECT_TEAM0`–`9`, `MSG_ADD_TEAM0`–`9`).
- **Make.** Ctrl+n sends the ids of the selected objects that the local player controls. The logic clears the squad, takes each object out of any other squad, then adds it (`Player::processCreateTeamGameMessage`). A unit is in one group at most, and an empty selection empties the group.
- **Select.** n deselects all and selects the squad's live objects that the player controls (`SelectionTranslator::onMetaSelectTeam`). A second press of the same group within the double click time centers the camera on the squad's last live object. It selects again only when not all of them are selected, a TheSuperHackers fix of 26 May 2025.
- **Add.** Shift+n adds the squad to the selection. A selection whose first object is a structure is dropped first, and so is the selection when the squad's first object is a structure. A second press within the double click time centers on the squad's last object instead (`onMetaAddTeam`).
- **View.** Alt+n centers the camera on the squad's last live object and leaves the selection (`onMetaViewTeam`).
- **The double click time is Windows'.** `GlobalData` takes `m_doubleClickTimeMS` from `GetDoubleClickTime`.
- **Voices.** A group's select and a new selected group play the first unit's select voice. An add and a selection of matching units play none (`CommandTranslator`'s voice table, `MSG_CREATE_SELECTED_GROUP_NO_SOUND`).

## Selection keys

- **Select all and all aircraft.** Each selects the local player's objects that are:
  - not contained, not selected, not dead and not off the map;
  - mass selectable, that is, selectable and not a structure (`Object::isMassSelectable`);
  - neither a `DOZER`, a `HARVESTER` nor `IGNORES_SELECT_ALL`.

  All aircraft further requires `AIRCRAFT`. A selection that holds an object the key would not take is first cleared, a 1.03 fix of an exploit. Then it adds what is on the screen. When the screen adds none, it adds the same across the map (`InGameUI::selectAllUnitsByType`).
- **Matching units.** It takes the templates of the selected objects the player controls. It adds the player's other mass-selectable objects of those templates, on the screen and, when the screen adds none, across the map, with no voice (`selectUnitsMatchingCurrentSelection`). It does nothing with nothing selected.
- **Next and previous unit.** These step through the client's drawables. The next is the one created after the first selected, wrapping, and the previous the one before. With nothing selected, the next takes the oldest and the previous the newest. Each takes an object that is:
  - mobile, the local player's;
  - not contained, and not `NO_SELECT`.

  It selects that object alone and centers the camera on it.
- **Next and previous worker.** The same for a `DOZER` that is the player's and not contained, with no test of mobility, playing its select voice.
- **The idle worker.** A dozer's or worker's `DozerPrimaryIdleState` adds it to its player's list of idle workers as its AI goes idle, and removes it as it leaves idleness or dies. The control bar's `ButtonIdleWorker` is enabled while the list holds any; its count text is commented out (`InGameUI::showIdleWorkerLayout`). A press with one unit selected takes the next idle worker after it in the list, wrapping, and otherwise the first (`InGameUI::selectNextIdleWorker`). An idle worker inside a container selects the outermost container, deduplicated by a TheSuperHackers fix of 22 July 2025. The camera centers on it.
- **The hero.** Ctrl+H takes the first of the player's objects of `KindOf = HERO`, or its container when it is contained. It selects it alone and centers on it (`CommandXlat`, `iNeedAHero`).
- **The command center.** H centers on the player's command center, the last its object iteration meets, though the comment says the first. With none, it centers on its most expensive structure by `calcCostToBuild`. With no structure, it does nothing (`findCommandCenterOrMostExpensiveBuilding`). The selection is unchanged.
- **Saved views.** Ctrl+F1 to F8 keep the camera's position, angle, pitch and zoom (`ViewLocation`, `LookAtTranslator`); F1 to F8 set it back.

## The install's kinds

From `INIZH.big`'s `Object/*.ini`, counting the generals' copies:

- **`HERO`.** 17 objects: Colonel Burton, Black Lotus and Jarmen Kell, for each general and the boss.
- **`DOZER`.** The three dozers and the GLA worker, 18 objects with the copies.
- **`HARVESTER`.** The supply trucks, the GLA worker and the Chinook, 20 objects. All aircraft so leaves out the Chinook.
- **`IGNORES_SELECT_ALL`.** 16 objects: America's pilot, China's hacker, GLA's radar van and the sheik's limo.
- **`COMMANDCENTER`.** 15 objects, one for each faction's general and the boss.

## The control bar's images

- **One scheme for each side.** `ControlBarScheme.ini` gives each side's idle worker button four images: enabled, highlighted, pushed and disabled. America's are `SAWorker`, `SAWorkerH`, `SAWorkerP` and `SAWorkerI`, China's `SNWorker…` and GLA's `SUWorkerE…`; each general's scheme takes its faction's.

## Other engines

- **OpenRA.** Control groups are the client's, a world trait of the local player's actors. A make or a select issues no order. Its tick drops a disposed actor and one the local player no longer owns, and a save keeps the groups ([`ControlGroups.cs`](https://raw.githubusercontent.com/OpenRA/OpenRA/bleed/OpenRA.Mods.Common/Traits/World/ControlGroups.cs)).
- **Spring.** A team's group handler lives in the unsynced UI code (`rts/Game/UI/Groups`). A set or an add sends nothing to the network, and focusing a group moves the camera to the group's center ([`GroupHandler.cpp`](https://raw.githubusercontent.com/beyond-all-reason/spring/BAR105/rts/Game/UI/Groups/GroupHandler.cpp)).
- **StarCraft II.** A control group's change is a game event of its player, `NNet.Game.SControlGroupUpdateEvent`, beside the selection's deltas ([s2protocol](https://github.com/Blizzard/s2protocol), `protocol93333.py`).

## The engine

- **Keys.** The engine's keys are the mode's `client/keys.toml`: a list of chords for each act, and rows by slot for casts, learns and items (`KeysFile`). The engine's own keys are a MOBA's:
  - Q, W, E and R cast, and learn with Ctrl;
  - 1 to 6 use the items;
  - Space pauses, F5 saves and F9 loads.

  The Zero Hour import writes the engine's keys with `Mouse.ini`'s drag and click alone (`press_import`).
- **The panel's key wins.** A key with no modifier presses the shown panel button of that key and is taken from the frame's other readers (`CommandPanelPlugin::press_keys`), the reverse of the original's order.
- **The selection is the client's.** An order to it carries a select of its units, which the server applies and keeps ([Control](../design/04-capabilities/control.md)).
- **Riders.** A rider is `Disabled` on the client, and `Riding` names its container.
- **Idleness.** A unit's activity is production's `Activity`, from:
  - its action progress and destination, a unit's public state;
  - its gatherer and builder, its owner's prediction;
  - `AtWork`, the server's alone, which holds only while a build order is held.
- **The camera.** The rig's `pose` and `set_pose` give and take its pivot, yaw, pitch and height, and `look_at` moves its pivot.
