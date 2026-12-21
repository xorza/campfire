use std::collections::BTreeMap;

use super::*;
use crate::zero_hour::format::ini::locomotor_ini::samples::LOCOMOTORS;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::format::ini::object_ini::samples::{DEFAULT_OBJECTS, MORE_OBJECTS, OBJECTS};
use crate::zero_hour::format::ini::player_template_ini::samples::PLAYER_TEMPLATES;
use crate::zero_hour::format::wnd::wnd_file::WndFile;
use crate::zero_hour::format::wnd::wnd_file::samples::diplomacy;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::samples::declared;
use crate::zero_hour::stages::layout_import::samples::Sources;
use crate::zero_hour::stages::panel_import::PanelImport;
use crate::zero_hour::types::import_names::ImportNames;

/// The sample's diplomacy screen, `missing` taken out of it, and the faction of the sample's
/// templates, `america`.
fn convert(missing: &str) -> Result<(DiplomacyImport, Vec<(String, String)>), ZeroHourError> {
    let text = diplomacy().replace(
        &format!("Diplomacy.wnd:{missing}\""),
        "Diplomacy.wnd:Gone\"",
    );
    let layout = ArchiveLayout {
        path: ArchivePath::of("window\\diplomacy.wnd"),
        file: WndFile::read(text.as_bytes()).unwrap(),
    };
    let mut rules =
        ZeroHourRules::of_objects(ObjectIni::of(&[DEFAULT_OBJECTS, MORE_OBJECTS, OBJECTS]));
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    rules.templates.read(PLAYER_TEMPLATES.as_bytes()).unwrap();
    let start = SkirmishStart::of(&rules, &mut ImportNames::default()).unwrap();
    let sources = Sources::new();
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let mut import = sources.import(&mut panel, &mut losses);
    let screen = DiplomacyImport::convert(&layout, &start, &mut import)?;
    let texts = (import.texts.into_iter())
        .map(|(id, text)| (id.to_string(), text.text().unwrap().to_owned()))
        .collect();
    Ok((screen, texts))
}

#[test]
fn the_screen_names_its_rows_texts_and_its_states_and_hides_what_the_client_does_not_take() {
    let (screen, texts) = convert("None").unwrap();
    let row = |at: usize| DiplomacyRow {
        player: declared(&format!("static_text_player{at}")),
        side: declared(&format!("static_text_side{at}")),
        team: declared(&format!("static_text_team{at}")),
        state: declared(&format!("static_text_status{at}")),
    };
    let id = |id: &str| TextId::new(id).unwrap();
    let expected = DiplomacyScreen {
        layout: declared("diplomacy"),
        close: declared("button_hide"),
        rows: vec![row(0), row(1)],
        sides: Some(PickTexts {
            choice: declared("faction"),
            texts: BTreeMap::from([(declared("america"), id("setup-faction-america"))]),
        }),
        playing: StateText {
            text: id("diplomacy-alive"),
            color: [0, 255, 0],
        },
        out: StateText {
            text: id("diplomacy-dead"),
            color: [255, 0, 0],
        },
    };
    assert_eq!(screen.screen, expected);
    assert_eq!(screen.name, expected.layout);
    // The states' strings the fixture lacks read as their labels past their colons; the side's
    // is the setup's row, and its random row comes with it.
    let text = |id: &str, text: &str| (id.to_owned(), text.to_owned());
    let shown: Vec<&(String, String)> = (texts.iter())
        .filter(|(id, _)| !id.starts_with("label-"))
        .collect();
    assert_eq!(
        shown,
        [
            &text("diplomacy-alive", "PlayerAlive"),
            &text("diplomacy-dead", "PlayerDead"),
            &text("setup-faction-america", "America"),
            &text("setup-random", "Random"),
        ]
    );
    // The rows' texts are blank, the mute buttons, their title and the tabs hidden, the close
    // button and the rows not.
    let windows = screen.layout.windows();
    let place = |own: &str| screen.layout.place_of(own).unwrap();
    let blank = |own: &str| {
        windows[place(own)]
            .text
            .as_ref()
            .map(|text| text.id.clone())
    };
    for own in [
        "static_text_player0",
        "static_text_team1",
        "static_text_status1",
    ] {
        assert_eq!(blank(own), Some(None), "{own}");
        assert!(!windows[place(own)].hidden, "{own}");
    }
    for own in ["button_mute0", "button_un_mute1", "static_text_mute_title"] {
        assert!(windows[place(own)].hidden, "{own}");
    }
    // The tabs, of no image the sample gives a radio button, are dropped, or hidden.
    for own in ["radio_button_in_game", "radio_button_buddies"] {
        let tab = screen.layout.place_of(own);
        assert!(tab.is_none_or(|at| windows[at].hidden), "{own}");
    }
    assert!(!windows[place("button_hide")].hidden);
}

#[test]
fn a_screen_of_no_rows_has_none_and_one_of_no_close_button_or_a_row_s_text_is_refused() {
    // With no first player's window, no row is the first.
    assert_eq!(convert("StaticTextPlayer0").unwrap().0.screen.rows, []);
    let lacks = |own: &str| match convert(own) {
        Err(ZeroHourError::NoWindow { window, .. }) => window,
        other => panic!("{own}: {other:?}"),
    };
    assert_eq!(lacks("ButtonHide"), "ButtonHide");
    assert_eq!(lacks("StaticTextStatus1"), "StaticTextStatus1");
    assert_eq!(lacks("RadioButtonBuddies"), "RadioButtonBuddies");
    // A mute button the layout lacks is no row's need.
    assert_eq!(convert("ButtonUnMute0").unwrap().0.screen.rows.len(), 2);
}
