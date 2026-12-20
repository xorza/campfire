# Zero Hour's campaign

Read on 18 December 2026 from GeneralsX (`CampaignManager.cpp`, `PlayerList.cpp`, `Player.cpp`, `ScriptActions.cpp`, `LoadScreen.cpp`, `TeamFactory`), the install's `INIZH.big` (`Data\INI\Campaign.ini`) and `MapsZH.big`, and OpenRA's map format.

## The campaigns

- **Its list.** `Campaign.ini` holds the campaigns `TRAINING`, `USA`, `GLA`, `China` and the Generals' Challenge's `CHALLENGE_0` to `CHALLENGE_9`. Each names its `FirstMission` and its missions, each of its `Map`, its `IntroMovie` and its `NextMission`, the last of none. USA, GLA and China each hold five missions, `MD_USA01` to `MD_USA05`, `MD_GLA01` to `MD_GLA05` and `MD_CHI01` to `MD_CHI05`; their maps are among the 150 the import already writes, with their `_INTRO`, `_CINE` and `_END` maps beside them, which no campaign names.
- **Training's load screen.** Only `TRAINING`'s mission names `ObjectiveLine0` to `ObjectiveLine3`, `BriefingVoice`, `UnitNames0` to `UnitNames2`, `LocationNameLabel` and `VoiceLength`; the campaigns' missions name none, so their load screen shows the movie alone.
- **The movie.** `SinglePlayerLoadScreen::init` opens the mission's `IntroMovie` by its `Video.ini` label and plays it in the load screen's window while the map loads; the movies are Bink files under `Data\English\Movies`, 70 in the install.
- **The flow.** The single player menu's USA, GLA and China buttons pick a campaign, then a difficulty of easy, normal or hard (`CampaignManager::setGameDifficulty`); `ScriptActions::doVictory` opens `Victorious.wnd`, marks the campaign victorious and starts the end game's timer, after which the score screen continues to the `NextMission` (`gotoNextMission`); `doDefeat` opens `Defeat.wnd` and the score screen offers the mission again. The rank points of the player carry from one mission to the next (`setRankPoints`).

## A campaign map's sides

- **Every named side is a player.** `PlayerList::newGame` makes a player of each side of the map whose `playerName` is not empty, the side of no name being the neutral player; the side of `playerIsHuman` is the local player and plays human, each other computer, of an `AIPlayer`, which builds by its side's build list and the teams its scripts build, where a skirmish's computer player is an `AISkirmishPlayer` (`Player::setPlayerType`).
- **Its relations.** Each side's `playerEnemies` and `playerAllies` name sides it regards as enemies and allies, one way, and every other player, the neutral one included, is neutral to it (`PlayerList::newGame`).
- **`MD_USA01`'s.** 15 sides: the neutral side; `The_Player`, America, human, the enemy of `Capturables`, `GLA_Forces` and `GLA_Forces_LF`; `GLA_Forces` and `GLA_Forces_LF`, GLA, allies of each other and enemies of `The_Player` and `Capturables`; `PlyrChina`, China, the ally of `The_Player` and the enemy of `GLA_Forces`; and `PlyrCivilian`, `Capturables`, `OldChinaStuff`, `INTRO_Euro_Base`, `Reinforcements`, `Endgame_USA`, `Paradrop_Reinforcements`, `End_Para_Player`, `Shipped` and `player0001`, the actors of its scenes, of no enemy but `Capturables`'. It holds 59 teams, each of a `teamOwner` side, and its neutral side's list holds most of its scripts, 67 of its 108 KB.
- **The scripts' scale.** The 36 campaign maps' scripts make 55,263 calls of 330 kinds; `MD_USA01`'s 1,414 of 137 kinds, `MD_GLA01`'s 1,271 of 119 and `MD_CHI01`'s 951 of 104. The most used are `CONDITION_TRUE`, `ENABLE_SCRIPT`, `TIMER_EXPIRED`, `SET_MILLISECOND_TIMER`, `FLAG` and `SET_FLAG`, about 3,000 each; `CALL_SUBROUTINE` 1,575; `SPEECH_PLAY` 1,133; `CREATE_UNNAMED_ON_TEAM_AT_WAYPOINT` 875; `TEAM_FOLLOW_WAYPOINTS` 742; `CREATE_REINFORCEMENT_TEAM` 641; `MUSIC_SET_TRACK` 598; `SHOW_MILITARY_CAPTION` 388; `SETUP_CAMERA` 255; `CAMERA_LETTERBOX_BEGIN` 129.
- **What only they use.** `TEAM_HUNT_WITH_COMMAND_BUTTON` runs 84 times in 13 campaign maps and in the Challenge's, `PLAYER_BUILT_UPGRADE` 7 times in 4, and `MD_GLA03`'s dam break plays `DamBreakWaveLoop` as its wave guide sets off; no multiplayer map's script uses any of them.

