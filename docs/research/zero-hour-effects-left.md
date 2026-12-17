# Zero Hour's effects left

What Zero Hour's effects do past its particle systems and its sounds, read on 17 December 2026 from [GeneralsX](https://github.com/fbraz3/GeneralsX) (`FXList.cpp`, `W3DView.cpp`, `W3DDisplay.cpp`, `W3DDynamicLight.cpp`, `BaseHeightMap.h`, `INI.cpp`, `GameCommon.h`) and the install's `INIZH.big` (`Data\INI\FXList.ini`, `Data\INI\GameData.ini`).

## The nuggets

- **What a list holds.** `TheFXListFieldParse` reads eight kinds of nugget: `Sound`, `RayEffect`, `Tracer`, `LightPulse`, `ViewShake`, `TerrainScorch`, `ParticleSystem` and `FXListAtBonePos`. Retail's `FXList.ini` holds 139 `ViewShake`, 65 `LightPulse`, 46 `TerrainScorch`, 18 `Tracer`, 5 `FXListAtBonePos` and no `RayEffect`.
- **Durations.** `INI::parseDurationUnsignedInt` reads milliseconds and rounds up to frames of 30 a second, `ceil(ms × 30 / 1000)`.

## The view's shake

- **The kinds.** `ViewShake`'s `Type` is `SUBTLE`, `NORMAL`, `STRONG`, `SEVERE`, `CINE_EXTREME` or `CINE_INSANE`, `NORMAL` by default; retail's lists use 40 `SUBTLE`, 27 `NORMAL`, 29 `STRONG` and 45 `SEVERE`. `GameData.ini` gives their intensities, 0.5, 1.0, 2.5, 5.0, 7.5 and 10.0, `MaxShakeIntensity = 10.0` and `MaxShakeRange = 150.0`.
- **A shake.** `W3DView::shake` draws an angle from 0 to 2π and keeps its cosine and its sine, then returns for an epicenter farther than `MaxShakeRange` from the view's position on the ground, `getPosition2D`; else it adds the kind's intensity times `1 − distance / MaxShakeRange` to the view's, and sets an intensity past `MaxShakeIntensity` to a constant `maxIntensity` of 3.0, the 10.0 of an older line left commented out.
- **Its steps.** `W3DView::stepView`, which TheSuperHackers run each fixed step rather than each drawn frame, offsets the view's position by the intensity along the angle while the intensity is above 0.01, then multiplies the intensity by 0.75 and turns the angle by π, "a stiff spring"; at or below 0.01 it sets the intensity and the offset to 0. `buildCameraPosition` adds the offset to the position the camera looks at, so the camera and its target move together.

## Light pulses

- **The nugget.** `LightPulse` reads `Color`, `Radius`, `RadiusAsPercentOfObjectSize`, `IncreaseTime` and `DecreaseTime`, its times as durations. Played at a position it calls `createLightPulse(position, color, 1, Radius, increase, decrease)`; played on an object of a `RadiusAsPercentOfObjectSize` above 0, it takes that share of the object's bounding circle in place of `Radius`. Retail's pulses take radii of 10 (7), 15 (19), 20 (4), 21 (1), 25 (7), 30 (18), 60 (4) and 100 (5), and the 5 of `FX_FlashBangGarrisonBuildingHit`, `FX_ToxinStreamGarrisonBuildingHit`, `FX_ToxinStreamUpgradedGarrisonBuildingHit`, `FX_DragonFlameGarrisonBuildingHit` and `FX_RangerCombatDropKill` 150 % of their object's, of a `Radius` of 100 where they set one.
- **The light.** `W3DDisplay::createLightPulse` returns where its inner radius and its attenuation's width add to less than `2 × PATHFIND_CELL_SIZE_F + 1`, 21, "it basically won't make any visual difference", so a pulse of a radius below 20 lights nothing. Else it takes a dynamic light of the scene, sets its ambient and its diffuse to the color, its far attenuation from the inner radius, 1, to the inner radius plus the width, and its fade, with the color and the range both fading. `BaseHeightMap.h` sets `MAX_ENABLED_DYNAMIC_LIGHTS` to 20.
- **The fade.** `W3DDynamicLight::On_Frame_Update`, each frame, counts the increase down first, its factor `(increase − left) / increase`, reaching 1 as it ends; then the decrease, its factor `left / decrease` after the count, the light off as the count reaches 0; a decrease of 0 never fades. The range's end is the factor times the full end, kept at or past the inner radius, and the ambient and the diffuse are the factor times the color.
