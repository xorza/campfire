# Zero Hour's control bar

How Zero Hour draws its control bar, its tooltips and the clock of a button, read on 17 December 2026 from [GeneralsX](https://github.com/fbraz3/GeneralsX) (`ControlBar.cpp`, `ControlBarCommand.cpp`, `ControlBarScheme.cpp`, `ControlBarScheme.h`, `Radar.cpp`, `Radar.h`, `GadgetPushButton.cpp`, `W3DPushButton.cpp`, `W3DDisplay.cpp`) and the install's `WindowZH.big` and `INIZH.big`.

## The layout

- **`ControlBar.wnd` is the bar's windows.** Its root, `ControlBarParent`, spans (0, 416) to (799, 599) of 800 by 600; under it stand the command window of `ButtonCommand01` to `ButtonCommand14`, the production queue of `ButtonQueue01` to `ButtonQueue09`, 46 by 34 pixels each in 3 rows of 3 from (622, 484), the selected unit's `WinUnitSelected` with its `CameoWindow` and `UnitUpgrade1` to `UnitUpgrade5`, the radar's `LeftHUD` at (7, 443) to (174, 595), `MoneyDisplay` at (360, 437) to (439, 456), `PowerWindow` at (261, 473) to (544, 480), the generals' experience bar `GeneralsExp`, and the buttons `ButtonOptions`, `ButtonIdleWorker`, `ButtonPlaceBeacon`, `PopupCommunicator`, `ButtonGeneral` and the bar's minimize toggle `ButtonLarge`; the beacon's, the site's, the observer's and the timer's windows stand hidden in the command window's place.
- **Other layouts beside it.** `ControlBarPopupDescription.wnd` is a button's tooltip, `GenPowersShortcutBarUS.wnd`, `…China.wnd` and `…GLA.wnd` the powers' shortcut bars, `InGameChat.wnd` the chat's entry, and `Diplomacy.wnd` the diplomacy screen.

## The scheme

- **A scheme by side.** `ControlBarScheme.ini` gives a `ControlBarScheme` for each side, `America`, `China`, `GLA`, `Observer` and each general's, made at `ScreenCreationRes X:800 Y:600`; `ControlBarSchemeManager::setControlBarSchemeByPlayer` takes the scheme of the player's side, `Observer` for a player of none.
- **A scheme's images.** A scheme names each of the bar's buttons' images by state, as `OptionsButtonEnable SAOptions` and `OptionsButtonHightlited SAOptionsH`, their rectangles, as `OptionsUL X:184 Y:490`, the queue's button image, the right HUD's logo, the experience bar's image, the colors of a button's border by its kind, and `ImagePart`s, each a mapped image at a `Position` and a `Size` on a `Layer` from 0 to 5; America's art is one part, `InGameUIAmericaBase`, 800 by 191 at (0, 408) on layer 4.
- **Layers over and under the windows.** `drawBackground` draws layers 5 to 3 before the windows and `drawForeground` layers 2 to 0 after them, 0 on top (`MAX_CONTROL_BAR_SCHEME_IMAGE_LAYERS` 6, `CONTROL_BAR_SCHEME_FOREGROUND_IMAGE_LAYERS` 3).
- **Stretched to the screen.** A part draws at its position times the display's width over 800 and its height over 600, each axis apart, so a wider screen stretches the bar.

## A button's clock

- **The remaining time darkens.** `GadgetButtonDrawInverseClock` marks a push button to draw, once, `drawRemainingRectClock`: the part of the button the hand of a clock from twelve o'clock has not swept at `percent`, in the scheme's `BuildUpClockColor`, black at alpha 160 in America's; the whole button at 0, and nothing from 100.
- **What draws it.** The queue's first button draws the clock of its production's percent (`ControlBarCommand.cpp`), a weapon slot's button while its clip reloads, and a power's button while it is not ready.

## The tooltip

- **A label and a description.** A `CommandButton`'s `TextLabel` names it and its `DescriptLabel` describes it; `ControlBarPopupDescription.wnd` shows the name, the cost and the description under the cursor.

## Radar events

- **An event is a ring on the radar.** `Radar::createEvent` keeps up to `MAX_RADAR_EVENTS`, 64, events, the oldest replaced, each a place, a type of `RadarEventType`, `CONSTRUCTION`, `UPGRADE`, `UNDER_ATTACK`, `INFORMATION`, `BEACON_PULSE`, `INFILTRATION`, `BATTLE_PLAN`, `STEALTH_DISCOVERED`, `STEALTH_NEUTRALIZED` or `FAKE`, two colors, `UNDER_ATTACK`'s red and light red, a time to live, 4 s by default, and a fade over its last 0.5 s; `getLastEventLoc` gives the last event's place, which a key jumps the camera to; `tryUnderAttackEvent` makes the attack's event of an object that is hit, unless an event of its type stands within 250 units of it and came less than 10 s before (`tryEvent`).