## OpenRA's map players

- **A map declares its players.** An OpenRA map's `map.yaml` lists its `Players`, each a `PlayerReference` of its `Name`, whether a person may take it (`Playable`), the `Bot` that plays it, its `Faction`, `Color`, `Team` and `Spawn`, each of them lockable, its `Allies` and `Enemies`, and whether it owns the world (`OwnsWorld`) or fights none (`NonCombatant`); each of its actors names its `Owner` among them, and a mission map lists its scripted players beside the playable one (read 2026-12-18, [`PlayerReference.cs`](https://github.com/OpenRA/OpenRA/blob/bleed/OpenRA.Game/Map/PlayerReference.cs)).

## The scripts' spawns, holds and merges

Read on 2026-12-19 from each map of `MapsZH.big` and from `ScriptActions.cpp`, `Object.cpp` and `Locomotor.cpp` of GeneralsX.

- `UNIT_SPAWN_NAMED_LOCATION_ORIENTATION` gives a unit's name, an object, a team, a point and an angle in radians, 115 times in the missions' maps, their scenes' and the Challenge's: the missions' props and scenes' objects, the ten tech artillery platforms of `md_gla05`'s levels, the five battleships of `md_usa02`, the six bomb trucks of `md_usa04`, and the five tanks and two hackers `md_chi03` gives on easy. The object stands at the point itself, its height the point's, turned to the angle. A point of a ground unit holds a height of 0 or its ground's; the scenes' objects stand above it, as `CINE_Raptors03` at 200.
- `NAMED_SET_HELD` is in four missions and their scenes' maps: `md_usa01` and `md_gla01` hold props and stand-ins for the whole match, `md_gla04` three transport planes and a boat, and `md_usa04` holds one quad cannon through the first scene and lets it go at its end.
- `TEAM_MERGE_INTO_TEAM` is in the maps 357 times: 200 between two teams of one player, 151 between two players' teams, 6 of a team no map declares, and none into or out of a team of the neutral side. Each unit's `setTeam` runs `onCapture`, which idles a unit whose player changes.
- A unit of `DISABLED_HELD` is moved by no locomotor and by no group's order, turns its turret and fires at what its weapon reaches.

## The scripts' areas

Read on 2026-12-19 from each map of `MapsZH.big` and from `ScriptConditions.cpp`, `ScriptActions.cpp`, `Object.cpp`, `Team.cpp` and `OpenContain.cpp` of GeneralsX.

- An object keeps the areas it stands in and the frame it came into or left each (`Object::updateTriggerAreaFlags`), and `didEnter` and `didExit` hold for the frame after the move. A rider's place follows its container's (`OpenContain::redeployOccupants`), so it counts in an area as it rides.
- A team is partly inside when a considered member is, entirely when one is and none is out, and outside when it is neither, so a team of no unit is outside; a member is considered by its locomotor's surfaces, ground for an object of no AI, when it is neither dead nor `INERT`. It entered entirely when one came in and each other is in.
- `PLAYER_HAS_COMPARISON_UNIT_KIND_IN_TRIGGER_AREA` names `SELECTABLE` 133 times, `STRUCTURE` 45, `CAN_ATTACK` 6, and `INFANTRY` and `VEHICLE` twice each; most of these compare with none at all.
- A condition's object type may name a list, which `OBJECTLIST_ADDOBJECTTYPE` fills as its script runs and no script of the maps empties.
- `NAMED_DISCOVERED` and `TEAM_DISCOVERED` skip an object of `DISABLED_HELD` and one stealthed, not detected and not disguised, and ask the player's shroud at the object.
- `TYPE_SIGHTED` and `ENEMY_SIGHTED` search the named unit's vision range, center to center on the ground.
- `TEAM_GUARD_AREA` guards the polygon (`AIGuardMachine` of an area), and `TEAM_ATTACK_AREA` ends once it holds no enemy (`AIAttackAreaState`).

