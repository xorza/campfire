use std::borrow::Cow;
use std::collections::BTreeMap;
use std::num::{NonZeroU16, NonZeroU32};

use campfire_client_files::LifeShare;
use campfire_client_files::{
    AnnounceWhen, Announcement, Announcer, Hearers, Listener, ModeMusic, Music, SoundClass,
    SoundCull, SoundEvent, SoundFile, SoundLimit, SoundLoops, SoundPick, SoundRange, SoundVolumes,
    SoundWhen, UnitSound, UnitVoices, Whose, ZoomBoost,
};
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::PackagePath;

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::NameSpace;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::ini::audio_ini::{AudioIni, AudioSettings, IniAudioEvent};
use crate::zero_hour::format::ini::eva_ini::EvaIni;
use crate::zero_hour::format::ini::object_ini::ini_railroad::IniRailroad;
use crate::zero_hour::format::ini::object_ini::ini_unit_sounds::IniUnitSounds;
use crate::zero_hour::format::ini::object_ini::ini_voices::IniVoices;
use crate::zero_hour::format::ini::special_power_ini::Superweapon;
use crate::zero_hour::format::mp3::Mp3Length;
use crate::zero_hour::format::wav::{WavEncoding, WavFile};
use crate::zero_hour::install::game_path;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::sound_drop_cause::SoundDropCause;
use crate::zero_hour::map::map_scripts::script_cues::NamedMusic;
use crate::zero_hour::rules::claimed_names::ClaimedNames;
use crate::zero_hour::rules::game_time;

/// The install's audio events as the effects file's sounds, each converted once as a weapon, an
/// effect or a look first names it (02-engine-core.md, An event is the game's, as data;
/// 09-zero-hour.md, A sound is PCM, the music the game's MP3): each file it names, its language's
/// first, read once and written as it converts, an IMA ADPCM WAV decoded to 16-bit PCM, a PCM WAV
/// and a track's MP3 kept as they are, so no file waits for the others; and what it drops of
/// each, counted.
#[derive(Debug)]
pub(crate) struct SoundImport<'a, R, W> {
    audio: &'a AudioIni,
    language: Option<&'a str>,
    read: R,
    write: W,
    events: BTreeMap<DeclaredName, SoundEvent>,
    /// Each event the import converted or dropped, by the game's name: its package's name, none
    /// for one dropped.
    named: BTreeMap<String, Option<DeclaredName>>,
    /// The names its events took, which two events of one name would share.
    taken: ClaimedNames,
    /// The pieces of music the maps' scripts set, by their package's names, and the names they took.
    mode_music: BTreeMap<DeclaredName, ModeMusic>,
    taken_music: ClaimedNames,
    /// Each file a sound or a track plays, by where the package holds it: how long it plays, in
    /// milliseconds, none for one that did not read, which was not written.
    files: BTreeMap<PackagePath, Option<u64>>,
}

/// What a type's unit sounds convert of: its object's sounds; when its ambient sound holds; the
/// tag its afterburners hold, none for a unit of none, whose afterburners' sound goes; the lives
/// of a damaged and a really damaged unit, as `LookFlags::damage_bands` gives them; and its
/// `RailroadBehavior`, of a railcar.
#[derive(Debug)]
pub(crate) struct UnitSoundSources<'a> {
    pub(crate) sounds: &'a IniUnitSounds,
    pub(crate) ambient: SoundWhen,
    pub(crate) burns: Option<DeclaredName>,
    pub(crate) bands: [LifeShare; 2],
    pub(crate) railroad: Option<&'a IniRailroad>,
}

/// What an announcer converts of: EVA's messages; the music's choice, whose values the factions
/// are; each faction, a value and its template's `Side`, by which a message's sounds are picked;
/// the tags of a unit whose attack or death a message tells; and the actions of each superweapon's
/// public powers.
#[derive(Debug)]
pub(crate) struct AnnouncerSources<'a> {
    pub(crate) eva: &'a EvaIni,
    pub(crate) choice: DeclaredName,
    pub(crate) factions: Vec<(DeclaredName, &'a str)>,
    pub(crate) tags: AnnouncedTags,
    pub(crate) superweapons: BTreeMap<Superweapon, Vec<DeclaredName>>,
}

