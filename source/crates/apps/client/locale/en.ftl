# The engine's own messages, which no package gives: the window's title at the match's end.
match-victory = Campfire: victory
match-defeat = Campfire: defeat
match-ended = Campfire: the match ended
# The command panel's commands (12-client.md, The panel's commands are the engine's orders).
command-sell = Sell
command-stop = Stop
command-attack-move = Attack move
command-rally = Set rally point
command-exit = Exit
command-evacuate = Evacuate
command-guard = Guard
command-guard-air = Guard against aircraft
# The panels' values: a time, a cast's cooldown, a research held, a player's rank and points, and
# a perk held.
time-seconds = { $seconds } s
button-ready = ready in { $seconds } s
button-done = done
perk-rank = rank { $level } · { $xp } xp
perk-points =
    { $points ->
        [one] { $points } point
       *[other] { $points } points
    }
perk-held = held
# The HUD's button of the player's idle workers, with their count
# (selection-and-camera.md, The idle worker key and button take the next idle worker).
idle-workers = idle workers: { $count }
# A player's name on the score screen, its player slot's number from 1
# (12-client.md, A row names its player by number).
player-name = Player { $number }
# A line of chat, its player's name in brackets and what it said, as Zero Hour's
# `ConnectionManager::processChat` writes it (08-sessions.md, Chat).
chat-line = [{ $name }] { $text }