## The scripts' audio and captions

Read on 2026-12-19 from each map of `MapsZH.big` and from `ScriptActions.cpp`, `ScriptConditions.cpp`, `ScriptEngine.cpp`, `GameAudio.cpp`, `MilesAudioManager.cpp`, `OpenALAudioManager.cpp` and `InGameUI.cpp` of GeneralsX.

- The maps' scripts play 1,418 distinct speeches, 125 of them of no event, in 2,105 actions of `SPEECH_PLAY`; 139 of those name `UI_AllCheerSound`, a sound's event and no dialog's. They play 65 distinct sounds flat and 39 at a point, set 52 distinct tracks in 876 actions of `MUSIC_SET_TRACK`, 310 of `Game_Silent` and 89 of `Silence`, which is no track, and show 275 distinct captions in 424 actions, some of no text.
- `HAS_FINISHED_SPEECH` is asked 242 times, `HAS_FINISHED_AUDIO` 3, and `MUSIC_TRACK_HAS_COMPLETED` 284, always of one time through. The maps make 209 radar events at an object, 106 at a point and 15 at a team, turn EVA off and on 124 times, turn a sound off 350 times and on 26, and set a sound's volume 148 times, the sounds' 302, the speech's 207 and the music's 37.
- A speech that its action does not allow to overlap is uninterruptible: it stops every speech as it starts, and any other speech asked while it plays is dropped. A speech shows its subtitle, the label `DIALOGEVENT:<name>Subtitle`, for 8 s, but one whose text starts with `*`, as the English string table marks each for its translators.
- `isSpeechComplete` and `isAudioComplete` note, the first time a name is asked, the frame its length ends at, the sum of its attack's, its first sound's and its decay's files, and hold once at or past it, then forget it. `hasMusicTrackCompleted` asks the audio manager how often the track played through.
- A track starts as `doMusicTrackChange` removes the one before it, either fading over `AudioSettings.ini`'s `TimeToFadeAudio`, 2 s, as the action's two truths say; 813 of the 876 set both. A name of no track stops the music.
- `AUDIO_OVERRIDE_VOLUME_TYPE` sets an event's volume in percent and `AUDIO_RESTORE_VOLUME_TYPE` sets −100 %, which takes the override off. `SOUND_DISABLE_TYPE` sets an override of 0, and `SOUND_REMOVE_ALL_DISABLED` stops each play of such a volume. `doAudioSetVolume` holds a class's volume within 0 to 1.
- A caption types a letter at a time at `Language.ini`'s `MilitaryCaptionSpeed`, starting after `MilitaryCaptionDelayMS`, with a click of `MilitarySubtitlesTyping` for each, a block blinking where the next comes, at `InGameUI.ini`'s place, size and color. The captions last 3 to 16 s and hold at most 4 lines and 136 letters.
- A radar event at a team is at its first member's place, and none for a team of structures alone. `ENABLE_OBJECT_SOUND` and `DISABLE_OBJECT_SOUND` turn one object's ambient sound on and off, 161 times, most of them of the scenes' props.

## The scripts' screen

Read on 2026-12-19 from each map of `MapsZH.big` and from `ScriptActions.cpp`, `GameEngine.cpp`, `GameLogic.cpp`, `W3DDisplay.cpp`, `W3DShaderManager.cpp` and `Drawable.cpp` of GeneralsX.

- The maps' scripts hold 195 `CAMERA_LETTERBOX_BEGIN` and 64 `CAMERA_LETTERBOX_END`, 180 `DISABLE_INPUT` and 61 `ENABLE_INPUT`, 110 `OPTIONS_SET_DRAWICON_UI_MODE`, 5 `CAMERA_BW_MODE_BEGIN` and 5 `CAMERA_BW_MODE_END`, and one `FREEZE_TIME` with its `UNFREEZE_TIME`, in `md_usa01`'s opening.
- A letterbox hides the control bar, the shortcuts and the purchase screen at once, and fades black bars in over a second above and below a view of 16 to 9, none on a screen as wide; its end shows the bar at once and fades the bars out. The captions stay.
- A disabled input hides the cursor, clears the selection and each mode of the cursor, and drops every message but the system's.
- The icons over units, as their health bars, do not draw while the script turned them off, nor while a fade runs.
- The black and white is a share of each color's gray, 0.3 red, 0.59 green and 0.11 blue of its 8-bit values, which comes and goes over so many drawn frames, 0 or 14 in the maps.
- A frozen time stops the logic but the script engine, and the client's animations and particles; the captions and the camera go on.

