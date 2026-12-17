# Zero Hour's control bar

How Zero Hour draws its control bar, its tooltips and the clock of a button, read on 17 December 2026 from [GeneralsX](https://github.com/fbraz3/GeneralsX) (`ControlBar.cpp`, `ControlBarCommand.cpp`, `ControlBarScheme.cpp`, `ControlBarScheme.h`, `Radar.cpp`, `Radar.h`, `GadgetPushButton.cpp`, `W3DPushButton.cpp`, `W3DDisplay.cpp`) and the install's `WindowZH.big` and `INIZH.big`.

## The layout

- **`ControlBar.wnd` is the bar's windows.** Its root, `ControlBarParent`, spans (0, 416) to (799, 599) of 800 by 600; under it stand the command window of `ButtonCommand01` to `ButtonCommand14`, the production queue of `ButtonQueue01` to `ButtonQueue09`, 46 by 34 pixels each in 3 rows of 3 from (622, 484), the selected unit's `WinUnitSelected` with its `CameoWindow` and `UnitUpgrade1` to `UnitUpgrade5`, the radar's `LeftHUD` at (7, 443) to (174, 595), `MoneyDisplay` at (360, 437) to (439, 456), `PowerWindow` at (261, 473) to (544, 480), the generals' experience bar `GeneralsExp`, and the buttons `ButtonOptions`, `ButtonIdleWorker`, `ButtonPlaceBeacon`, `PopupCommunicator`, `ButtonGeneral` and the bar's minimize toggle `ButtonLarge`; the beacon's, the site's, the observer's and the timer's windows stand hidden in the command window's place.
- **Markers and windows that draw nothing.** `BackgroundMarker` and `ForegroundMarker` are windows of `NOINPUT`, which takes no input, whose places among the root's children `ControlBarScheme` draws its layers at; a window of `DRAWCALLBACK = "W3DNoDraw"` draws nothing whatever its images. `ControlBarParent` is `ENABLED+BORDER+SEE_THRU`, so its rectangle takes the pointer and draws nothing.
- **What starts hidden or disabled.** `CommandWindow` and `UnderConstructionWindow` start `HIDDEN`, shown by what is selected; `ButtonIdleWorker` and `ButtonGeneral` start without `ENABLED`. The command window lays its 14 buttons in 7 columns of 2, `ButtonCommand02` under `01`.
- **The money's text.** `MoneyDisplay` shows `GUI:ControlBarMoneyDisplay`, `$ %d` in English, formatted with the player's money.
- **Other layouts beside it.** `ControlBarPopupDescription.wnd` is a button's tooltip, `GenPowersShortcutBarUS.wnd`, `…China.wnd` and `…GLA.wnd` the powers' shortcut bars, `InGameChat.wnd` the chat's entry, and `Diplomacy.wnd` the diplomacy screen.

## The scheme

- **A scheme by side.** `ControlBarScheme.ini` gives a `ControlBarScheme` for each side, `America`, `China`, `GLA`, `Observer` and each general's, made at `ScreenCreationRes X:800 Y:600`; `ControlBarSchemeManager::setControlBarSchemeByPlayer` takes the scheme of the player's side of the widest `ScreenCreationRes`, else the one named `Default`, and `Observer`'s for a player of no side. A later block of a scheme's name starts it again.
- **A scheme sets its buttons.** `ControlBarScheme::init` sets each of the bar's buttons' images by state and, where the scheme gives its corners, its rectangle, scaled from the scheme's resolution; `ButtonLarge` takes `ToggleButtonDownOn` enabled and `ToggleButtonDownIn` highlighted, and `WinUAttack` `UAttackButtonEnable` enabled and `UAttackButtonHightlited` as its disabled image. `RightHUD` shows `RightHUDImage` while no portrait shows, `WinUnitSelected` hidden then.
- **A scheme's images.** A scheme names each of the bar's buttons' images by state, as `OptionsButtonEnable SAOptions` and `OptionsButtonHightlited SAOptionsH`, their rectangles, as `OptionsUL X:184 Y:490`, the queue's button image, the right HUD's logo, the experience bar's image, the colors of a button's border by its kind, and `ImagePart`s, each a mapped image at a `Position` and a `Size` on a `Layer` from 0 to 5; America's art is one part, `InGameUIAmericaBase`, 800 by 191 at (0, 408) on layer 4.
- **Layers over and under the windows.** `drawBackground` draws layers 5 to 3 before the windows and `drawForeground` layers 2 to 0 after them, 0 on top (`MAX_CONTROL_BAR_SCHEME_IMAGE_LAYERS` 6, `CONTROL_BAR_SCHEME_FOREGROUND_IMAGE_LAYERS` 3), each layer's parts in the order the scheme adds them; a part of a layer out of 0 to 5 is put on 0. An `AnimatingPart` moves an image part along a path, which the parts above do not hold.
- **Stretched to the screen.** A part draws at its position times the display's width over 800 and its height over 600, each axis apart, so a wider screen stretches the bar.

## A button's clock

- **The remaining time darkens.** `GadgetButtonDrawInverseClock` marks a push button to draw, once, `drawRemainingRectClock`: the part of the button the hand of a clock from twelve o'clock has not swept at `percent`, in the scheme's `BuildUpClockColor`, black at alpha 160 in America's; the whole button at 0, and nothing from 100.
- **What draws it.** The queue's first button draws the clock of its production's percent (`ControlBarCommand.cpp`), a weapon slot's button while its clip reloads, and a power's button while it is not ready.

## The tooltip

- **A label and a description.** A `CommandButton`'s `TextLabel` names it and its `DescriptLabel` describes it; `ControlBarPopupDescription.wnd` shows the name, the cost and the description under the cursor.

## The powers' shortcut bar

Read 2026-12-17 from GeneralsX's `ControlBar.cpp`, `Player.cpp` and `W3DPushButton.cpp`, and the release game's `PlayerTemplate.ini`, `CommandSet.ini`, `CommandButton.ini` and `GenPowersShortcutBar*.wnd`.

- **A template names its bar.** A `PlayerTemplate` names its `SpecialPowerShortcutCommandSet`, as `SpecialPowerShortcutUSA`, its layout, `SpecialPowerShortcutWinName`, one of `GenPowersShortcutBarUS.wnd`, `…China.wnd` and `…GLA.wnd`, and `SpecialPowerShortcutButtonCount`, 9 to 11; `initSpecialPowershortcutBar` makes no bar of a count of 0 or no layout, and takes at most `MAX_SPECIAL_POWER_SHORTCUTS`, 11.
- **Its windows.** Each layout's `GenPowersShortcutBarParent`, `ENABLED+SEE_THRU` of `W3DNoDraw`, spans (752, 3) to (800, 429) of 800 by 600, on the screen's right edge, and holds 11 `ButtonParent%d`, 48 by 41 framed by `SATraySmall` and stacked up from `ButtonParent1` at (752, 388), each with its `ButtonCommand%d`, a push button of no image of its own.
- **Its buttons.** A shortcut set's buttons are `SPECIAL_POWER_FROM_SHORTCUT`, each of the `SpecialPower` a building's `SPECIAL_POWER` button fires, of the same `ButtonImage` but for the Tank general's paradrop, `SNBattlemaster` against `SSTankDrop`; besides them, the Sneak Attack's `SPECIAL_POWER_CONSTRUCT_FROM_SHORTCUT` and the carriers' `SELECT_ALL_UNITS_OF_TYPE`.
- **The fill.** `populateSpecialPowerShortcut` hides every button and frame, then goes through the set's places up to the count, skips a button whose upgrade the player lacks, one of `NEED_SPECIAL_POWER_SCIENCE` whose power no object of the player's holds or whose science the player lacks, and a selection of a type the player has none of, and shows each other at the next button from the first, of the command's images, which a science of the button's `Science` list the player holds replaces with its purchase button's (`copyImagesFrom`). The parent shows while the player holds a shortcut power, and slides in and out (`animateSpecialPowerShortcut`).
- **The source.** `findMostReadyShortcutSpecialPowerOfType` passes over an object under construction, sold or dead, takes the first whose power's ready frame has come, else the one of the lowest ready frame, a disabled one's counted as `UINT_MAX - 10`; a click fires the power from it.
- **Its clock.** `SpecialPowerModule::getPercentReady` is 1 less what remains to the ready frame over the template's `ReloadTime`, held while paused; a button not ready draws `GadgetButtonDrawInverseClock` of a hundred times it, rounded down, which `W3DPushButton` draws with `drawRemainingRectClock`, the queue's clock.

## Radar events

- **An event is a ring on the radar.** `Radar::createEvent` keeps up to `MAX_RADAR_EVENTS`, 64, events, the oldest replaced, each a place, a type of `RadarEventType`, `CONSTRUCTION`, `UPGRADE`, `UNDER_ATTACK`, `INFORMATION`, `BEACON_PULSE`, `INFILTRATION`, `BATTLE_PLAN`, `STEALTH_DISCOVERED`, `STEALTH_NEUTRALIZED` or `FAKE`, two colors, `UNDER_ATTACK`'s red and light red, a time to live, 4 s by default, and a fade over its last 0.5 s; `getLastEventLoc` gives the last event's place, which a key jumps the camera to; `tryUnderAttackEvent` makes the attack's event of an object that is hit, unless an event of its type stands within 250 units of it and came less than 10 s before (`tryEvent`).
