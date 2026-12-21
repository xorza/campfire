use std::collections::{BTreeMap, BTreeSet};

use campfire_common::{DeclaredName, MapName};
use campfire_values::{PackagePath, TextId};

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::client::sound_import::SoundImport;
use crate::zero_hour::error::{NameSpace, ZeroHourError};
use crate::zero_hour::format::csf::string_table::StringTable;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::map_script_drop_cause::MapScriptDropCause;
use crate::zero_hour::map::map_scripts::script_cues::{
    MadeOrLost, NamedCaption, NamedCues, NamedMusic, NamedPerk, NamedSound, ScriptCues,
};
use crate::zero_hour::map::map_scripts::{LostName, MapScriptsFile};
use crate::zero_hour::rules::claimed_names::ClaimedNames;
use crate::zero_hour::stages::production_import::script_button::{ButtonOrders, ScriptButton};
use crate::zero_hour::stages::production_import::script_press::{PressedOrders, ScriptPress};
use crate::zero_hour::types::text_pattern::TextPattern;

/// What the package made of the cues of every map's scripts, each once, by the game's name, none
/// of one it dropped: the sounds, the music and the captions, with the captions' texts by their
/// messages, for the mode to declare (03-game-scripting.md, A mode's sounds are its declared
/// ones; 03-game-scripting.md, A mode's scripts may set the music; 03-game-scripting.md, A caption
/// is the match's).
#[derive(Debug)]
pub(crate) struct CueImport {
    sounds: BTreeMap<String, Option<NamedSound>>,
    music: BTreeMap<String, Option<NamedMusic>>,
    captions: BTreeMap<String, Option<TextId>>,
    ids: ClaimedNames,
    pub(crate) texts: BTreeMap<String, TextPattern>,
}

impl CueImport {
    pub(crate) const fn new() -> Self {
        Self {
            sounds: BTreeMap::new(),
            music: BTreeMap::new(),
            captions: BTreeMap::new(),
            ids: ClaimedNames::new(NameSpace::Caption),
            texts: BTreeMap::new(),
        }
    }

    /// Converts the cues of `maps`' scripts, each as a map first names it: its sounds and its music
    /// through `sounds`, its captions' texts of `strings`.
    pub(crate) fn convert<R, W>(
        maps: &BTreeMap<MapName, MapScriptsFile<ScriptCues>>,
        strings: &StringTable,
        sounds: &mut SoundImport<'_, R, W>,
        losses: &mut LossLog,
    ) -> Result<Self, ZeroHourError>
    where
        R: FnMut(&ArchivePath) -> Result<Option<Vec<u8>>, ZeroHourError>,
        W: FnMut(&PackagePath, &[u8]) -> Result<(), ZeroHourError>,
    {
        let mut import = Self::new();
        for (map, file) in maps {
            let ScriptCues {
                sounds: played,
                music,
                captions,
                buttons: _,
                sciences: _,
                presses: _,
            } = &file.cues;
            for name in played {
                if import.sounds.contains_key(name) {
                    continue;
                }
                let made = match sounds.event(name, losses)? {
                    Some(sound) => Some(NamedSound {
                        ms: sounds.millis(&sound),
                        caption: import.subtitle(name, strings)?,
                        sound,
                    }),
                    None => None,
                };
                import.sounds.insert(name.clone(), made);
            }
            for name in music {
                if !import.music.contains_key(name) {
                    let made = sounds.mode_music(name, losses)?;
                    import.music.insert(name.clone(), made);
                }
            }
            for label in captions {
                let caption = import.caption(label, strings)?;
                if caption.is_none() {
                    let dropped = Dropped::of(label, MapScriptDropCause::NoText);
                    let map = map.clone();
                    losses.drop(ImportLoss::MapScript { map, dropped });
                }
                import.captions.insert(label.clone(), caption);
            }
        }
        Ok(import)
    }