## The scripts' buttons and powers

Read on 2026-12-19 from each map of `MapsZH.big` and from `ScriptActions.cpp`, `Object.cpp`, `AIGroup.cpp` and `SpecialPowerModule.cpp` of GeneralsX.

- A press finds its button in the command set of its unit and runs it by `Object::doCommandButton`, `doCommandButtonAtObject` or `doCommandButtonAtPosition`; a team's presses it for each of its units. A disabled unit presses nothing.
- At none, a press runs a special power, a switch of weapons, a research, which its player pays, a train, a hack or a sale; at a unit a special power, a weapon of a button that needs a unit, and a combat drop; at a point a special power, an attack-move, a weapon of a button that needs a point, and a dozer's build, which stands there finished. Any other pair does nothing. The missions press Jarmen Kell's snipe on a unit, and at none beside it, which does nothing, as does the Avenger's battle drone pressed at the Avenger.
- The missions' presses are of the snipe, researches, drones, battle plans, captures, hacks, the disguise, the emergency repair, the Baikonur rocket's launch and detonation, switches of weapons, a combat drop, one attack-move and a few builds at a waypoint.
- A script fires a power of the unit's own module at a waypoint, 211 times over the maps, or at a unit, 16 times, whether it is ready, paid by a science or on no button, but not while its unit is disabled or its countdown is stopped. The power's timer then starts again.
- `NAMED_SET_SPECIAL_POWER_COUNTDOWN` sets the frame the unit's module is ready at, 26 times, 20 of them the Particle Cannon's; a power of a `SharedSyncedTimer` reads its player's frame and not the module's, so the three of the Daisy Cutter, the MOAB and the GPS Scrambler change nothing. `NAMED_STOP_SPECIAL_POWER_COUNTDOWN` and its start count the pauses of the module, 18 times, all the Particle Cannon's and the Scud Storm's.

## The scripts' sky, shakes and flashes

Read on 2026-12-19 from each map of `MapsZH.big`, from `new_skybox.w3d` and its textures, and from `ScriptActions.cpp`, `ScriptEngine.cpp`, `W3DView.cpp`, `W3DWater.cpp`, `Drawable.cpp` and `camerashakesystem.cpp` of GeneralsX.

- The maps' scripts hold 45 `DRAW_SKYBOX_BEGIN` and 28 `DRAW_SKYBOX_END`, 225 `SCREEN_SHAKE`, 5 `CAMERA_ADD_SHAKER_AT`, 69 `NAMED_FLASH`, 48 `NAMED_FLASH_WHITE`, 7 `TEAM_FLASH` and one `TEAM_FLASH_WHITE`.
- The sky is a box about the camera's place on the ground, 6300 units from its center to each side, its center 100 below the map's 0 whatever the camera's height, with no floor, of five textures of 512 texels a side, drawn from inside, so the camera sees each mirrored. `WaterTransparency` names them: `TSMorning*` by default, `TSMoonSky_*` on `MD_USA04` and its scene, and `TSRain_*` on one scene of `MD_USA05`. The lower half of each side holds a painted reflection.
- The sky is off as each game starts, and draws between the two actions alone.
- A screen shake is the view's own shake at the view's own place, of the kinds of an effect's shake by their number: 83 are subtle, 102 normal, 25 strong, 8 severe and 7 the fourth.
- A shaker turns the camera about its three axes by a sine each, of 7.5, 15 and 5 degrees by the share of its amplitude, its rate drawn from 12.5 to 15 turns a second and falling to one, with three draws of up to half the amplitude either way on each axis, all less by the camera's distance from it, in three dimensions, over its radius, and by its time. Of the five, one is of 20 degrees for 4 s, in `MD_GLA02`, one of half a degree for 3 s, in `MD_GLA05`'s opening, and three of 0.001 degrees, which no one sees.
- A flash of a unit for `s` seconds tints it `2 s` times, each 15 frames, whole at once and gone over 4 frames, in its indicator color or in white.

