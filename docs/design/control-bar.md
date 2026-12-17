# The control bar

The proposal of the roadmap's R26: a player of an imported Zero Hour plays under the original's control bar, its art, its minimap, its panel and its queue in their windows, reads a button's description in its tooltip, sees a clock sweep a button while its work runs, fires a power from the powers' shortcut bar, sees radar events and allies' beacons on the minimap, chats, and opens the diplomacy screen ([Zero Hour's control bar](../research/zero-hour-control-bar.md)).

## Decisions

- **A tooltip shows a description.** An action's look and a command's look may name a description, a text of its package, which the tooltip shows on the lines under the button's name, key, cost and time, as `ControlBarPopupDescription.wnd` shows a button's `DescriptLabel` under its `TextLabel`; the import writes each button's `DescriptLabel` from the string table. Refused: the description among the action's keys in the rules, which the sim never reads.
- **A button's clock shows what remains.** The HUD file chooses how a button shows its work's progress: a bar along its foot, as StarCraft II's command card shows it, or a clock of its color that darkens the part the hand from twelve o'clock has not swept, as Zero Hour's `drawRemainingRectClock` darkens it, the import taking `BuildUpClockColor` of the schemes. The clock is Bevy UI's conic gradient of hard stops, which draws it whole on the GPU. Refused: a UI material of the engine's, a shader for what Bevy's gradients already draw; a mesh of triangles built again each frame.
- **A cooling cast's clock, planned.** A cast's button draws the clock of its cooldown, as `ControlBarCommand.cpp` draws a power's; its slot's times hold the tick its cooldown is ready but not the tick it began, so the clock waits for the shortcut bar, which needs the same.
- **The control bar is a layout, planned.** The HUD file may name a control bar: a layout, imported from `ControlBar.wnd`, the windows its parts draw in, and art by the player's faction, imported from `ControlBarScheme.ini`.
- **The powers' shortcut bar, planned.** A bar of the player's powers, each its button and its clock, fires a power as its building's button does.
- **Radar events, planned.** The minimap rings an attack on the player's units and a beacon.
- **Beacons, planned.** A player places a beacon its allies see.
- **Chat, planned.** A player writes to all or to its allies.
- **The diplomacy screen, planned.** A screen lists the players, their teams and their state.

## Checks

- Batch 1: a tooltip's description and the queue head's clock, each in the client's tests of the panel, and the import's descriptions and clock color in its tests and the Zero Hour check's golden file.
