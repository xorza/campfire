# Effects left

The proposal of the roadmap's R27: a player of an imported Zero Hour sees the view shake at a blast near it and a flash of light light the ground round it, scorches stay on the ground, tracers fly from a machine gun, streaks, volumes and drawn objects fly as particles and smoke drifts on the wind, a hurt unit smokes and burns at its bones, a veteran shows its level, and a unit dies by the death its killing blow gave it.

## Decisions

- **A shake is an effect's.** An effect list may shake the view by a strength, the world units it moves the view at its epicenter, and the effects file names how a shake carries: its range, the most the view's strength reaches, the share of it each step keeps and the strength below which it stills. A shake draws an angle, and within the range adds its strength times the share of the range its epicenter's distance from the camera's pivot leaves; each step offsets the camera and its pivot together by the strength along the angle, keeps its share and turns the angle half a turn, as `W3DView::shake` and `stepView` do. The import takes each kind's intensity, the range and the most from `GameData.ini`, and `stepView`'s 0.75 and 0.01. Refused: retail's strength of 3 set past the most, a constant beside the data's most that makes a shake past 10 weaker than one at it; a shake by drawn frame, which TheSuperHackers moved to the fixed step, as a frame rate would change its length.
- **A light pulse is a Bevy point light.** An effect list may pulse lights, each of a color, a radius and the steps it rises and falls over, and the effects file names the most alive at once, past which a pulse lights nothing, as the terrain lights the first 20 of its dynamic lights (`MAX_ENABLED_DYNAMIC_LIGHTS`). A pulse is a point light at the effect's place whose range is 1 plus its radius, as `createLightPulse` sets its attenuation, and whose color and range each step takes the share `W3DDynamicLight::On_Frame_Update` gives: up its rise, then down its fall, gone at its end. Its strength gives half the full light at half its range, where the original's linear attenuation gives half. The import drops a pulse below 20 of radius, which `createLightPulse` draws none of. Refused: a material or a shader of the engine's for a linear falloff, as Bevy's point light is the pipeline's and every game's.
- **What the pulses leave out, planned.** The falloff, which Bevy's lights take by the inverse square within their range where the original's is linear, the ambient a pulse adds, and a pulse's radius by its object's size, which takes its `Radius`.
- **Scorches, planned.** A list's scorch marks the ground with a mark of its kind and radius, which stays.
- **Tracers, planned.** A list's tracer flies a streak from the effect's place to its target.
- **Particles of streaks, volumes and drawings, and wind, planned.** A system may draw its particles as a streak, a volume or a drawing, and move them on the wind.
- **Effects at bones, planned.** A look plays lists at its bones by its unit's damage, as `BoneFXUpdate` does, and a list may play another at a bone.
- **Veterancy's effects, planned.** A unit that gains a level shows it.
- **A death by its type, planned.** A blow gives its death a type, and a type's look and its wreck play its death.

## Checks

- Batch 1: a shake's carry and its steps, a pulse's rise and fall and the most, each in the client's tests, the effects file's shakes and pulses in its tests, the import's shakes, pulses and drops in its tests, and the effects in the Zero Hour check's golden file.
