use std::collections::BTreeMap;

use campfire_client_files::{WindowDraw, WindowKind};

use super::*;
use crate::zero_hour::format::wnd::wnd_file::WndFile;
use crate::zero_hour::format::wnd::wnd_file::samples::in_game_chat;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::window_drop_cause::WindowDropCause;
use crate::zero_hour::samples::declared;
use crate::zero_hour::stages::layout_import::samples::{Sources, causes};
use crate::zero_hour::stages::panel_import::PanelImport;

#[test]
fn the_chat_names_its_entry_and_label_blanks_the_label_and_hides_the_clear_button() {
    let layout = ArchiveLayout {
        path: ArchivePath::of("window\\ingamechat.wnd"),
        file: WndFile::read(in_game_chat().as_bytes()).unwrap(),
    };
    let sources = Sources::new();
    let (mut panel, mut losses) = (PanelImport::default(), LossLog::default());
    let mut import = sources.import(&mut panel, &mut losses);
    let chat = ChatImport::convert(&layout, &mut import).unwrap();
    let text = |id: &str| TextId::new(id).unwrap();
    let entry = ChatEntry {
        layout: declared("in_game_chat"),
        entry: declared("text_entry_chat"),
        label: declared("static_text_chat_type"),
        everyone: text("chat-everyone"),
        allies: text("chat-allies"),
    };
    assert_eq!(chat.entry, entry);
    assert_eq!(chat.name, entry.layout);
    // The labels' strings the fixture lacks read as the labels past their colons.
    let texts: Vec<(&str, &str)> = (import.texts.iter())
        .map(|(id, text)| (id.as_str(), text.text().unwrap()))
        .collect();
    assert_eq!(
        texts,
        [("chat-allies", "Allies"), ("chat-everyone", "Everyone")]
    );
    // The root, the entry of 64 characters, the label of no text's id, and the button, hidden.
    let windows = chat.layout.windows();
    assert_eq!(windows.len(), 4);
    let place = |own: &str| chat.layout.place_of(own).unwrap();
    let WindowKind::EntryField(field) = &windows[place("text_entry_chat")].kind else {
        panic!("the entry is an entry field");
    };
    assert_eq!(field.most_chars, 64);
    // Drawn in colors, it fills its rectangle with its first color and border.
    let fill = WindowDraw::Fill {
        color: [2, 2, 2, 102],
        border: [2, 2, 2, 255],
    };
    assert_eq!(windows[place("text_entry_chat")].draws.enabled, fill);
    let label = &windows[place("static_text_chat_type")];
    assert_eq!(label.text.as_ref().map(|text| text.id.clone()), Some(None));
    assert!(windows[place("button_clear")].hidden);
    assert!(!label.hidden);
    // The clear button's label, which the fixture's strings lack, is its one loss.
    drop(import);
    assert_eq!(
        causes(losses),
        [(
            "InGameChat.wnd:ButtonClear".to_owned(),
            WindowDropCause::Label
        )]
    );
}

#[test]
fn the_messages_show_their_delay_then_fade_as_the_game_lowers_their_alpha() {
    // Retail's 75 000 ms is 2250 frames; from the age of 2251, 22 a frame take 255 in 12
    // frames, 400 ms. The constructor's 5000 ms is 150 frames; 1 a frame for the ages to 199
    // leaves 206, 2 for those to 299 leaves 6, 3 for two more none: 151 frames, 5033 ms. A
    // delay of none: no fall for the ages to 99, 1 to 199 leaves 155, 2 for 78 frames none:
    // 277 frames, 9233 ms.
    let ui = |delay_ms| InGameUiIni {
        message_at: [10, 12],
        message_points: NonZeroU8::new(11).unwrap(),
        message_delay_ms: delay_ms,
        cursors: BTreeMap::new(),
    };
    let lines = ChatImport::messages(&ui(75000));
    let retail = MessageLines {
        at: [10, 12],
        points: NonZeroU8::new(11).unwrap(),
        most: NonZeroU8::new(6).unwrap(),
        life_ms: 75000,
        fade_ms: 400,
    };
    assert_eq!(lines, retail);
    let fades = [5000, 0].map(|delay| ChatImport::messages(&ui(delay)).fade_ms);
    assert_eq!(fades, [5033, 9233]);
}