## The scripts' shroud and borders

GeneralsX's `ScriptActions`, `PartitionManager`, `TerrainLogic`, `W3DRadar` and `W3DView`, and every map's scripts, read 2026-12-19.

- **A map with no game slots starts shrouded.** Only a game of slots whose options turn the shroud off reveals the map to each player at the start, so every mission starts shrouded.
- **A reveal is a looker added and taken back.** `MAP_REVEAL_ALL` and `MAP_REVEAL_AT_WAYPOINT` look at their cells for an instant, which leaves them explored, under fog. `MAP_REVEAL_ALL_PERM` and `MAP_REVEAL_PERMANENTLY_AT_WAYPOINT` keep the look, for the named player alone and not its allies, and their undo takes one look back.
- **A shroud is a shrouder's.** `MAP_SHROUD_ALL` and `MAP_SHROUD_AT_WAYPOINT` cover their cells for an instant: each that no one looks at then is shrouded again.
- **A permanent reveal at a waypoint is named.** Its undo finds its waypoint, radius and player by the name. No map gives one name two places, radii or players, and `MD_GLA03` undoes two names it never makes. Some names are empty.
- **A map holds several boundaries.** `MAP_SWITCH_BORDER` makes the one of an index the active one: one out of range, the active one and one of no size change nothing. The partition, the radar and the camera's limits are made again over it, the cells both cover keep their shroud, and the pathfinder keeps the largest. An object past it is in no cell, so it is shrouded to every player, its own too.
- **The border is black.** The ground past the active boundary is drawn at the shroud's level, black as a map starts; `DISABLE_BORDER_SHROUD` draws it clear and `ENABLE_BORDER_SHROUD` black again.
- **The camera stops short of the boundary.** Its pivot keeps 0.85 of the ground's distance from the view's center to its bottom inside the boundary, half the boundary at most.
- **A radar van's ping is a script's too.** Seven maps make a `RadarVanPing` by a script, for what its sight of 150 shows over 8,333 ms; no other type a power delivers is made so.

## The scripts' money, ranks, counts and bonuses

Read on 2026-12-19 from each map of `MapsZH.big`, from `GameData.ini`, and from `ScriptActions.cpp`, `ScriptConditions.cpp`, `Player.cpp`, `Object.cpp` and `SlowDeathBehavior.cpp` of GeneralsX.

- The maps' scripts hold 106 `PLAYER_SET_MONEY`, 29 `PLAYER_GIVE_MONEY`, whose negative amounts withdraw, 55 `PLAYER_HAS_CREDITS`, 18 `PLAYER_SET_RANKLEVELLIMIT`, 40 `OBJECT_ALLOW_BONUSES`, 9 `UNIT_HAS_OBJECT_STATUS` and 4 `NAMED_HAS_FREE_CONTAINER_SLOTS`.
- `PLAYER_HAS_CREDITS` compares its number to the player's money, the number first.
- One rank limit holds for the match. A gain past it stops at the points its level needs; a rank above it stays.
- `PLAYER_HAS_OBJECT_COMPARISON` counts the player's living objects of the type, or of its list's, inside a container or not, but the sites.
- In a game of one player alone, each object takes its player's bonuses as it is made or changes hands: on easy a person's most health is 150 %, on hard 80 %, and an AI's rate of fire is 80 % on easy and 120 % on hard. `OBJECT_ALLOW_BONUSES` takes them from every object, or gives them back, and sets whether one made later takes them.
- The statuses asked for are `IS_CARBOMB`, of `MD_USA01`, and `IS_ATTACKING`, of the Helixes and Overlords of `MD_CHI04`.
- A hulk's lifetime override, of 10, 0.01, 0 and -1 seconds in the maps, holds for the hulks that start to die under it: each sinks from the frame its time ends and goes 30 frames on; at -1 each takes its own.

## The scripts that run after a script

Read on 2026-12-19 from each map of `MapsZH.big` and from `ScriptActions.cpp`, `ScriptEngine.cpp`, `ScriptConditions.cpp`, `TunnelTracker.cpp`, `AITNGuard.cpp` and `AIStates.cpp` of GeneralsX.

