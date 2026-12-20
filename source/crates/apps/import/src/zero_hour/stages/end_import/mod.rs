use std::collections::{BTreeMap, BTreeSet};

use campfire_client_files::{
    Banners, EndFile, LayoutFile, PanelIcon, ScoreCell, ScorePicks, ScoreRow, ScoreScreen,
    ScoreSides, SideBackdrop, SideGroup,
};
use campfire_common::DeclaredName;
use campfire_values::{Relation, TextId};

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::ini::player_template_ini::PlayerTemplate;
use crate::zero_hour::format::wnd::wnd_file::WndWindow;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::window_drop_cause::WindowDropCause;
use crate::zero_hour::rules::archive_layout::ArchiveLayout;
use crate::zero_hour::rules::end_layouts::EndLayouts;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::layout_import::{self, LayoutImport};
use crate::zero_hour::stages::panel_import::PanelImport;
use crate::zero_hour::stages::skirmish_start::FactionStart;

/// The screens of a match's end: each layout by its name, and the end's file, which names them
/// (09-zero-hour.md, The end's screens are a skirmish's).
#[derive(Debug)]
pub(crate) struct EndImport {
    pub(crate) layouts: BTreeMap<DeclaredName, LayoutFile>,
    pub(crate) file: EndFile,
}

/// The frames the game shows a banner before its score screen, `FRAMES_TO_SHOW_WIN_LOSE_MESSAGE`.
const BANNER_FRAMES: u64 = 120;

/// The windows the score screen of a skirmish hides, as `initSkirmish` hides its chat, its buddies
/// and its continue, and those the engine has nothing to show in: the save of a replay, which
/// saves none yet, and the War School's advice, which it does not give.
const HIDDEN: [&str; 10] = [
    "TextEntryChat",
    "ButtonEmote",
    "ChatBoxBorder",
    "ButtonBuddy",
    "ButtonContinue",
    "ListboxChatWindowScoreScreen",
    "StaticTextGameSaveComplete",
    "ButtonSaveReplay",
    "ListboxWarschoolAdvice",
    "StaticTextWarSchool",
];

/// The windows of a row, each its name's lead before the row's number: its player's name, its
/// faction's icon, the observer's mark, which `populatePlayerInfo` hides, and its cells, each with
/// the place of its tally among the rules package's.
const NAME: &str = "StaticTextPlayer";
const ICON: &str = "GameWindowWinner";
const OBSERVER: &str = "StaticTextObserver";
const CELLS: [&str; 7] = [
    "StaticTextUnitsBuilt",
    "StaticTextUnitsLost",
    "StaticTextUnitsDestroyed",
    "StaticTextBuildingsBuilt",
    "StaticTextBuildingsLost",
    "StaticTextBuildingsDestroyed",
    "StaticTextResources",
];

/// The score screen's root, and the backdrop a multiplayer score screen draws in place of its
/// own, as `grabMultiPlayerInfo` sets it.
const ROOT: &str = "ParentScoreScreen";
const BACKDROP: &str = "MutiPlayer_ScoreScreen";

/// The base sides a single player's score screen sums, in its order.
const SIDES: [&str; 3] = ["USA", "China", "GLA"];

/// The button that leaves the score screen, `GUI:MainMenu`.
const LEAVE: &str = "ButtonOk";

impl EndImport {
    /// The end of `layouts`, of `rules`' factions' icons and tallies, as the game shows a
    /// skirmish's end: the banner of the player's result for `FRAMES_TO_SHOW_WIN_LOSE_MESSAGE`,
    /// then the score screen of a skirmish, its rows hidden until a player fills one, their texts
    /// the screen's.
    pub(crate) fn convert<F: Fn(&str) -> Option<ArchivePath>>(
        layouts: &EndLayouts,
        rules: &ZeroHourRules,
        import: &mut LayoutImport<'_, F>,
    ) -> Result<Self, ZeroHourError> {
        let name = |text: &str| DeclaredName::new(text).expect("a layout's name is a name");
        let [victory, defeat, score] = ["victorious", "defeat", "score_screen"].map(name);
        let mut screen = layouts.score.clone();
        if let Some(root) = screen.file.window_mut(&format!("ScoreScreen.wnd:{ROOT}")) {
            if let Some(first) = root.draws.enabled.first_mut() {
                first.image = Some(BACKDROP.to_owned());
            }
            root.status.image = true;
        }
        for own in HIDDEN {
            if let Some(window) = window(&mut screen, own) {
                window.status.hidden = true;
            }
        }
        let tallies = &rules.names.tallies;
        let mut rows = Vec::new();
        let named = |own: &str| layout_import::window_name(own).expect("a row's window is named");
        for at in 0..screen.file.windows.len() {
            let Some(name) = window(&mut screen, &format!("{NAME}{at}")) else {
                break;
            };
            name.status.hidden = true;
            name.label = None;
            let mut row_window = |lead: &str| -> Result<DeclaredName, ZeroHourError> {
                let own = format!("{lead}{at}");
                let shown = window(&mut screen, &own).ok_or_else(|| ZeroHourError::NoWindow {
                    path: layouts.score.path.clone(),
                    window: own.clone(),
                })?;
                shown.status.hidden = true;
                shown.label = None;
                Ok(named(&own))
            };
            let cells = (CELLS.iter().zip(tallies))
                .map(|(lead, tally)| {
                    Ok(ScoreCell {
                        window: row_window(lead)?,
                        tally: tally.clone(),
                    })
                })
                .collect::<Result<_, ZeroHourError>>()?;
            row_window(OBSERVER)?;
            rows.push(ScoreRow {
                name: named(&format!("{NAME}{at}")),
                icon: Some(row_window(ICON)?),
                cells,
            });
        }
        let picks = ScorePicks {
            choice: FactionStart::choice(),
            icons: Self::icons(rules, import)?,
            sides: Some(Self::sides(rules, import)?),
        };
        let score_screen = ScoreScreen::new(score.clone(), rows, named(LEAVE), Some(picks))?;
        let mut converted = BTreeMap::new();
        converted.insert(victory.clone(), import.layout(&layouts.victory)?);
        converted.insert(defeat.clone(), import.layout(&layouts.defeat)?);
        converted.insert(score, import.layout(&screen)?);
        let shown_ms = u32::try_from(game_time::frames_ms(BANNER_FRAMES))
            .expect("4 s of milliseconds fit u32");
        Ok(Self {
            layouts: converted,
            file: EndFile {
                banners: Banners {
                    victory,
                    defeat,
                    shown_ms,
                },
                score: score_screen,
            },
        })
    }

