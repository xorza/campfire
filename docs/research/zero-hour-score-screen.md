# Zero Hour's score screen and window layouts

How Zero Hour counts a player's score, ends a skirmish and lays out its windows, read on 16 December 2026 from [GeneralsX](https://github.com/fbraz3/GeneralsX) (`ScoreKeeper.cpp`, `Object.cpp`, `Player.cpp`, `ScoreScreen.cpp`, `ScriptActions.cpp`, `ScriptEngine.cpp`, `GameWindowManagerScript.cpp`, `W3DGameWindow.cpp`, `W3DPushButton.cpp`), the game's `WindowZH.big` and `INIZH.big`, and OpenRA's [`PlayerStatistics.cs`](https://github.com/OpenRA/OpenRA/blob/bleed/OpenRA.Mods.Common/Traits/Player/PlayerStatistics.cs) and [`PlayerResources.cs`](https://github.com/OpenRA/OpenRA/blob/bleed/OpenRA.Mods.Common/Traits/Player/PlayerResources.cs).

## The score keeper

- **Seven counts a player.** Each player's `ScoreKeeper` counts units built, lost and destroyed, buildings built, lost and destroyed, and money earned; it also counts money spent and captures, which the score screen does not show.
- **A building counts by its kinds.** An object counts as a building when it is a `STRUCTURE` with `SCORE`, or with `SCORE_CREATE` for a build and `SCORE_DESTROY` for a loss or a kill; else as a unit when it is `INFANTRY` or `VEHICLE` with `SCORE`, or `SCORE_CREATE` or `SCORE_DESTROY` alike; any other object counts in none.
- **Built when made.** A unit counts as built when its factory makes it (`Player::onUnitCreated`), a building when its construction completes, a rebuild too (`Player::onStructureConstructionComplete`).
- **Lost and destroyed only by a killer.** `Object::scoreTheKill`, which the killer runs, counts the victim lost to its player when that player is a playable side and the victim not `IGNORED_IN_GUI`, and destroyed to the killer's player when the two are enemies and not one player; a death with no killer counts in neither, and an object under construction in neither.
- **Earned at named sites.** Money earned grows at a supply center's deposit, an oil derrick's deposit and its capture bonus, a hacker's and the Internet Center's income, the Cash Hack, a Black Lotus's steal, money and salvage crates, and a POW truck's bounty; a kill's bounty, a refund and a sale do not count (`Money::deposit` counts none itself).
- **Score kinds in the objects.** Of the object INI files of `INIZH.big`, 496 `KindOf` entries name `SCORE`, 84 `SCORE_CREATE` and 4 `SCORE_DESTROY`; with their three tags, the import's tags of the kinds, statuses, sciences and upgrades passed the 256 a tag set held, at 256 and more on the map `x_art_review_new_units`.
- **The score.** `calculateScore` sums 100 for each unit and building built and each one destroyed of another player, and the money earned.

## The end of a skirmish

- **The banner first.** At a victory or a defeat the game shows `Victorious.wnd` or `Defeat.wnd`, a picture over the match, and stops the input (`ScriptActions::doVictory`, `doDefeat`); a player out of play who watches on sees `ObserverQuit.wnd` instead.
- **Then the score screen.** After 120 logic frames, 4 s at 30 frames a second, the game exits to the shell, which shows `ScoreScreen.wnd` (`FRAMES_TO_SHOW_WIN_LOSE_MESSAGE`, `ScriptEngine::update`).
- **Rows by score.** A multiplayer or skirmish score screen lists each player in a row of its own, highest score first; a row shows the player's name and its seven counts in the player's color, and its faction's `SideIconImage` in the row's `GameWindowWinner` window (`grabMultiPlayerInfo`, `populatePlayerInfo`); the marks of who won and lost are commented out.
- **One backdrop.** A multiplayer score screen draws `MutiPlayer_ScoreScreen` whatever the factions (`grabMultiPlayerInfo`).
- **Leaving.** The `ButtonOk` button, labeled `GUI:MainMenu`, returns to the main menu; the chat, the replay's save and the buddies are the online game's.

## Window layouts