/// The tags of the units EVA tells of: a building that counts for victory, as
/// `KINDOF_MP_COUNT_FOR_VICTORY` marks one, which a base's attack and a building's loss test, and
/// an infantry's and a vehicle's, which a unit's loss tests.
#[derive(Debug)]
pub(crate) struct AnnouncedTags {
    pub(crate) victory: DeclaredName,
    pub(crate) infantry: DeclaredName,
    pub(crate) vehicle: DeclaredName,
}

/// An announcement of a public cooldown's moment, of its actions and whose it is.
type Timed = fn(Vec<DeclaredName>, Whose) -> AnnounceWhen;

/// The base sides whose skirmish music the scripts play, each by the name its `Game_` tracks
/// take (`SkirmishScripts.scb`).
const SIDE_TRACKS: [(&str, &str); 3] = [("USA", "USA"), ("China", "CHI"), ("GLA", "GLA")];

/// The sound a caption's letter plays, `InGameUI::militarySubtitle`'s.
const CAPTION_LETTER: &str = "MilitarySubtitlesTyping";

/// A track of the install the package holds: its file, its volume, and how long it plays, in
/// milliseconds.
#[derive(Debug)]
struct ReadTrack {
    file: PackagePath,
    volume: f32,
    ms: u64,
}

/// The track the skirmish scripts play between two of a side's.
const SILENCE: &str = "Game_Silent";

