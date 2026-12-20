use campfire_client_files::{ByState, WindowDraw};

use super::*;
use crate::zero_hour::format::ini::player_template_ini::samples::PLAYER_TEMPLATES;
use crate::zero_hour::format::wnd::wnd_file::WndFile;
use crate::zero_hour::format::wnd::wnd_file::samples::{banner, score_screen};
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::stages::layout_import::samples::{Sources, causes, sign};

fn layouts() -> EndLayouts {
    let layout = |name: &str, text: String| ArchiveLayout {
        path: ArchivePath::of(&format!("window\\menus\\{name}")),
        file: WndFile::read(text.as_bytes()).unwrap(),
    };
    EndLayouts {
        victory: layout("victorious.wnd", banner("Victorious", "Victorious")),
        defeat: layout("defeat.wnd", banner("Defeat", "Defeat")),
        score: layout("scorescreen.wnd", score_screen()),
    }
}

#[test]
fn the_end_shows_its_banner_for_120_frames_then_the_score_screen_of_a_skirmish() {
    let sources = Sources::new();
    let mut rules = ZeroHourRules::default();
    rules.templates.read(PLAYER_TEMPLATES.as_bytes()).unwrap();
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let mut import = sources.import(&mut panel, &mut losses);
    let end = EndImport::convert(&layouts(), &rules, &mut import).unwrap();
    drop(import);
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let names: Vec<&str> = end.layouts.keys().map(DeclaredName::as_str).collect();
    assert_eq!(names, ["defeat", "score_screen", "victorious"]);
    // 120 frames of 30 a second.
    assert_eq!(
        end.file.banners,
        Banners {
            victory: name("victorious"),
            defeat: name("defeat"),
            shown_ms: 4000,
        }
    );
    // One row, of the fixture's one: its name, its faction's icon and its cells, each of the
    // rules package's tally in its column's place.
    let score = &end.file.score;
    assert_eq!(score.layout(), &name("score_screen"));
    assert_eq!(score.leave(), &name("button_ok"));
    let cells = [
        ("static_text_units_built0", "units_built"),
        ("static_text_units_lost0", "units_lost"),
        ("static_text_units_destroyed0", "units_destroyed"),
        ("static_text_buildings_built0", "buildings_built"),
        ("static_text_buildings_lost0", "buildings_lost"),
        ("static_text_buildings_destroyed0", "buildings_destroyed"),
        ("static_text_resources0", "money_earned"),
    ];
    assert_eq!(
        score.rows(),
        [ScoreRow {
            name: name("static_text_player0"),
            icon: Some(name("game_window_winner0")),
            cells: cells
                .map(|(window, tally)| ScoreCell {
                    window: name(window),
                    tally: name(tally),
                })
                .into(),
        }]
    );
    // America's icon, its template's `SideIconImage`, by the faction's choice; and a mission's
    // sides, the allies and then the enemies of `USA`, the one base side of a playable faction,
    // over America's `ScoreScreenImage` in the root.
    let side = |text: &str, relation, picks: &[&str]| SideGroup {
        name: TextId::new(text).unwrap(),
        relation,
        picks: picks.iter().map(|pick| name(pick)).collect(),
    };
    let groups = vec![
        side("score-usa-allies", Relation::Friendly, &["america"]),
        side("score-usa-enemies", Relation::Hostile, &["america"]),
    ];
    let player = TextId::new("score-player").unwrap();
    assert_eq!(
        score.picks(),
        Some(&ScorePicks {
            choice: name("faction"),
            icons: [(name("america"), sign(2, 2, 4, 4))].into(),
            sides: Some(
                ScoreSides::new(
                    player,
                    groups,
                    Some(SideBackdrop {
                        window: name("parent_score_screen"),
                        images: [(name("america"), sign(0, 1, 4, 4))].into(),
                    })
                )
                .unwrap()
            ),
        })
    );
    // The score screen draws the multiplayer backdrop; the skirmish hides the buddies' button
    // and the chat's, and the row's windows until a player fills the row; the heading and the
    // leave button show.
    let screen = &end.layouts[&name("score_screen")];
    let window = |own: &str| &screen.windows()[screen.place_of(own).unwrap()];
    assert_eq!(
        window("parent_score_screen").draws,
        ByState {
            enabled: WindowDraw::Image(sign(0, 0, 4, 4)),
            ..ByState::default()
        }
    );
    let hidden: Vec<&str> = (screen.windows().iter())
        .filter(|window| window.hidden)
        .filter_map(|window| window.name.as_ref().map(DeclaredName::as_str))
        .collect();
    let mut row = vec!["button_buddy", "static_text_player0"];
    row.extend(cells.map(|(window, _)| window));
    row.extend(["static_text_observer0", "game_window_winner0"]);
    assert_eq!(hidden, row);
    assert!(!window("button_ok").hidden);
    assert!(!window("static_text_units_built").hidden);
    // The banners draw their pictures.
    let picture = |layout: &str| {
        end.layouts[&name(layout)].windows()[1]
            .draws
            .enabled
            .clone()
    };
    assert_eq!(picture("victorious"), WindowDraw::Image(sign(0, 0, 4, 2)));
    assert_eq!(picture("defeat"), WindowDraw::Image(sign(0, 2, 4, 4)));
    // The losses are the score screen's alone: the leave button's highlighted middle of no
    // image, the buddies' label the table lacks, and the chat's list box; its root's own image
    // is replaced, and its row's texts are the screen's, so neither writes one.
    assert_eq!(
        causes(losses),
        [
            (
                "ScoreScreen.wnd:ButtonOk".to_owned(),
                WindowDropCause::NoImage
            ),
            (
                "ScoreScreen.wnd:ButtonBuddy".to_owned(),
                WindowDropCause::Label
            ),
            (
                "ScoreScreen.wnd:ListboxChatWindowScoreScreen".to_owned(),
                WindowDropCause::Data
            ),
        ]
    );
}

#[test]
fn a_score_screen_row_lacking_a_cell_is_refused() {
    let sources = Sources::new();
    let rules = ZeroHourRules::default();
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let mut import = sources.import(&mut panel, &mut losses);
    let mut layouts = layouts();
    let cell = "ScoreScreen.wnd:StaticTextBuildingsLost0";
    let windows = &mut layouts.score.file.windows;
    let at = windows
        .iter()
        .position(|window| window.name == cell)
        .unwrap();
    windows[at].name = "ScoreScreen.wnd:Elsewhere".to_owned();
    let refused = EndImport::convert(&layouts, &rules, &mut import).unwrap_err();
    assert!(
        matches!(
            &refused,
            ZeroHourError::NoWindow { window, .. } if window == "StaticTextBuildingsLost0"
        ),
        "{refused:?}"
    );
    // A fixture of no faction shows no icon and sums no side.
    let end = EndImport::convert(&self::layouts(), &rules, &mut import).unwrap();
    let picks = end.file.score.picks().unwrap();
    assert_eq!(picks.icons, [].into());
    assert_eq!(picks.sides.as_ref().unwrap().groups(), []);
}
