# Zero Hour's audio

How Zero Hour plays its sounds, voices and music, how OpenRA does the same, and what the engine holds of it, read on 27 October 2026 from [GeneralsX](https://github.com/fbraz3/GeneralsX) (`AudioEventInfo.h`, `INIAudioEventInfo.cpp`, `AudioEventRTS.cpp`, `GameAudio.cpp`, `MilesAudioManager.cpp`, `CommandXlat.cpp`, `ThingTemplate.cpp`, `ProductionUpdate.cpp`), the install's `INIZH.big` (`AudioSettings.ini`, `SoundEffects.ini`, `Voice.ini`, `Speech.ini`, `Music.ini`, `MiscAudio.ini`, `FXList.ini`, `Weapon.ini`, `Default\`), its audio archives and `Data\Scripts\SkirmishScripts.scb`, rodio 0.22's `spatial.rs` and bevy_audio 0.20's features, and the engine's code.

## The files

- **3,530 sound files in the Zero Hour archives, 5,108 in the base game's.** `AudioZH.big`, `AudioEnglishZH.big`, `SpeechZH.big`, `SpeechEnglishZH.big` and `MusicZH.big`, and the base game's `Audio.big`, `AudioEnglish.big`, `Speech.big`, `SpeechEnglish.big` and `Music.big` under `ZH_Generals\`. Of the Zero Hour archives' 3,523 WAVs, 2,572 are IMA ADPCM (format tag 17, 4 bits, most 44.1 kHz mono) and 951 PCM (16 bits, most 22.05 kHz mono); the music is 56 MP3s, 192 MB.
- **An event's files are named by their stem.** `AudioSettings.ini` gives the root `Data\Audio`, the folders `Sounds`, `Tracks` and `Speech` and the extension `wav`; a sound's path is `Data\Audio\Sounds\<stem>.wav`, its language's folder `Sounds\English\` taken first when it holds the file (`AudioEventRTS::adjustForLocalization`), and a track's `Data\Audio\Tracks\<Filename>`.
- **What the events name.** `SoundEffects.ini` holds 743 events naming 1,816 stems, 135 MB of files, 25 stems of no file; `Voice.ini` 666 events naming 2,074 stems, 122 MB, 19 of no file; `Speech.ini` 2,568 dialog events, the campaign's and EVA's.

## An event

- **An event is a list of files and how to play them.** `AudioEvent` takes `DefaultSoundEffect`'s fields first: `Volume` 100 %, `MinVolume` 40 %, `Priority` high, `Control` random, `Limit` 4, `MinRange` 175, `MaxRange` 800, `Type` ui player. Its fields: `Sounds`, the stems; `Volume` and `VolumeShift`, a percent, each play drawing its volume between `1 + VolumeShift` and 1 of `Volume`; `PitchShift min max`, in percent, a play's pitch drawn between them; `Delay`; `Limit`; `LoopCount`; `Priority`; `Type`; `Control`; `MinRange` and `MaxRange`; `LowPassCutoff`; and `Attack`, `Decay` and `SoundsNight`, `SoundsEvening`, `SoundsMorning` (`AudioEventInfo::m_audioEventInfo`).
- **A play draws its file.** Of `Control = random`, a file drawn at random, the next one when it draws the last one played and the list holds more than 2; else each play the next file in turn (`AudioEventRTS::generateFilename`).
- **`Type` says where and to whom.** `ui` plays flat, `world` at its place, `global` at a range of 5,000 to 500,000; `player`, `allies`, `enemies` or `everyone` says who hears it, by its owner's relation to the local player; a sound of no `shrouded` is not heard where the local player's shroud lies (`AudioManager::shouldPlayLocally`). Of the sound effects, 403 are `world shrouded everyone`, 190 `world everyone`, 63 `ui player`; voices are `ui voice player`.
- **A limit refuses or interrupts.** At most `Limit` plays of an event at once, 0 for none; a play past it is dropped, or, of `Control = interrupt`, stops the oldest (`MilesAudioManager::doesViolateLimit`). Past the device's samples, 25 positional and 4 flat (`SampleCount3D`, `SampleCount2D`), a play of a higher priority stops one of the lowest.

## Where a sound is heard

- **The microphone stands between the ground and the camera.** From the camera's ground point toward the camera, up to 50 above the ground (`MicrophoneDesiredHeightAboveTerrain`) or a third of the way (`MicrophoneMaxPercentageBetweenGroundAndCamera`), whichever is nearer, facing the camera's heading (`AudioManager::update`).
- **A near camera is louder.** Positional sounds play at 80 % (`ZoomSoundVolumePercentageAmount` 20 %), rising linearly to 100 % as the camera comes from 425 to 130 of the microphone (`ZoomMaxDistance`, `ZoomMinDistance`).
- **The release game falls off as the inverse of distance and cuts at the range's end.** A positional play's volume is its volume times its class's, times `MinRange / distance` past `MinRange`, and 0 at `MaxRange` and past (`MilesAudioManager::getEffectiveVolume` before GeneralsX's change). It passes Miles `AIL_set_3D_sample_distances(sample, MinRange, MaxRange)`, whose parameters are `max_dist, min_dist`, so Miles' own fall-off starts past `MaxRange`, where the play is cut already.
- **TheSuperHackers fade to the range's end.** A change of 3 March 2026 (#2369) drops the inverse fall-off for `1 − ((distance − MinRange) / (MaxRange − MinRange))⁴`, on by default and off by `Use3DSoundRangeVolumeFade = No`, "as originally intended", so a sound no longer stops at `MaxRange`.
- **Each class has its volume.** Sounds 80 %, positional sounds 80 %, speech 70 %, music 55 % (`DefaultSoundVolume`, `Default3DSoundVolume`, `DefaultSpeechVolume`, `DefaultMusicVolume`); flat sounds 10 % under positional ones (`Relative2DVolume`).

## What plays a sound

- **A weapon's fire.** 231 weapons give a `FireSound`, played at the firer as it fires, 37 of them a `FireSoundLoopTime` that loops it while the weapon fires again.
- **An effect list.** 322 `Sound` nuggets of `FXList.ini` name an event, played at the effect's place, as a hit, a detonation and most deaths play.
- **A unit's voices.** An object names `VoiceSelect` (620 lines), `VoiceMove` (386), `VoiceAttack` (380), `VoiceCreated` and others; `SoundMoveStart` (277) and `SoundAmbient` (312) and the `UnitSpecificSounds` block name its other sounds.
- **The voice of a selection and an order.** `pickAndPlayUnitVoiceResponse` walks the selected drawables in their order: a new selection plays the first one's `VoiceSelect`, a move or an attack move the first's `VoiceMove`, an attack the first's `VoiceAttack`, a special case, as a crush or a build, replacing it.
- **A unit made.** `ProductionUpdate` plays a trained unit's `VoiceCreated` for its owner as it leaves.
- **Speech.** EVA's announcements (`Eva.ini`) and the radar's, the money's and the UI's sounds (`MiscAudio.ini`).

## Music

- **A track is a file.** `Music.ini` names 68 tracks, each of `Filename`; `Game_USA_01` to `11`, `Game_CHI_01` to `10` and `Game_GLA_01` to `11` play in a match, `Game_Silent` 60 s of silence.
- **The skirmish scripts play the player's faction's tracks.** `SkirmishScripts.scb` holds, for each faction, a cycle of its `Game_` tracks with `Game_Silent` between them, which restarts at its end, and events that play silence as the player loses an important building or a track as it builds its superweapon (its strings "China Music Track 2 Start", "Music Restart Cycle", "Music Nuke").

## OpenRA

- **Sounds are an actor's traits.** `AttackSounds` plays at an attack, `AmbientSound` loops, `Voiced` names a voice set whose voices `Voices.yaml` lists by order, and the first selected actor with a voice answers a selection and an order.

## What the engine holds

- **No sound.** The client has no audio; the workspace's Bevy has no `bevy_audio`.
- **Effects play lists of particle systems.** The client's effects play a list where a fire, a hit, a death phase or a projectile's end plays (`ParticleRun::play`); the import counts each `Sound` nugget as a loss.
- **bevy_audio decodes by rodio's features.** bevy_audio's `wav` takes `hound`, PCM alone, and its `symphonia-wav` rodio's `wav`, symphonia's WAV and PCM; IMA ADPCM needs rodio's `symphonia-adpcm`, and MP3 bevy_audio's `mp3`.
- **rodio's spatial sound falls off as the inverse square.** `Spatial` sets each ear's volume to `min(1, 1 / distance²)` times its side's share, with no range.

## A play's portions, the shroud and EVA

Read on 17 December 2026 from GeneralsX (`AudioEventRTS.cpp`, `MilesAudioManager.cpp`, `GameSounds.cpp`, `FiringTracker.cpp`, `Eva.cpp`, `Eva.h`, `Radar.cpp`, `Object.cpp`, `Player.cpp`, `InGameUI.cpp`, `SpecialPowerModule.cpp`), the install's `SoundEffects.ini`, `Voice.ini`, `Eva.ini`, `Weapon.ini` and `FXList.ini`, and rodio 0.22.2 and bevy_audio 0.20.1.

- **A play is an attack, its files and a decay.** A new play draws one of `Attack`'s files and one of `Decay`'s, plays the attack first, then its files, then the decay (`AudioEventRTS::generatePlayInfo`, `advanceNextPlayPortion`); a portion starts as the one before completes (`MilesAudioManager::notifyOfAudioCompletion`).
- **A loop plays its files again, each with a new draw.** Of `Control = loop`, each file that completes draws the next file and a new delay and plays it, while `LoopCount` lasts: 0, the default, loops for good, `n` plays `n` files (`AudioEventRTS::decreaseLoopCount`, `hasMoreLoops`, `MilesAudioManager::startNextLoop`). A play's file picks are its own (`AudioEventRTS::m_playingAudioIndex`).
- **The delay waits before the first portion and before each loop's file.** `Delay min max` draws a time in milliseconds as each file is drawn; a request waits while it is a logic frame or longer, one frame's time off each frame (`shouldProcessRequestThisFrame`, `adjustRequest`), and a loop's next file waits the same way (`startNextLoop`'s re-request).
- **A stop lets the file playing end, then the decay plays.** A stop of a sound sets its `m_requestStop`; the loop then starts no file, and the decay follows (`MilesAudioManager::stopAudioEvent`, `startNextLoop`); a play waiting on its delay is dropped.
- **A weapon's loop is held by its shots.** Of a `FireSoundLoopTime`, a shot starts the fire sound at the firer if none plays, and every shot holds it that long past itself; the tracker stops it at that time (`FiringTracker::shotFired`, `update`).
- **What the events give.** Of the 1,409 events of `SoundEffects.ini` and `Voice.ini`, 152 name an attack, 147 a decay, 126 a delay, 16 a low pass and 246 loop, one of `LoopCount = 6`, the rest for good; of the loops, 159 draw among several files with no delay, 71 with a delay. The weapons' and the effect lists' looping events are 5, all fire sounds held by a `FireSoundLoopTime`: `AvengerPaintWeaponLoop`, `DragonTankWeaponLoop`, `FrequencyJammerWeaponLoop`, `MicrowaveWeaponLoop`, `ToxinTractorWeaponLoop`.
- **A shrouded sound is not heard where the shroud lies as it starts.** Of `Type` with `shrouded`, a positional play whose place is not clear to the local or observed player's shroud is not played (`SoundManager::canPlayNow`); the check is made as the play starts. 470 events are shrouded.
- **A low pass muffles a play off screen.** Of `LowPassCutoff`, a positional play that starts off the screen plays with Miles' occlusion at `1 − LowPassCutoff` (`MilesAudioManager::playSample3D`); 16 events give it, 50 % but `ComancheSpinExplosion`'s 60 %.
- **rodio chains sources and filters them.** `source::from_factory` plays the sources a closure gives one after another, each with its own channels and rate; `Source::delay` and `source::Zero` give silence; `Source::low_pass` filters a source at a frequency. bevy_audio plays any asset of `Decodable`, whose decoder is a rodio `Source`, and takes its playback's speed and volume as for a file.
- **EVA checks its messages each logic frame.** A message is flagged by the code of its event: an attack on the player's structure of `MP_COUNT_FOR_VICTORY` (`BaseUnderAttack`) or an ally's (`AllyUnderAttack`) as the radar's attack event is made (`Radar::tryUnderAttackEvent`), a lost unit or building of the player (`Object::onDie`), a superweapon detected as it is built (`Player::onStructureConstructionComplete`), launched (`SpecialPowerModule`) or ready (`InGameUI`), each own, ally's or enemy's; low power is checked of the player itself (`Eva::shouldPlayLowPower`). A flagged message not already waiting or played within its pause is queued; each frame with no EVA speaking, the queued message of the highest `Priority` plays, a random one of its side's `Sounds`, and stays as played for `TimeBetweenChecksMS`; one that waited `ExpirationTimeMS` unplayed is dropped (`Eva::update`, `processPlayingMessages`). A message of no `EvaEvent` is never queued.

## A unit's sounds

Read on 17 December 2026 from GeneralsX (`AIStates.cpp`, `Drawable.cpp`, `TurretAI.cpp`, `JetAIUpdate.cpp`, `SpectreGunshipUpdate.cpp`, `ThingTemplate.cpp`, `INI.cpp`, `ActiveBody.cpp`, `GameSounds.cpp`, `MilesAudioManager.cpp`), and the install's object INIs, `SoundEffects.ini` and `Voice.ini`.

- **A move plays its start, or holds its loop, from each move's start.** Entering the move state, as a move order or an attack's approach starts it, a unit plays its `SoundMoveStart`, or, of a name of none, holds its `SoundMoveLoop` until the state exits; worse than `DAMAGED`, really damaged or rubble, it takes the `Damaged` ones alike and falls back to no undamaged one (`AIInternalMoveToState::onEnter`, `startMoveSound`, `onExit`). The pick is made as the move starts.
- **An ambient sound plays while its drawable lives, by its damage.** A drawable starts its `SoundAmbient` as it is made, and again as its damage state changes, the damage's own, or, of a damaged or really damaged state of none, the undamaged one, and of rubble its `SoundAmbientRubble` alone (`Drawable::startAmbientSound`, `setBodyDamageState`). A loop for good that does not play, as one the distance stopped, starts again each frame (`Drawable::update`); a stop lets its file end.
- **A jet's ambient sound is its engines'.** A jet of `JetAIUpdate` not made at a helipad enables its ambient sound while it takes off, lands, flies above the ground, moves or waits for a path, and disables it otherwise (`JetAIUpdate::update`).
- **A turret holds its loop while it turns.** `TurretAI` starts its unit's `UnitSpecificSounds` `TurretMoveLoop` in a frame its turret turns or pitches, and stops it in one it does not (`TurretAI::updateTurretAI`); no code reads `TurretMoveStart`.
- **A jet's afterburners play as they light.** `JetAIUpdate::friend_enableAfterburners` plays its `Afterburner` as it sets `JETAFTERBURNER`, at its takeoff's pause, and removes it as it clears it; the Spectre gunship plays its own as its orbit starts (`SpectreGunshipUpdate`).
- **A field's `NoSound` clears it.** `INI::parseDynamicAudioEventRTS` clears an object's sound field of `NoSound` and names any other token; `UnitSpecificSounds` starts its block again and names each token as it is (`ThingTemplate::parsePerUnitSounds`).
- **A damage state is a share of the most life.** Above `UnitDamagedThreshold` a body is pristine, above `UnitReallyDamagedThreshold` damaged, above 0 really damaged, and rubble at 0 (`calcDamageState`).
- **A positional play is not heard past its range.** A play of a place at `MaxRange` or farther from the listener does not start, and a playing one whose volume its distance takes under `MinSampleVolume`, 2 %, stops; a `GLOBAL` or critical event is heard however far (`SoundManager::canPlayNow`, `MilesAudioManager::processPlayingList`, `getEffectiveVolume`).
- **What the objects give.** Of the objects' fields, 312 name a `SoundAmbient`, of 191 events, 190 of files, 185 of them loops for good; 277 a `SoundMoveStart`, of 31 events, 30 of files, none a loop; 177 a `SoundMoveStartDamaged`; 5 a `SoundMoveLoop`, 3 events of files; 3 each a damaged and a really damaged ambient sound, of the dam and the chemical bunker; 76 a `SoundAmbientRubble`, the dam's alone of files; 248 a `TurretMoveLoop`, of the Overlord's and the Nuke Cannon's alone of files; and 40 an `Afterburner`, the Raptor's of the jets and the Spectre gunship's, neither a loop. Of the ambient sounds' events, 90 give no `Limit`.