impl<'a, R, W> SoundImport<'a, R, W>
where
    R: FnMut(&ArchivePath) -> Result<Option<Vec<u8>>, ZeroHourError>,
    W: FnMut(&PackagePath, &[u8]) -> Result<(), ZeroHourError>,
{
    /// An import of the events of `audio`, its files of the language `language` first, each
    /// file's bytes as `read` gives them, none for a file no archive holds, each converted file
    /// given to `write` once.
    pub(crate) const fn new(
        audio: &'a AudioIni,
        language: Option<&'a str>,
        read: R,
        write: W,
    ) -> Self {
        Self {
            audio,
            language,
            read,
            write,
            events: BTreeMap::new(),
            named: BTreeMap::new(),
            taken: ClaimedNames::new(NameSpace::Sound),
            mode_music: BTreeMap::new(),
            taken_music: ClaimedNames::new(NameSpace::Music),
            files: BTreeMap::new(),
        }
    }

    /// The package's name of the event the game names `name`, converted as it is first named;
    /// none for an event no file defines, or of no file that reads, written to `losses`.
    pub(crate) fn event(
        &mut self,
        name: &str,
        losses: &mut LossLog,
    ) -> Result<Option<DeclaredName>, ZeroHourError> {
        if let Some(converted) = self.named.get(name) {
            return Ok(converted.clone());
        }
        let converted = self.convert(name, losses)?;
        self.named.insert(name.to_owned(), converted.clone());
        Ok(converted)
    }

    /// The voices of `voices`, each converted, the made unit's `VoiceCreate` before its
    /// `VoiceCreated`.
    pub(crate) fn voices(
        &mut self,
        voices: &IniVoices,
        losses: &mut LossLog,
    ) -> Result<UnitVoices, ZeroHourError> {
        let mut voice = |name: &Option<String>| match name {
            Some(name) => self.event(name, losses),
            None => Ok(None),
        };
        Ok(UnitVoices {
            select: voice(&voices.select)?,
            walk: voice(&voices.walk)?,
            attack: voice(&voices.attack)?,
            created: match voice(&voices.create)? {
                Some(created) => Some(created),
                None => voice(&voices.created)?,
            },
        })
    }

    /// The sounds of `of`, each converted (02-engine-core.md, A unit's sound follows what it does):
    /// its ambient sound by its life's damage, each of a damage of no sound of its own its
    /// undamaged one's, while `of.ambient` holds, as `Drawable::startAmbientSound` falls back,
    /// and its rubble's while it is dead; its walk's by whether it is really damaged as the walk
    /// starts, its move's start or, of none, its loop, as `AIInternalMoveToState::startMoveSound`
    /// picks; its turret's loop; its afterburners', of a unit that burns them; and a railcar's
    /// (02-engine-core.md, A railcar's sounds follow its run). A sound of one file over each
    /// damage is of any life.
    pub(crate) fn unit_sounds(
        &mut self,
        of: UnitSoundSources<'_>,
        losses: &mut LossLog,
    ) -> Result<Vec<UnitSound>, ZeroHourError> {
        let UnitSoundSources {
            sounds,
            ambient,
            burns,
            bands: [damaged, really_damaged],
            railroad,
        } = of;
        let mut converted = Vec::new();
        let [undamaged, ambient_damaged, ambient_really] =
            sounds.ambient.each_ref().map(Option::as_deref);
        let mut bands = vec![
            (really_damaged, ambient_really.or(undamaged)),
            (damaged, ambient_damaged.or(undamaged)),
        ];
        // A threshold of 1 leaves no life undamaged.
        bands.extend(LifeShare::new(damaged.at_most(), Num::ONE).map(|band| (band, undamaged)));
        self.banded(&bands, &ambient, &mut converted, losses)?;
        let walk = |at: usize| {
            sounds.move_start[at]
                .as_deref()
                .or(sounds.move_loop[at].as_deref())
        };
        let above = LifeShare::new(really_damaged.at_most(), Num::ONE)
            .expect("a really damaged life below its most");
        let bands = [(really_damaged, walk(1)), (above, walk(0))];
        self.banded(&bands, &SoundWhen::Walks, &mut converted, losses)?;
        let rest = [
            (sounds.rubble.as_deref(), Some(SoundWhen::Dead)),
            (sounds.turret.as_deref(), Some(SoundWhen::Turns)),
            (
                sounds.afterburner.as_deref(),
                burns.map(|tag| SoundWhen::Tags { tags: vec![tag] }),
            ),
        ];
        let rail = railroad.map_or_else(
            || [(None, None), (None, None), (None, None)],
            Self::rail_sounds,
        );
        for (name, when) in rest.into_iter().chain(rail) {
            let (Some(name), Some(when)) = (name, when) else {
                continue;
            };
            if let Some(sound) = self.event(name, losses)? {
                converted.push(UnitSound {
                    sound,
                    when,
                    life: None,
                });
            }
        }
        Ok(converted)
    }

    /// The sounds of a railcar of `railroad`, each with when it holds: an engine's run while it
    /// drives on, as `RailroadBehavior::update` holds its `RunningSound` from leaving a station until
    /// it brakes or coasts; its whistle as a quarter of its wait at a stop is left, as it plays its
    /// `WhistleSound` when its count of the wait's frames, down from their whole, reaches a quarter
    /// of them; and any car's wheels as its front passes a point of its rail outside a tunnel. A
    /// wait of no count of frames, of a type that converts to no railcar, whistles none.
    fn rail_sounds(railroad: &IniRailroad) -> [(Option<&str>, Option<SoundWhen>); 3] {
        let engine = railroad.locomotive;
        let wait = game_time::frames_of_duration(railroad.wait_ms).ok();
        let before_ms =
            wait.and_then(|frames| u32::try_from(game_time::frames_ms(frames / 4)).ok());
        [
            (
                railroad.running.as_deref().filter(|_| engine),
                Some(SoundWhen::Hauls),
            ),
            (
                railroad.whistle.as_deref().filter(|_| engine),
                before_ms.map(|before_ms| SoundWhen::Departs { before_ms }),
            ),
            (railroad.clack.as_deref(), Some(SoundWhen::PassesPoint)),
        ]
    }

    /// Pushes to `converted` the sounds of `bands`, lives that follow one another from the least,
    /// each with the event it names, none for none, each converted, while `when` holds: one of
    /// each run of bands of one sound, of the lives of the run, or of any life for a run of all.
    fn banded(
        &mut self,
        bands: &[(LifeShare, Option<&str>)],
        when: &SoundWhen,
        converted: &mut Vec<UnitSound>,
        losses: &mut LossLog,
    ) -> Result<(), ZeroHourError> {
        let mut runs: Vec<(Option<DeclaredName>, Num, Num)> = Vec::with_capacity(bands.len());
        for &(band, name) in bands {
            let sound = match name {
                Some(name) => self.event(name, losses)?,
                None => None,
            };
            match runs.last_mut() {
                Some((last, _, at_most)) if *last == sound => {
                    debug_assert_eq!(*at_most, band.above(), "lives that follow one another");
                    *at_most = band.at_most();
                }
                _ => runs.push((sound, band.above(), band.at_most())),
            }
        }
        for (sound, above, at_most) in runs {
            let Some(sound) = sound else {
                continue;
            };
            let life = if above == Num::ZERO && at_most == Num::ONE {
                None
            } else {
                Some(LifeShare::new(above, at_most).expect("a run of lives"))
            };
            converted.push(UnitSound {
                sound,
                when: when.clone(),
                life,
            });
        }
        Ok(())
    }

    /// The music of the choice `choice`: for each of `factions`, a value and its base side, the
    /// side's `Game_` tracks in order, each followed by `Game_Silent`, as the skirmish scripts
    /// cycle them; a faction of a side of no tracks plays none.
    pub(crate) fn music<'s>(
        &mut self,
        choice: DeclaredName,
        factions: impl IntoIterator<Item = (DeclaredName, &'s str)>,
    ) -> Result<Music, ZeroHourError> {
        let mut playlists = BTreeMap::new();
        for (faction, side) in factions {
            let Some(&(_, tracks)) = SIDE_TRACKS.iter().find(|(base, _)| *base == side) else {
                continue;
            };
            let mut playlist = Vec::new();
            for at in 1.. {
                let Ok(track) = self.track(&format!("Game_{tracks}_{at:02}"))? else {
                    break;
                };
                playlist.push(track.file);
                playlist.extend(self.track(SILENCE)?.map(|track| track.file));
            }
            if !playlist.is_empty() {
                playlists.insert(faction, playlist);
            }
        }
        Ok(Music { choice, playlists })
    }

    /// The piece of music of the track the game names `name`, for the mode's scripts to set, of the
    /// track's volume (03-game-scripting.md, A mode's scripts may set the music); none for a track
    /// that does not read, written to `losses`.
    pub(crate) fn mode_music(
        &mut self,
        name: &str,
        losses: &mut LossLog,
    ) -> Result<Option<NamedMusic>, ZeroHourError> {
        let ReadTrack { file, volume, ms } = match self.track(name)? {
            Ok(track) => track,
            Err(cause) => {
                losses.drop(Dropped::of(name, cause));
                return Ok(None);
            }
        };
        let music = self.taken_music.claim(name)?;
        self.mode_music
            .insert(music.clone(), ModeMusic { file, volume });
        Ok(Some(NamedMusic { music, ms }))
    }

    /// How long the converted event `name` plays, in milliseconds: its first attack, its first file
    /// and its first decay, as `AudioManager::getAudioLengthMS` adds up the files of one play.
    pub(crate) fn millis(&self, name: &DeclaredName) -> u64 {
        let event = &self.events[name];
        let parts = [&event.attack, &event.files, &event.decay];
        let firsts = parts.into_iter().filter_map(|files| files.first());
        firsts.filter_map(|file| self.files[file]).sum()
    }

    /// The announcer of `of` (02-engine-core.md, An announcer tells the player's events): each of
    /// EVA's messages it tells, in their order, of its priority, its pause and its expiry, each
    /// faction's voice its side's sounds, matched by the side's name in either case as
    /// `Eva::processPlayingMessages` matches it, each converted, a `NoSound` none, as
    /// `GameAudio::addAudioEvent` plays nothing of it; none of a message of no sound, or of a
    /// priority of 0, which never plays, and none of no message.
    pub(crate) fn announcer(
        &mut self,
        of: &AnnouncerSources<'_>,
        losses: &mut LossLog,
    ) -> Result<Option<Announcer>, ZeroHourError> {
        let mut announcements = Vec::new();
        for event in of.eva.events() {
            let Some(when) = Self::announced(&event.name, of) else {
                continue;
            };
            let Some(priority) = NonZeroU32::new(event.priority) else {
                continue;
            };
            let mut voices = BTreeMap::new();
            for (value, side) in &of.factions {
                let mut sides = event.sides.iter();
                let Some(sounds) = sides.find(|at| at.side.eq_ignore_ascii_case(side)) else {
                    continue;
                };
                let mut voice = Vec::new();
                for name in &sounds.sounds {
                    if !name.eq_ignore_ascii_case("NoSound") {
                        voice.extend(self.event(name, losses)?);
                    }
                }
                if !voice.is_empty() {
                    voices.insert(value.clone(), voice);
                }
            }
            if !voices.is_empty() {
                announcements.push(Announcement {
                    when,
                    priority,
                    pause_ms: event.pause_ms,
                    expiry_ms: event.expiry_ms,
                    voices,
                });
            }
        }
        Ok((!announcements.is_empty()).then(|| Announcer {
            choice: of.choice.clone(),
            announcements,
        }))
    }

    /// What EVA's message `name` tells, of `of`'s tags and actions, as each message's
    /// `setShouldPlay` calls it: low power; an attack on a building that counts for victory, as
    /// `Radar::tryUnderAttackEvent` tells it; a lost building of the same and a lost infantry or
    /// vehicle, as `Object::onDie` tells them; and a superweapon's public power's detection as its
    /// building completes, its launch and its readiness, each of its player as the player regards
    /// it. None of another message, or of a superweapon of no public power: an ally's attack, which
    /// `tryUnderAttackEvent` never tells, as only the player's own objects call it; and the
    /// messages of what the engine does not tell (09-zero-hour.md, Sound).
    fn announced(name: &str, of: &AnnouncerSources<'_>) -> Option<AnnounceWhen> {
        let tags = &of.tags;
        let name = name.to_ascii_lowercase();
        match name.as_str() {
            "lowpower" => return Some(AnnounceWhen::PowerShort),
            "baseunderattack" => {
                let tags = vec![tags.victory.clone()];
                return Some(AnnounceWhen::Attacked { tags });
            }
            "buildinglost" => {
                let tags = vec![tags.victory.clone()];
                return Some(AnnounceWhen::Lost { tags });
            }
            "unitlost" => {
                let tags = vec![tags.infantry.clone(), tags.vehicle.clone()];
                return Some(AnnounceWhen::Lost { tags });
            }
            _ => {}
        }
        let rest = name.strip_prefix("superweapon")?;
        let moments: [(&str, Timed); 3] = [
            ("detected_", |actions, whose| AnnounceWhen::TimerCame {
                actions,
                whose,
            }),
            ("launched_", |actions, whose| AnnounceWhen::TimerUsed {
                actions,
                whose,
            }),
            ("ready_", |actions, whose| AnnounceWhen::TimerReady {
                actions,
                whose,
            }),
        ];
        let &(moment, timed) = moments
            .iter()
            .find(|(moment, _)| rest.starts_with(moment))?;
        let rest = &rest[moment.len()..];
        let owners = [
            ("own_", Whose::Own),
            ("ally_", Whose::Ally),
            ("enemy_", Whose::Enemy),
        ];
        let &(owner, whose) = owners.iter().find(|(owner, _)| rest.starts_with(owner))?;
        let rest = &rest[owner.len()..];
        let superweapon = Superweapon::ALL
            .into_iter()
            .find(|superweapon| superweapon.message().eq_ignore_ascii_case(rest))?;
        let actions = of.superweapons.get(&superweapon)?.clone();
        Some(timed(actions, whose))
    }

    /// The events the import made, by their package's names, every file of a sound written.
    pub(crate) fn finish(self) -> BTreeMap<DeclaredName, SoundEvent> {
        self.events
    }

    /// The sound file of its settings, `music` and `announcer`: the positional sounds at their
    /// volume, the flat ones at theirs less their share past the positional ones, as the options
    /// apply `Relative2DVolume`, the speech and the music at theirs; the microphone; the zoom's
    /// boost; the events of a unit's rise and of a caption's letter, converted, none written to
    /// `losses` (02-engine-core.md, A level's rise shows over its unit; 03-game-scripting.md, A
    /// caption is the match's); and the pieces of music the mode's scripts set.
    pub(crate) fn sound_file(
        &mut self,
        music: Option<Music>,
        announcer: Option<Announcer>,
        losses: &mut LossLog,
    ) -> Result<SoundFile, ZeroHourError> {
        let promoted = match self.audio.unit_promoted.as_deref() {
            Some(name) => self.event(name, losses)?,
            None => None,
        };
        let typed = if self.audio.event(CAPTION_LETTER).is_some() {
            self.event(CAPTION_LETTER, losses)?
        } else {
            None
        };
        let settings = &self.audio.settings;
        let relative = settings.relative_2d_volume.clamp(-1.0, 1.0);
        let flat = if relative < 0.0 {
            settings.sound_volume * (1.0 + relative)
        } else {
            settings.sound_volume
        };
        let positional = if relative > 0.0 {
            settings.sound_3d_volume * (1.0 - relative)
        } else {
            settings.sound_3d_volume
        };
        let [near, far] = settings.zoom_range;
        Ok(SoundFile {
            volumes: SoundVolumes {
                positional,
                flat,
                speech: settings.speech_volume,
                music: settings.music_volume,
            },
            listener: Some(Listener {
                height: settings.microphone_height,
                share: settings.microphone_share,
            }),
            zoom: Some(ZoomBoost {
                near,
                far,
                boost: settings.zoom_share,
            }),
            music,
            promoted,
            mode_music: std::mem::take(&mut self.mode_music),
            typed,
            announcer,
        })
    }

    /// The event `name` as a sound, its files, its attack's and its decay's read; none for one no
    /// file defines or of no file that reads, written to `losses`.
    fn convert(
        &mut self,
        name: &str,
        losses: &mut LossLog,
    ) -> Result<Option<DeclaredName>, ZeroHourError> {
        let audio = self.audio;
        let Some(event) = audio.event(name) else {
            losses.drop(Dropped::of(name, SoundDropCause::NoEvent));
            return Ok(None);
        };
        let declared = self.taken.claim(name)?;
        let class = if event.speech {
            SoundClass::Speech
        } else {
            SoundClass::Effect
        };
        let mut read = |stems: &[String]| {
            let mut files = Vec::new();
            for stem in stems {
                files.extend(self.sound(name, stem, class, losses)?);
            }
            Ok::<_, ZeroHourError>(files)
        };
        let files = read(&event.sounds)?;
        let attack = read(&event.attack)?;
        let decay = read(&event.decay)?;
        if files.is_empty() {
            losses.drop(Dropped::of(name, SoundDropCause::NoFile));
            return Ok(None);
        }
        let sound = SoundEvent {
            attack,
            decay,
            ..Self::sound_event(event, files, &audio.settings, |cause| {
                losses.drop(Dropped::of(name, cause));
            })
        };
        self.events.insert(declared.clone(), sound);
        Ok(Some(declared))
    }

    /// The sound of `event` playing `files`, of no attack or decay, ranged by `settings` when it is
    /// `GLOBAL`, each part it drops given to `drop`: a loop of no count loops while held, one of a
    /// count below 1 plays once, as `AudioEventRTS::hasMoreLoops` counts it; unheard far or where
    /// its player does not see, and muffled off the screen, as the original's positional plays are;
    /// a dialog's speech, flat, as `Speech.ini` holds no dialog of the world, and at its own pitch,
    /// as `MilesAudioManager::playStream` sets none (02-engine-core.md, The speech is a class of
    /// its own).
    fn sound_event(
        event: &IniAudioEvent,
        files: Vec<PackagePath>,
        settings: &AudioSettings,
        mut drop: impl FnMut(SoundDropCause),
    ) -> SoundEvent {
        let types = event.types;
        if event.time_of_day {
            drop(SoundDropCause::TimeOfDay);
        }
        let delay_ms = match event.delay_ms.map(u32::try_from) {
            [Ok(soonest), Ok(latest)] if soonest <= latest => [soonest, latest],
            _ => {
                drop(SoundDropCause::Numbers);
                [0, 0]
            }
        };
        let loops = match event.loop_count {
            _ if !event.control.looped => SoundLoops::ONCE,
            0 => SoundLoops::Held,
            count => {
                let count = u16::try_from(count.clamp(1, i32::from(u16::MAX)));
                SoundLoops::Times(
                    count
                        .ok()
                        .and_then(NonZeroU16::new)
                        .expect("a count of 1 on"),
                )
            }
        };
        let [low, high] = event.pitch;
        let pitch = if event.speech {
            [1.0, 1.0]
        } else if low > 0.0 && low <= high && high.is_finite() {
            event.pitch
        } else {
            drop(SoundDropCause::Numbers);
            [1.0, 1.0]
        };
        let [full, silent] = if types.global {
            settings.global_range
        } else {
            [event.min_range, event.max_range]
        };
        let range = SoundRange { full, silent };
        let range = if !types.world || event.speech {
            None
        } else if range.holds() {
            Some(range)
        } else {
            drop(SoundDropCause::Numbers);
            None
        };
        let count = event.limit.clamp(0, i32::from(u16::MAX));
        let count = u16::try_from(count).expect("a count held within u16");
        let limit = NonZeroU16::new(count).map(|count| SoundLimit {
            count,
            interrupt: event.control.interrupt,
        });
        // The distance and the shroud silence a positional play of a range of its own that is not
        // critical, and a play off the screen is filtered as it is positional
        // (`SoundManager::canPlayNow`, `MilesAudioManager::processPlayingList`,
        // `MilesAudioManager::playSample3D`).
        let positional = range.is_some();
        let cull = if !positional || types.global || event.critical {
            SoundCull::Never
        } else if types.shrouded {
            SoundCull::FarOrUnseen
        } else {
            SoundCull::Far
        };
        let low_pass = match event.low_pass {
            share if !positional || share <= 0.0 => None,
            share if share < 1.0 => Some(share),
            // All of the frequencies heard is no low pass.
            share => {
                if share > 1.0 {
                    drop(SoundDropCause::Numbers);
                }
                None
            }
        };
        let heard_by = if types.everyone {
            Hearers::Everyone
        } else if types.player {
            Hearers::Owner
        } else if types.allies {
            Hearers::Allies
        } else if types.enemies {
            Hearers::Enemies
        } else {
            Hearers::Everyone
        };
        SoundEvent {
            files,
            attack: Vec::new(),
            decay: Vec::new(),
            delay_ms,
            loops,
            pick: if event.control.random {
                SoundPick::Random
            } else {
                SoundPick::InTurn
            },
            volume: event.volume.clamp(0.0, 1.0),
            loss: (-event.volume_shift).clamp(0.0, 1.0),
            pitch,
            limit,
            range,
            class: if event.speech {
                SoundClass::Speech
            } else {
                SoundClass::Effect
            },
            heard_by,
            cull,
            low_pass,
        }
    }

    /// The package's path of the sound of the stem `stem` of the event `event` of `class`, its
    /// file read and converted as it is first named, from `Speech`'s folder for speech and
    /// `Sounds`' for another, as `AudioManager::getInfoForAudioEvent` finds a streamed dialog's;
    /// none for a file no archive holds or that does not decode, written to `losses` for the event.
    fn sound(
        &mut self,
        event: &str,
        stem: &str,
        class: SoundClass,
        losses: &mut LossLog,
    ) -> Result<Option<PackagePath>, ZeroHourError> {
        let stem = stem.to_ascii_lowercase();
        let folder = match class {
            SoundClass::Effect => "sounds",
            SoundClass::Speech => "speech",
        };
        let path = game_path::package_path(format!("client/{folder}/{stem}.wav"))?;
        if let Some(&read) = self.files.get(&path) {
            if read.is_none() {
                losses.drop(Dropped::of(event, SoundDropCause::Encoding));
            }
            return Ok(read.map(|_| path));
        }
        let localized = self.language.map(|language| {
            ArchivePath::of(&format!("data\\audio\\{folder}\\{language}\\{stem}.wav"))
        });
        let general = ArchivePath::of(&format!("data\\audio\\{folder}\\{stem}.wav"));
        let mut bytes = None;
        for from in localized.iter().chain([&general]) {
            bytes = (self.read)(from)?;
            if bytes.is_some() {
                break;
            }
        }
        let Some(bytes) = bytes else {
            losses.drop(Dropped::of(event, SoundDropCause::NoFile));
            return Ok(None);
        };
        let mut ms = None;
        if let Ok(file) = WavFile::read(&bytes) {
            let samples = file.decode();
            // A PCM file whose chunks hold their sizes is copied as the game holds it; one cut
            // short is written again with its sizes exact, as every decoder reads them.
            let pcm = if file.encoding == WavEncoding::Pcm16 && file.whole {
                Some(Cow::Borrowed(bytes.as_slice()))
            } else {
                file.pcm_file(&samples).map(Cow::Owned)
            };
            if let Some(pcm) = pcm {
                (self.write)(&path, &pcm)?;
                ms = Some(file.millis(samples.len()));
            }
        }
        self.files.insert(path.clone(), ms);
        if ms.is_none() {
            losses.drop(Dropped::of(event, SoundDropCause::Encoding));
        }
        Ok(ms.map(|_| path))
    }

    /// The track `name`, its MP3 read and written as it is first named; the cause of none for a
    /// track no file defines, or whose file no archive holds or is no MP3.
    fn track(&mut self, name: &str) -> Result<Result<ReadTrack, SoundDropCause>, ZeroHourError> {
        let Some(track) = self.audio.track(name) else {
            return Ok(Err(SoundDropCause::NoEvent));
        };
        let file = track.file.to_ascii_lowercase();
        let path = game_path::package_path(format!("client/music/{file}"))?;
        let ms = if let Some(&ms) = self.files.get(&path) {
            ms
        } else {
            let from = ArchivePath::of(&format!("data\\audio\\tracks\\{file}"));
            let Some(bytes) = (self.read)(&from)? else {
                return Ok(Err(SoundDropCause::NoFile));
            };
            let length = Mp3Length::read(&bytes);
            if length.is_some() {
                (self.write)(&path, &bytes)?;
            }
            let ms = length.map(Mp3Length::millis);
            self.files.insert(path.clone(), ms);
            ms
        };
        Ok(ms.map_or(Err(SoundDropCause::Encoding), |ms| {
            Ok(ReadTrack {
                file: path,
                volume: track.volume.clamp(0.0, 1.0),
                ms,
            })
        }))
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use super::*;

    impl<R, W> SoundImport<'_, R, W> {
        /// The sounds converted so far, by their package's names.
        pub(crate) const fn events(&self) -> &BTreeMap<DeclaredName, SoundEvent> {
            &self.events
        }
    }
}

#[cfg(test)]
mod tests;