    /// The caption a speech `name` shows as it plays: the text of its subtitle's label, but of one
    /// that starts with a `*`, as an English install holds each for its translators alone
    /// (`ScriptActions::doSpeechPlay`); none for a speech of none.
    fn subtitle(
        &mut self,
        name: &str,
        strings: &StringTable,
    ) -> Result<Option<TextId>, ZeroHourError> {
        let label = format!("DIALOGEVENT:{name}Subtitle");
        match strings.get(&label) {
            Some(text) if !text.starts_with('*') => self.caption(&label, strings),
            _ => Ok(None),
        }
    }

    /// The message of the caption of `label`, one for a label in either case, as the string table
    /// finds it, its text written down; none for a label of no text.
    fn caption(
        &mut self,
        label: &str,
        strings: &StringTable,
    ) -> Result<Option<TextId>, ZeroHourError> {
        let Some(text) = strings.get(label).filter(|text| !text.is_empty()) else {
            return Ok(None);
        };
        let name = self.ids.claim(&label.to_ascii_lowercase())?;
        let id = TextId::new(&format!("caption-{name}")).expect("a declared name fits a text id");
        self.texts
            .entry(id.to_string())
            .or_insert_with(|| text.into());
        Ok(Some(id))
    }

    /// `file` with each of its cues as the package names the game's, its buttons' orders as
    /// `order` finds them, its sciences' perks as `perk` does, and its presses' orders as `press`
    /// does.
    pub(crate) fn name(
        &self,
        file: MapScriptsFile<ScriptCues>,
        order: impl Fn(&ScriptButton) -> ButtonOrders,
        perk: impl Fn(&str) -> Option<DeclaredName>,
        press: impl Fn(&ScriptPress) -> PressedOrders,
    ) -> MapScriptsFile<NamedCues> {
        let cues = NamedCues {
            sounds: Self::found(file.cues.sounds, |name| self.sounds.get(name)?.clone()),
            music: Self::found(file.cues.music, |name| self.music.get(name)?.clone()),
            captions: Self::found(file.cues.captions, |label| {
                let caption = self.captions.get(label)?.clone()?;
                Some(NamedCaption { caption })
            }),
            buttons: file.cues.buttons.iter().map(order).collect(),
            perks: Self::found(file.cues.sciences, |science| {
                perk(science).map(|perk| NamedPerk { perk })
            }),
            presses: file.cues.presses.iter().map(press).collect(),
        };
        MapScriptsFile {
            scripts: file.scripts,
            groups: file.groups,
            counters: file.counters,
            flags: file.flags,
            names: file.names,
            cues,
            teams: file.teams,
            regards: file.regards,
            lists: file.lists,
            camera: file.camera,
            ai: file.ai,
        }
    }

    /// Each of `names` as `find` gives it, or lost.
    fn found<T>(names: Vec<String>, find: impl Fn(&str) -> Option<T>) -> Vec<MadeOrLost<T>> {
        let named = |lost: String| match find(&lost) {
            Some(made) => MadeOrLost::Made(made),
            None => MadeOrLost::Lost(LostName { lost }),
        };
        names.into_iter().map(named).collect()
    }

    /// The sounds the scripts play, for the mode's data.
    pub(crate) fn sounds(&self) -> BTreeSet<DeclaredName> {
        let made = self.sounds.values().flatten();
        made.map(|made| made.sound.clone()).collect()
    }

    /// The pieces of music they set.
    pub(crate) fn music(&self) -> BTreeSet<DeclaredName> {
        let made = self.music.values().flatten();
        made.map(|made| made.music.clone()).collect()
    }

    /// The captions they show, a speech's subtitle among them.
    pub(crate) fn captions(&self) -> BTreeSet<TextId> {
        let subtitles = self.sounds.values().flatten();
        let subtitles = subtitles.filter_map(|made| made.caption.clone());
        self.captions
            .values()
            .flatten()
            .cloned()
            .chain(subtitles)
            .collect()
    }
}

#[cfg(test)]
mod tests;
