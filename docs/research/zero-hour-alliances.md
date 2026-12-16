# Zero Hour's alliances

How Zero Hour, OpenRA and Spring tell a match which players are allies, read on 16 December 2026 from [GeneralsX](https://github.com/fbraz3/GeneralsX) (`GameLogic.cpp`, `GameInfo.cpp`, `SkirmishGameOptionsMenu.cpp`, `GameSpyGameInfo.cpp`), Spring's [start script format](https://sources.debian.org/src/spring/98.0%2Bdfsg-1/doc/StartScriptFormat.txt) and the engine's code.

## Zero Hour

- **A slot's team is a lobby pick.** Each lobby slot holds a team number, −1 for none or 0 to 3, which the lobby shows as `-` or 1 to 4 (`GameSlot::getTeamNumber`, `MAX_SLOTS / 2` teams).
- **Allies are a team's players.** As a game starts, each player's allies are the other occupied slots of its team, and every other slot is its enemy; a slot of no team has no allies (`GameLogic::startNewGame`, `TheKey_playerAllies`, `TheKey_playerEnemies`).
- **Each player keeps its own color.** A slot's color is its own pick, whatever its team (`GameSlot::getColor`).
- **Random starts keep a team together.** A slot of a random start takes the free start farthest from the other teams' and nearest its own team's (`GameLogic::startNewGame`).
- **Allies win together.** The game's winning team is the team of the last players standing (`GameSpyGameInfo`), and the score screen counts a player of the local player's team as its ally (`ScoreScreen.cpp`).

## Others

- **Spring.** The start script gives each `[TEAMn]` its `AllyTeam`, and every team is in one ally team; the engine's `CTeamHandler` maps each team to its ally team.
- **OpenRA.** The lobby's session holds each client's `Team`, 0 for none, and players of one team above 0 start as allies.

## The engine

- **A team is an alliance.** A unit's `Team` gives its relations, its vision group and the victory's side; players of one team share all three.
- **The manifest fixes the teams.** Each `[[teams]]` entry gives a count of player slots, and the session's player slots fill the teams in that order (`Teams::new`).
- **The client colors by team.** A unit is drawn in its team's color of `client/team_colors.toml`, so allies would share one.
