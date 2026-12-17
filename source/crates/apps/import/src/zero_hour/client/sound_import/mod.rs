use std::collections::BTreeMap;
use std::num::NonZeroU16;

use campfire_client_files::{
    Hearers, Listener, Music, SoundEvent, SoundFile, SoundLimit, SoundLoops, SoundPick, SoundRange,
    SoundSight, SoundVolumes, UnitVoices, ZoomBoost,
};
use campfire_common::DeclaredName;
use campfire_values::PackagePath;

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::NameSpace;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::ini::audio_ini::{AudioIni, AudioSettings, IniAudioEvent};
use crate::zero_hour::format::ini::object_ini::ini_voices::IniVoices;
use crate::zero_hour::format::wav::{WavEncoding, WavFile};
use crate::zero_hour::install::game_path;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::sound_drop_cause::SoundDropCause;
use crate::zero_hour::rules::claimed_names::ClaimedNames;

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
    /// Each file a sound plays, by where the package holds it: whether it read, and so was written.
    files: BTreeMap<PackagePath, bool>,
}

/// The base sides whose skirmish music the scripts play, each by the name its `Game_` tracks
/// take (`SkirmishScripts.scb`).
const SIDE_TRACKS: [(&str, &str); 3] = [("USA", "USA"), ("China", "CHI"), ("GLA", "GLA")];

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
                let Some(track) = self.track(&format!("Game_{tracks}_{at:02}"))? else {
                    break;
                };
                playlist.push(track);
                playlist.extend(self.track(SILENCE)?);
            }
            if !playlist.is_empty() {
                playlists.insert(faction, playlist);
            }
        }
        Ok(Music { choice, playlists })
    }

    /// The events the import made, by their package's names, every file of a sound written.
    pub(crate) fn finish(self) -> BTreeMap<DeclaredName, SoundEvent> {
        self.events
    }

    /// The sound file of its settings and `music`: the positional sounds at their volume, the
    /// flat ones at theirs less their share past the positional ones, as the options apply
    /// `Relative2DVolume`, the music at its; the microphone; the zoom's boost; and the event of a
    /// unit's rise, converted, none written to `losses` (02-engine-core.md, A level's rise shows
    /// over its unit).
    pub(crate) fn sound_file(
        &mut self,
        music: Option<Music>,
        losses: &mut LossLog,
    ) -> Result<SoundFile, ZeroHourError> {
        let promoted = match self.audio.unit_promoted.as_deref() {
            Some(name) => self.event(name, losses)?,
            None => None,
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
        let mut read = |stems: &[String]| {
            let mut files = Vec::new();
            for stem in stems {
                files.extend(self.sound(name, stem, losses)?);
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
    /// count below 1 plays once, as `AudioEventRTS::hasMoreLoops` counts it; heard where its
    /// player sees and muffled off the screen as the original's positional plays are.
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
        let pitch = if low > 0.0 && low <= high && high.is_finite() {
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
        let range = if !types.world {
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
        // The shroud silences a positional play of a range of its own that is not critical, and a
        // play off the screen is filtered as it is positional (`SoundManager::canPlayNow`,
        // `MilesAudioManager::playSample3D`).
        let positional = range.is_some();
        let heard_in = if positional && types.shrouded && !types.global && !event.critical {
            SoundSight::Seen
        } else {
            SoundSight::Anywhere
        };
        let low_pass = match event.low_pass {
            share if !positional || share <= 0.0 => None,
            share if share <= 1.0 => Some(share),
            _ => {
                drop(SoundDropCause::Numbers);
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
            heard_by,
            heard_in,
            low_pass,
        }
    }

    /// The package's path of the sound of the stem `stem` of the event `event`, its file read
    /// and converted as it is first named; none for a file no archive holds or that does not
    /// decode, written to `losses` for the event.
    fn sound(
        &mut self,
        event: &str,
        stem: &str,
        losses: &mut LossLog,
    ) -> Result<Option<PackagePath>, ZeroHourError> {
        let stem = stem.to_ascii_lowercase();
        let path = game_path::package_path(format!("client/sounds/{stem}.wav"))?;
        if let Some(&read) = self.files.get(&path) {
            if !read {
                losses.drop(Dropped::of(event, SoundDropCause::Encoding));
            }
            return Ok(read.then_some(path));
        }
        let localized = self.language.map(|language| {
            ArchivePath::of(&format!("data\\audio\\sounds\\{language}\\{stem}.wav"))
        });
        let general = ArchivePath::of(&format!("data\\audio\\sounds\\{stem}.wav"));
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
        let pcm = match WavFile::read(&bytes) {
            // A PCM file whose chunks hold their sizes is copied as the game holds it; one cut
            // short is written again with its sizes exact, as every decoder reads them.
            Ok(file) if file.encoding == WavEncoding::Pcm16 && file.whole => Some(bytes),
            Ok(file) => file.pcm_file(&file.decode()),
            Err(_) => None,
        };
        let read = pcm.is_some();
        if let Some(pcm) = pcm {
            (self.write)(&path, &pcm)?;
        }
        self.files.insert(path.clone(), read);
        if !read {
            losses.drop(Dropped::of(event, SoundDropCause::Encoding));
        }
        Ok(read.then_some(path))
    }

    /// The package's path of the track `name`, its MP3 read as it is first named; none for a
    /// track no file defines or no archive holds.
    fn track(&mut self, name: &str) -> Result<Option<PackagePath>, ZeroHourError> {
        let Some(track) = self.audio.track(name) else {
            return Ok(None);
        };
        let file = track.file.to_ascii_lowercase();
        let path = game_path::package_path(format!("client/music/{file}"))?;
        if self.files.contains_key(&path) {
            return Ok(Some(path));
        }
        let Some(bytes) = (self.read)(&ArchivePath::of(&format!("data\\audio\\tracks\\{file}")))?
        else {
            return Ok(None);
        };
        (self.write)(&path, &bytes)?;
        self.files.insert(path.clone(), true);
        Ok(Some(path))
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