    /// The icon of each playable faction, its template's `SideIconImage`, by its faction's name;
    /// a faction of none written to the losses.
    fn icons<F: Fn(&str) -> Option<ArchivePath>>(
        rules: &ZeroHourRules,
        import: &mut LayoutImport<'_, F>,
    ) -> Result<BTreeMap<DeclaredName, PanelIcon>, ZeroHourError> {
        Self::images(rules, import, |template| template.side_icon.as_deref())
    }

    /// The image `image` names of each playable faction's template, by its faction's name; a
    /// faction of none written to the losses.
    fn images<F: Fn(&str) -> Option<ArchivePath>>(
        rules: &ZeroHourRules,
        import: &mut LayoutImport<'_, F>,
        image: impl Fn(&PlayerTemplate) -> Option<&str>,
    ) -> Result<BTreeMap<DeclaredName, PanelIcon>, ZeroHourError> {
        let mut icons = BTreeMap::new();
        for (template_name, template) in rules.templates.playable() {
            let found = PanelImport::found(import.images, &import.texture, image(template));
            match found {
                Ok(found) => {
                    let faction = FactionStart::name_of(template_name)?;
                    icons.insert(faction, import.panel.image(found)?);
                }
                Err(miss) => import
                    .losses
                    .drop(Dropped::of(template_name, WindowDropCause::from(miss))),
            }
        }
        Ok(icons)
    }

    /// The sides a mission's players are summed by, as `grabSinglePlayerInfo` sums them: the
    /// person's own, `GUI:Player`, then the allies and then the enemies of each of the base sides
    /// it lists, `GUI:USAAllies` and its kin, of the playable factions of its `BaseSide`; and the
    /// backdrop its root draws, its player's template's `ScoreScreenImage`.
    fn sides<F: Fn(&str) -> Option<ArchivePath>>(
        rules: &ZeroHourRules,
        import: &mut LayoutImport<'_, F>,
    ) -> Result<ScoreSides, ZeroHourError> {
        let id = |text: &str| TextId::new(text).expect("a side's text is an id");
        let mut groups = Vec::new();
        for (relation, plural) in [
            (Relation::Friendly, "Allies"),
            (Relation::Hostile, "Enemies"),
        ] {
            for side in SIDES {
                let of_side = (rules.templates.playable())
                    .filter(|(_, template)| template.base_side.as_deref() == Some(side));
                let picks = of_side
                    .map(|(name, _)| FactionStart::name_of(name))
                    .collect::<Result<BTreeSet<_>, _>>()?;
                if picks.is_empty() {
                    continue;
                }
                let text = format!("score-{side}-{plural}").to_ascii_lowercase();
                groups.push(SideGroup {
                    name: import.row_text(id(&text), &format!("GUI:{side}{plural}")),
                    relation,
                    picks,
                });
            }
        }
        let player = import.row_text(id("score-player"), "GUI:Player");
        let backdrop = SideBackdrop {
            window: layout_import::window_name(ROOT).expect("the score screen's root is named"),
            images: Self::images(rules, import, |template| template.score_image.as_deref())?,
        };
        Ok(ScoreSides::new(player, groups, Some(backdrop))?)
    }
}

/// The score screen's window of the own name `own`; none when `file` lacks it.
fn window<'a>(file: &'a mut ArchiveLayout, own: &str) -> Option<&'a mut WndWindow> {
    file.file.window_mut(&format!("ScoreScreen.wnd:{own}"))
}

#[cfg(test)]
mod tests;