- The maps' scripts start 502 sequential scripts for a team and loop 135, wait on 114 teams' riders, have 324 teams guard for a count of frames, and name `<This Team>` in over 3,000 actions, most in a hunt, a follow, a move, a guard or an attack of an area. `<This Object>` stands in 15.
- A team's start of one idles the team first; a unit's does not. Each team or unit runs its scripts in a chain, and one that loops goes to the chain's end: `TEAM_EXECUTE_SEQUENTIAL_SCRIPT_LOOPING` of 0 runs it for ever, of `n` `n` times.
- A pass after the frame's scripts runs one action of each chain's first script while its team or unit idles, again in the same frame while it still idles, 20 times at the most. A dead one's chain goes. A count of frames set by a guard replaces the wait for idleness once; the guard itself goes on.
- `TEAM_WAIT_FOR_NOT_CONTAINED_ALL` runs in the pass alone: it stays its script's action while every member is contained.
- `AITNGuardMachine` looks for a foe of its player's tunnels each `GuardEnemyScanRate`, 500 ms, and its inner and outer attacks each last `GuardChaseUnitsDuration`, 10 s, at the most. `TunnelTracker` drops its nemesis 4 s after its last strike.
- `AIWanderInPlaceState` draws each goal within 3 cells of 10 of its start on each axis, and slows the unit to its wander locomotor.

## The scripts' overrides

Read on 2026-12-19 from each map of `MapsZH.big` and from `Team.cpp`, `Player.cpp` and `ScriptActions.cpp` of GeneralsX.

- The maps' scripts hold 179 `PLAYER_SET_OVERRIDE_RELATION_TO_TEAM`, 116 `PLAYER_REMOVE_OVERRIDE_RELATION_TO_TEAM`, 65 `TEAM_SET_OVERRIDE_RELATION_TO_PLAYER` and 83 `TEAM_SET_OVERRIDE_RELATION_TO_TEAM`, in 21 maps: 70 in `md_usa03`, whose overrides reach at most 39 teams, 32 in `md_usa04`, 23 in `md_gla05`, 2 in `md_usa01`, and those of their scenes.
- `Team::getRelationship` gives the team's override of the other team, else of the other team's player, else its player's regard: that player's override of the other team, else of its player.
- An override is one team's instance's, by the id of the other's, and one way.

## `MD_USA03`'s river and the person's base

The map as the import lays it, on its ground plane of x east and z north, with the pathfinding cells the import makes of its cliffs and water as `Pathfinder::classifyMapCell` does, and GeneralsX's `AIPathfind.cpp`, `W3DView.cpp`, `W3DTerrainLogic.cpp` and `CommandXlat.cpp`, read 2026-12-20.

- **A river cuts the play area in two.** Its water runs from the play area's north edge, at x 1,030 to 1,270, south past z −2,700 and west to the area's west edge; a fill of the clear cells within the play area from the west bank at (1015, −2185) reaches 2.6 km² and never the east bank, nor does it with the decks taken as ground. Its cells are water as `isUnderwater` makes them: a corner below the water's height.
- **Neither bridge crosses it.** The map's two drawn bridges span its western reach, from (949, −2770) to (1049, −3050), whose two banks are both of the west, and a ravine east of it, from (2129, −1750) to (1849, −2480).
- **Its head lies past every border.** The river rises at z ≈ 280, in the strip north of z 0 that every border the mission switches to leaves out, as each reaches z 0 at most; round its head a clear way joins the two banks.
- **The person's base stands in that strip.** Its war factory at (1245, 607), barracks at (1311, 525), strategy center at (1204, 444), power plant at (1285, 343) and command center at (1358, 401).
- **No player reaches it.** The camera keeps to the active boundary (`W3DView::calcCameraAreaConstraints`, from `W3DTerrainLogic::getExtent`), and the key that views the command center only looks there (`viewCommandCenter`); a human's path search examines no cell past the active boundary, which `processPathfindQueue` reads again each pass (`examineNeighboringCells`, `checkCellOutsideExtents`), so a unit the base made finds no way out of it.
- **Its paradrop never comes.** `Spawn Paradrop Reinforcements`, five Rangers and five Missile Defenders of the person's on easy and normal, is enabled only by `BL Bridge Objective Completed`, which no script enables.