- **A layout file.** A `.wnd` file is text: `FILE_VERSION = 2;`, a layout block naming its init, update and shutdown callbacks, then a tree of `WINDOW` blocks, each child after `CHILD` and each block closed by `END` (`GameWindowManagerScript.cpp`).
- **A window's fields.** Its type (`USER`, `PUSHBUTTON`, `STATICTEXT`, `COMBOBOX`, `CHECKBOX`, `RADIOBUTTON`, `SCROLLLISTBOX`, `ENTRYFIELD`, `PROGRESSBAR`, `HORZSLIDER`, `VERTSLIDER`), its rectangle at its `CREATIONRESOLUTION`, 800 by 600 in every layout of the game, its name `<file>:<name>`, its status flags (`ENABLED`, `IMAGE`, `HIDDEN`, `NOINPUT`, `BORDER`, `SEE_THRU` and others), its callbacks, its font by name, size and weight, its `TEXT`, a label of the string file or literal text, its text colors of each state, and nine draw entries of an image, a color and a border color for each of its enabled, disabled and highlighted states.
- **Counts.** `MainMenu.wnd` holds 63 windows, `SkirmishGameOptionsMenu.wnd` 73, `ScoreScreen.wnd` 113, `ControlBar.wnd` 98; the archive holds 80 layouts.
- **Drawn by status.** A plain window with the `IMAGE` status draws its state's first image stretched over its rectangle; one without it fills its rectangle with its state's first color and outlines it in its border color, a pixel wide, a color of the undefined value, white of no alpha, drawing nothing (`W3DGameWinDefaultDraw`).
- **A push button is three images.** A push button with the `IMAGE` status draws its state's entries 0, 5 and 6 as its left end, its middle, tiled, and its right end (`W3DGadgetPushButtonImageDraw`).
- **A push button's ends.** It draws its three images only when the enabled middle one exists, and nothing for a state whose left, middle or right is missing; without the enabled middle it draws its state's entry 0 as a plain window does (`W3DGadgetPushButtonImageDraw`).
- **States.** A window draws its disabled entries when it lacks the `ENABLED` status and its highlighted ones under the cursor; a plain window's default draw takes no highlight, a push button's does.
- **Seen through.** A window of the `SEE_THRU` status draws nothing of its own; its children draw.
- **Text by label.** A window's `TEXT` names a string of the string file, such as `GUI:UnitsBuilt`; a label the file lacks shows `MISSING: '<label>'` (`GameText.cpp`). A static text's `STATICTEXTDATA = CENTERED: 1` centers it across; one without it starts 7 pixels in; every static text is centered top to bottom, and wraps at its width less 10 (`W3DGadgetStaticTextDraw`, `W3DStaticText.cpp`).
- **A text's shadow.** A text's border color draws it again a pixel right and a pixel down, under the text (`W3DDisplayString::draw`).
- **A font's size.** A font of `n` points is `n × 96 / 72` pixels high (`FontCharsClass::Create_GDI_Font`, `render2dsentence.cpp`).
- **Fonts are the system's.** The layouts name `Arial`, `Times New Roman` and `Generals`; no font file is in the game's folder or its archives.
- **Stretched to the screen.** The game scales a layout from its creation resolution to the screen's in each axis apart.

## The end's screens in the code

- **The banner's time.** The victory or defeat banner shows for `FRAMES_TO_SHOW_WIN_LOSE_MESSAGE`, 120 frames, 4 seconds at 30 frames a second, before the score screen (`ScriptEngine.cpp`).
- **A skirmish's score screen.** `grabMultiPlayerInfo` sets the root's image to `MutiPlayer_ScoreScreen`; `initSkirmish` hides the chat's entry and list box, `ButtonEmote`, `ChatBoxBorder`, `ButtonBuddy`, `ButtonContinue` and `GameSaved`; `hideWindows` hides each row's windows, and `populatePlayerInfo` shows a player's row: its name, its tallies in the player's color, the winner's window with its faction's `SideIconImage`, and the observer's hidden. Rows go by score (`ScoreScreen.cpp`).
- **A mission's score screen.** `grabSinglePlayerInfo` shows the local player first, named `GUI:Player` in a campaign, then a row of the allies and then of the enemies of each of USA, China and GLA, summing the counts of the players of that `BaseSide` the local player regards so, in the last one's color and icon, named `GUI:USAAllies` and its kin; a side of no such player has no row, and a neutral one or a civilian one none. Its backdrop is the local player's template's `ScoreScreenImage` (read 2026-12-19).
- **What the scripts change.** `PLAYER_EXCLUDE_FROM_SCORE_SCREEN` takes a player out of the sums for good, and only a single player's score screen reads it; `DISABLE_SCORING` stops every player's counts of units and buildings built, lost and destroyed until `ENABLE_SCORING`, and not the money's. The fifteen missions exclude 83 players, disable the scoring 25 times and enable it 20 (read 2026-12-19).

## OpenRA

- **Statistics are a trait of the player.** `PlayerStatistics` counts units and buildings killed and dead, the cost of kills and deaths, the army's and the assets' value and the income; an actor's `UpdatesPlayerStatistics` adds to them as it is created, killed, changes owner or goes, and counts nothing once its owner's match is won or lost.
- **A kill counts to the attacker unless it killed itself.** A killed building raises the attacker's `BuildingsKilled` and the victim's `BuildingsDead`, a killed unit `UnitsKilled` and `UnitsDead`.
- **Earned is the resources' own.** `PlayerResources` keeps `Earned` and `Spent` beside its cash: `GiveCash` and `GiveResources` raise `Earned`, or, given `isRefund`, lower `Spent` instead, as `RefundCash` does; `TakeCash` raises `Spent`.
