use std::sync::Arc;

use bevy::asset::AssetApp;
use bevy::image::Image;
use bevy::input::ButtonState;
use bevy::time::TimeUpdateStrategy;
use campfire_client_files::{Chord, HudFile, Key as ChordKey, KeysFile};
use campfire_common::PlayerSlot;
use campfire_test_packages::TestMode;

use super::*;
use crate::test_app;
use crate::view::client_data::chat_binding::{ChatBinding, samples};
use crate::window_layouts::WindowLayoutsPlugin;

/// The app of a client that plays the lane mode's second slot, of the chat of
/// `samples::chat`, Enter its chord to everyone and Backspace to the allies, and lines of 2 at
/// most, each shown 1 s and fading over 0.4 s.
fn chatting() -> App {
    let mut app = test_app::view();
    test_app::play(&mut app);
    app.init_asset::<Image>();
    app.add_message::<KeyboardInput>();
    app.add_plugins((WindowLayoutsPlugin, ChatPlugin));
    app.insert_resource(ClientPackages::of(&Arc::new(TestMode::Lane.packages())));
    app.insert_resource(EngineText::english());
    app.init_resource::<ClientChat>();
    let chat = samples::chat("entry", "label");
    let binding = ChatBinding::bind(chat, |_| Some(samples::layout(64))).unwrap();
    app.insert_resource(MatchChat(Some(binding)));
    let count = |count| std::num::NonZeroU8::new(count).unwrap();
    let messages = MessageLines {
        at: [10, 10],
        points: count(10),
        most: count(2),
        life_ms: 1000,
        fade_ms: 400,
    };
    app.insert_resource(MatchHud(HudFile {
        messages: Some(messages),
        ..HudFile::default()
    }));
    app.insert_resource(InputMap::new(KeysFile {
        chat_everyone: vec![Chord::plain(ChordKey::Enter)],
        chat_allies: vec![Chord::plain(ChordKey::Backspace)],
        ..KeysFile::default()
    }));
    app.update();
    app
}

/// Presses `key` for a frame, then lets it go.
fn press(app: &mut App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    app.update();
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.release(key);
    keys.clear();
}