## What a frame of `MD_USA01`'s scripts costs

Measured on 2026-12-20 by the Zero Hour check's usa01 play, which counts the operations of `mode.rhai` its whole match runs, and by a count of Rhai's debugger steps by function and by script, a build of the check apart; read from `ScriptEngine.cpp`, `ScriptConditions.cpp` and `Team.cpp` of GeneralsX.

- **The original evaluates each script each frame.** `ScriptEngine::update` runs every active script that is no subroutine each frame, or each `EvaluationInterval`; only the conditions that count a player's units in an area, `evaluatePlayerHasUnitTypeInArea` and its kin, keep their last answer until a unit enters, leaves or is made (`getFrameObjectCountChanged`), and `Team::someInsideSomeOutside` walks each member of the team each time.
- **Where the frame went.** The play ran 1,505,872,695 operations of the mode. Of the debugger's steps, the loop over the 291 scripts and each script's checks ahead of its conditions took a third; `team_inside_area_partially` of the person's own team, every unit of its army, three scripts every frame, a quarter; the count of a player's units in an area, a walk of every unit of that player, a twelfth; and gathering the person's own team each frame with the units of every other team by their ids as text, a tenth.
- **Its scripts of the state alone.** 140 of `MD_USA01`'s 291 scripts read only flags, counters and timers, keep no condition team, wait no frames and do nothing when they fail; 212 of `MD_USA02`'s 391, 303 of `MD_USA03`'s 663.
- **What each step saved.** Those scripts asleep until a write of the state: 1,319,142,523 operations; asleep until a write of a flag or a counter they read, by a list of each one's readers: 1,318,945,395. Then the team's units in an area read from the units the area holds: 1,117,666,501. Then a player's units in an area found by the engine, and the other teams' units kept as a list of ids: 986,663,906. Then a sleeping script's wake kept as its frame of next evaluation, which a write sets to the frame itself, in place of a count of writes to compare: 972,252,118, a third less than at first, while a play of a map of few scripts, as Tournament Desert's, runs 5% more, of 3 operations a frame for the list of those asleep; the engine's walk of the units counts a step a unit toward these, as the Rhai loop did. No step time of the play moved.
- **What is left.** `MD_USA01`'s 151 other scripts are evaluated each frame they are active, and the frame that sets the mission up runs 286,495 operations, the play's peak.

## The cost of a search

Measured on 2026-12-20 by the Zero Hour check's usa01 play alone, timed by its wall clock and sampled by `perf` with the branch record's call stacks; read from Rhai 1.27's `array_basic.rs` and `NativeCallContext::_call_fn_raw`.

- **Rhai's array search calls `==` the slow way.** `contains`, which `in` calls, and `index_of` call `==` for each element through `NativeCallContext::call_native_fn_raw`, which clones the call's `GlobalRuntimeState`, the `ctx` its tag holds among it, starts an empty cache of resolved functions and resolves the operator again through every module: some microseconds an element, which no operation counts, as the clone's count is dropped with it.
- **It held most of the play.** The play took 650 s past the import, 79 % of its samples under `index_of`: `team_inside_area_partially` searched the ids of the area's units among the person's whole team, three scripts every frame; the same calls were the most allocations of a local client's `MD_USA01` match.
- **A native search.** With `contains` and `index_of` of an integer and a text compared natively, and the team's units each asked of the area by `has_unit`, the play took 98 s, the match's routes and broadphase pairs unchanged, and the mode's operations 988,205,573, the steps of the searches charged among them.
- **The client's allocations went with it.** A local client's `MD_USA01` match, its own server in its process, allocated 11.5 million times a second at normal speed, 0.9 GB, and now 1.7 million, 0.59 GB; at quadruple speed it holds 120 ticks a second, where it held some 40, with no packet lost and no frame held. What allocates is mostly the renderer's frame, wgpu's bind groups and buffers made and dropped and Bevy's executor, and allocation and copies take 0.5 % of the process's samples.
- **The check waits for its missions.** In the whole check, its 70 plays at once on 32 threads, usa02 took 177 s, usa01 138 s and usa03 105 s, and the next longest 49 s; in the plays' declared order the missions started some 15 s in and the plays ended 193 s after the first began. Started in order of their pinned work, the missions start within the first second and the plays end 178 s after.

