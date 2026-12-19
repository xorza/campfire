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