/// Types Enter into the window, as the keyboard tells it, for a frame.
fn enter(app: &mut App) {
    app.world_mut().write_message(KeyboardInput {
        key_code: KeyCode::Enter,
        logical_key: Key::Enter,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
    app.update();
}

/// Whom the entry's line is to while it is open, whether its root shows, its label's text, and
/// its entry's line.
fn entry(app: &App) -> (Option<ChatTo>, Visibility, String, String) {
    let world = app.world();
    let chat_box = world.resource::<ChatBox>();
    let line = world.get::<EditableText>(chat_box.entry).unwrap().value();
    (
        chat_box.open,
        *world.get::<Visibility>(chat_box.root).unwrap(),
        world.get::<Text>(chat_box.label).unwrap().0.clone(),
        line.to_string(),
    )
}

fn type_line(app: &mut App, line: &str) {
    let entry = app.world().resource::<ChatBox>().entry;
    let mut field = app.world_mut().get_mut::<EditableText>(entry).unwrap();
    field.editor_mut().set_text(line);
}

fn said(app: &mut App) -> Vec<ChatSay> {
    let mut said = Vec::new();
    app.world_mut()
        .resource_mut::<ClientChat>()
        .take_said(&mut said);
    said
}

#[test]
fn a_chord_opens_the_entry_enter_sends_its_line_and_escape_closes_it_keeping_the_line() {
    let mut app = chatting();
    let hidden = (None, Visibility::Hidden, String::new(), String::new());
    assert_eq!(entry(&app), hidden);
    // Backspace opens it to the allies, its label the allies', the entry holding the focus.
    press(&mut app, KeyCode::Backspace);
    let entry_of = app.world().resource::<ChatBox>().entry;
    let allies = (
        Some(ChatTo::Allies),
        Visibility::Inherited,
        "East".to_owned(),
        String::new(),
    );
    assert_eq!(entry(&app), allies);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(entry_of));
    // Enter sends its line, trimmed, and closes it, emptied and unfocused.
    type_line(&mut app, "  push mid ");
    enter(&mut app);
    let text = ChatText::new("push mid").unwrap();
    let to = ChatTo::Allies;
    assert_eq!(said(&mut app), [ChatSay { to, text }]);
    assert_eq!(entry(&app).0, None);
    assert_eq!(entry(&app).1, Visibility::Hidden);
    assert_eq!(entry(&app).3, "");
    assert_eq!(app.world().resource::<InputFocus>().get(), None);
    // Enter's chord opens it to everyone; a line of spaces sends nothing and closes it.
    press(&mut app, KeyCode::Enter);
    assert_eq!(entry(&app).0, Some(ChatTo::Everyone));
    assert_eq!(entry(&app).2, "West");
    type_line(&mut app, "   ");
    enter(&mut app);
    assert_eq!(said(&mut app), []);
    assert_eq!(entry(&app).0, None);
    // Losing the focus, as Escape takes it, closes it and keeps its line, which the next open
    // shows; Enter with no focus sends nothing.
    press(&mut app, KeyCode::Enter);
    type_line(&mut app, "wait");
    app.world_mut().resource_mut::<InputFocus>().clear();
    app.update();
    assert_eq!(entry(&app).0, None);
    assert_eq!(entry(&app).3, "wait");
    enter(&mut app);
    assert_eq!(said(&mut app), []);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(entry(&app).0, Some(ChatTo::Allies));
    assert_eq!(entry(&app).3, "wait");
    // A client that plays no slot opens none.
    let mut watching = chatting();
    let packages = Arc::new(TestMode::Lane.packages());
    let hz = std::num::NonZeroU32::new(30).unwrap();
    watching.insert_resource(JoinState::waiting(packages, hz));
    press(&mut watching, KeyCode::Enter);
    assert_eq!(entry(&watching), hidden);
}

#[test]
fn the_newest_lines_show_in_their_speakers_colors_then_fade_out() {
    let mut app = chatting();
    let heard = |from, text| ChatHeard {
        from: PlayerSlot::new(from),
        text: ChatText::new(text).unwrap(),
    };
    let mut chat = app.world_mut().resource_mut::<ClientChat>();
    chat.hear_line(heard(0, "gl"));
    chat.hear_line(heard(1, "hf"));
    chat.hear_line(heard(0, "gg { $x }"));
    app.update();
    let colors = app.world().resource::<MatchColors>();
    let color = |from| colors.color(Wearer::Player(PlayerSlot::new(from)));
    let (first, second) = (color(1), color(0));
    assert_ne!(first, second);
    let shown = |app: &App| {
        let lines = app.world().resource::<ChatLines>();
        (lines.lines.iter())
            .map(|&line| {
                let world = app.world();
                let text = world.get::<Text>(line).unwrap().0.clone();
                let color = world.get::<TextColor>(line).unwrap().0;
                let shadow = world.get::<TextShadow>(line).unwrap().color;
                let visibility = *world.get::<Visibility>(line).unwrap();
                (text, color, shadow, visibility)
            })
            .collect::<Vec<_>>()
    };
    // Of 2 lines at most, the oldest goes: player 2's, then player 1's newest, the newest last,
    // its text as it was said.
    let line = |text: &str, color: Color, alpha: f32| {
        (
            text.to_owned(),
            color.with_alpha(alpha),
            Color::BLACK.with_alpha(alpha),
            Visibility::Inherited,
        )
    };
    let whole = [
        line("[Player 2] hf", first, 1.0),
        line("[Player 1] gg { $x }", second, 1.0),
    ];
    assert_eq!(shown(&app), whole);
    // At 1.2 s, 0.2 s into its 0.4 s fade, each is half there; at 1.4 s, gone.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        1200,
    )));
    app.update();
    let half = [
        line("[Player 2] hf", first, 0.5),
        line("[Player 1] gg { $x }", second, 0.5),
    ];
    assert_eq!(shown(&app), half);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        200,
    )));
    app.update();
    let gone: Vec<Visibility> = shown(&app).into_iter().map(|line| line.3).collect();
    assert_eq!(gone, [Visibility::Hidden; 2]);
    assert!(app.world().resource::<ChatLines>().heard.is_empty());
}

#[test]
fn a_line_is_whole_through_its_life_then_fades_evenly() {
    // A life of 1 s and a fade of 0.4 s: whole at 0 and at 1 s, half at 1.2 s, gone at 1.4 s;
    // a fade of none takes it at the life's end; it came at 5 s.
    let line = HeardLine {
        text: String::new(),
        color: Color::WHITE,
        came: Duration::from_secs(5),
    };
    let look = |fade_ms| MessageLines {
        at: [0, 0],
        points: std::num::NonZeroU8::MIN,
        most: std::num::NonZeroU8::MIN,
        life_ms: 1000,
        fade_ms,
    };
    let at = |ms: u64| Duration::from_millis(5000 + ms);
    let alphas = [0, 1000, 1200, 1300, 1400].map(|ms| line.alpha(at(ms), look(400)));
    assert_eq!(alphas, [Some(1.0), Some(1.0), Some(0.5), Some(0.25), None]);
    assert_eq!(line.alpha(at(999), look(0)), Some(1.0));
    assert_eq!(line.alpha(at(1000), look(0)), None);
}