## The trains

Read on 2026-12-19 from each map of `MapsZH.big`, from `INIZH.big` and from `RailroadGuideAIUpdate.cpp` and its header of GeneralsX.

- `RailroadBehavior` steers nothing: an engine keeps its distance along its track, its front, and each car behind stands at its leader's distance less twice its leader's major radius, between the two points its ends lie at.
- An engine gains 0.02 a frame and then `Acceleration`'s factor, up to `SpeedMax`; past a waypoint named `...Station` it brakes by `Braking`'s factor until it goes less than 0.1 a frame, waits `WaitAtStationTime`, and leaves at 0.05 unless a script holds it. A car whose leader is gone slows by `Friction`.
- A track is the waypoints from the one nearest the engine along each one's first link. One that comes back to its first is a loop; the end of another destroys the train. A waypoint named `...Tunnel` starts a stretch the train goes unseen in.
- An engine takes the cars placed behind it: each the nearest railcar of its side, no locomotive, within twice the last one's major radius of the point that far behind it. With none it makes those of its `CarriageTemplateName` lines.
- A moving engine kills what it meets from `KillSpeedMin` on and hurts it below, any car kills a faction's building, and one that drives is pushed aside.
- Eight maps place a train: Alpine Assault, `GLA08` twice, `CHI05`, `MD_CHI04`, whose track is one point, `MD_CHI05`, `MD_USA01` and its scene, and the two end scenes of `MD_CHI05` and `MD_GLA05`.
- `MD_USA01`'s train runs an open track of 30 points, 6,700 long, with stations at 863, 2,044, 5,749 and 6,545, and pulls six cars, of which two hold 8 riders each. Its scripts hold it at the start and at the depot until both are full, and at the launch facility, where they set the cars' side and let the riders out.

## The scripts' camera

Read on 2026-12-19 from each map of `MapsZH.big` and from `ScriptActions.cpp`, `ScriptEngine.cpp`, `W3DView.cpp` and `ParabolicEase.cpp` of GeneralsX.

- The maps' scripts hold 322 `MOVE_CAMERA_TO`, 287 `SETUP_CAMERA`, 185 `ZOOM_CAMERA`, 178 looks of a move toward a waypoint, 129 `PITCH_CAMERA`, 63 `ROTATE_CAMERA`, 30 `RESET_CAMERA`, 48 final zooms and pitches of a move, 22 `CAMERA_LOOK_TOWARD_WAYPOINT`, 14 follows of a unit, 13 jumps with a motion blur, 6 looks at a unit and 3 moves along a path.
- A zoom is a share of `CameraHeight`, 232, over the ground the view starts at, at most 120 high, so it sets the eye's height over the map's 0, whatever the ground beneath. A final zoom, `SETUP_CAMERA`'s and `RESET_CAMERA`'s are shares of `MaxCameraHeight`, 310, over the highest of five samples of the ground at the place and 40 from it on each diagonal.
- The pitch is a share of the tilt of the camera at rest: at 1 it looks at its pivot, at 0 level, below 0 up.
- A move keeps the facing and ends a turn, and a turn ends a move but not a follow; a zoom and a pitch run beside both. `CAMERA_MOD_LOOK_TOWARD` and `CAMERA_MOD_FINAL_LOOK_TOWARD` turn a running move toward a waypoint as its end sees it, `CAMERA_MOD_SET_FINAL_ZOOM` and `CAMERA_MOD_SET_FINAL_PITCH` take a running move's or turn's whole time, with eases as shares of it, and each does nothing with none running. Nearly every one follows its move in the same script.
- Each change eases in and out by `ParabolicEase`: its speed rises evenly over the ease in, stays, and falls evenly over the ease out.
- Each look toward a waypoint of the maps turns less than half a circle, but the one that asks for the other way round, in `md_usa02`, whose other way is the short one.
- The three moves along a path, in `md_gla03`, follow one link, from the waypoint the scene set the camera over.
- `CAMERA_FOLLOW_NAMED` snaps to its unit in each scene of the missions, and follows ground units alone. A player's scroll ends a scripted move.
- `CAMERA_MOVEMENT_FINISHED` holds when no move, turn, zoom or pitch runs.
