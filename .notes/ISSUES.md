# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

- **Navigation.** A unit whose locomotor moves on water walks as a ground unit and goes round the water walls of an imported Zero Hour map, as the spy drone in a skirmish and the civilian boats; the options are a kind of walker of its own that the water's walls do not hold, or a layer of water beside the ground's.

## Research

- **CI.** A macOS job of `CI` at times ends cancelled about 15 minutes after it starts, of no step run, the `check` job's and the `cross-verify` job's alike, as in runs 50032969473, 50054079288 and 50069187113, so the run ends red with every other job green.
- **Client.** A match of the imported Zero Hour starts with 11 conditions of its looks over `UnitLooks::MOST_TESTS`, each logged and left untested, from `upgrade_chinaoverlordpropagandatower_created` to `using_weapon_c`.
- **Import.** Retail's particle systems `MicrowaveEmitter` and `GPSMicrowaveScambler` name `SMUDGE.tga`, which the game draws as a smudge that blurs what lies behind it, and the import drops them as of a texture no archive holds.
- **Relays.** `relay_writer::tests::a_relay_takes_an_event_it_holds_one_in_the_place_of_and_refuses_one_that_expired` failed once at its line 45 in a full `cargo xtask test` run and passed alone, its expired event's refusal not reached.

## Ready

- **Client.** The shell's lobby hosts no session: Zero Hour's Host and Direct Connect draw disabled, and a session is listed only by a server started apart with `--relay`.
- **Client.** The shell's lobby has no chat, no list of the chosen session's players and no player's name: Zero Hour's lists and entries for them draw disabled.
- **Client files.** `TeamPaint` and the `team` field of a material's extras name a paint of the color a unit wears, its player's or its team's, as a team's alone.
- **Package.** A package's text takes no arguments, so the control bar's money shows its amount without Zero Hour's `$ %d`, and a site's window its percent without its text.
