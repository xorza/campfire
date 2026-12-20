use bevy::ecs::resource::Resource;
use bevy::ecs::system::Res;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use campfire_client_files::{Chord, Key, KeyModifiers, KeysFile, Press};

/// The client's keys: the mode's `client/keys.toml`, or the engine's own for a mode of none,
/// each chord pressed when its key is and exactly its modifiers are held (02-engine-core.md, Keys
/// are the mode's data).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub(crate) struct InputMap {
    file: KeysFile,
}

/// An action of the client that its chords do, any of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Act {
    Stop,
    DropBuild,
    Shop,
    Perks,
    Pause,
    Slower,
    Faster,
    Save,
    Load,
    Report,
    Vitals,
    SelectArmy,
    SelectAircraft,
    SelectMatching,
    NextUnit,
    PreviousUnit,
    NextWorker,
    PreviousWorker,
    IdleWorker,
    SelectHero,
    ViewBase,
    ViewEvent,
    Scatter,
    Formation,
    PlaceBeacon,
    DeleteBeacon,
    ChatEveryone,
    ChatAllies,
    Diplomacy,
    ScrollLeft,
    ScrollRight,
    ScrollUp,
    ScrollDown,
    ZoomIn,
    ZoomOut,
    TurnLeft,
    TurnRight,
    ResetCamera,
}

/// What a right click orders by the modifiers held with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClickKind {
    Plain,
    ForceAttack,
    Waypoint,
}

/// A row of chords, one for each slot in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChordRow {
    Cast,
    Learn,
    Items,
    GroupMake,
    GroupSelect,
    GroupAdd,
    GroupView,
    ViewSave,
    ViewRecall,
}

impl InputMap {
    pub(crate) const fn new(file: KeysFile) -> Self {
        Self { file }
    }

    /// What a press of a button is, the mode's rule of a drag and a click.
    pub(crate) const fn press(&self) -> Press {
        self.file.press
    }

    /// Whether a chord of `act` is held.
    pub(crate) fn is_held(&self, act: Act, keys: &ButtonInput<KeyCode>) -> bool {
        let modifiers = held_modifiers(keys);
        self.chords(act)
            .iter()
            .any(|chord| chord.modifiers == modifiers && keys.pressed(code(chord.key)))
    }

    /// Whether the keys give `act` a chord.
    pub(crate) fn is_bound(&self, act: Act) -> bool {
        !self.chords(act).is_empty()
    }

    /// Whether a chord of `act` went down this frame.
    pub(crate) fn pressed(&self, act: Act, keys: &ButtonInput<KeyCode>) -> bool {
        self.chords(act)
            .iter()
            .any(|&chord| Self::chord_pressed(chord, keys))
    }

    /// A run condition: whether a chord of any of `acts` went down this frame.
    pub(crate) fn on(
        acts: &'static [Act],
    ) -> impl FnMut(Res<'_, Self>, Res<'_, ButtonInput<KeyCode>>) -> bool + Clone {
        move |input: Res<'_, Self>, keys: Res<'_, ButtonInput<KeyCode>>| {
            acts.iter().any(|&act| input.pressed(act, &keys))
        }
    }

    /// The chords of `row`, by slot.
    pub(crate) fn row(&self, row: ChordRow) -> &[Chord] {
        match row {
            ChordRow::Cast => &self.file.cast,
            ChordRow::Learn => &self.file.learn,
            ChordRow::Items => &self.file.items,
            ChordRow::GroupMake => &self.file.group_make,
            ChordRow::GroupSelect => &self.file.group_select,
            ChordRow::GroupAdd => &self.file.group_add,
            ChordRow::GroupView => &self.file.group_view,
            ChordRow::ViewSave => &self.file.view_save,
            ChordRow::ViewRecall => &self.file.view_recall,
        }
    }

    /// Whether `chord` does an act or a row's slot.
    fn binds(&self, chord: Chord) -> bool {
        self.file.chords().any(|bound| bound == chord)
    }

    /// Whether `chord` went down this frame.
    pub(crate) fn chord_pressed(chord: Chord, keys: &ButtonInput<KeyCode>) -> bool {
        chord.modifiers == held_modifiers(keys) && keys.just_pressed(code(chord.key))
    }

    /// Whether `chord`, which no act or row's slot does, went down this frame, which then no
    /// other reader of the frame sees go down: a chord an act does stays the act's
    /// (02-engine-core.md, A key presses a shown button).
    pub(crate) fn take_unbound(&self, chord: Chord, keys: &mut ButtonInput<KeyCode>) -> bool {
        Self::chord_pressed(chord, keys)
            && !self.binds(chord)
            && keys.clear_just_pressed(code(chord.key))
    }

    /// Lets go of every key, the modifiers held but, which a chord of a later frame still counts.
    pub(crate) fn drop_keys(keys: &mut ButtonInput<KeyCode>) {
        let held = MODIFIERS.map(|key| keys.pressed(key).then_some(key));
        keys.reset_all();
        for key in held.into_iter().flatten() {
            keys.press(key);
            keys.clear_just_pressed(key);
        }
    }

    /// Whether the modifiers that orbit the camera are exactly the ones held.
    pub(crate) fn orbits(&self, keys: &ButtonInput<KeyCode>) -> bool {
        held_modifiers(keys) == self.file.orbit
    }

    /// Whether the modifiers that add to the selection are held, others with them or not.
    pub(crate) fn adds(&self, keys: &ButtonInput<KeyCode>) -> bool {
        self.file.add.held_in(held_modifiers(keys))
    }

    /// Whether the modifiers that take a double click's type across the map are held, others
    /// with them or not.
    pub(crate) fn across_map(&self, keys: &ButtonInput<KeyCode>) -> bool {
        self.file.across_map.held_in(held_modifiers(keys))
    }

    /// What the modifiers held make of a right click: a forced attack, a waypoint, or the
    /// click's own order (02-engine-core.md, Two held modifiers change a click's order).
    pub(crate) fn click_kind(&self, keys: &ButtonInput<KeyCode>) -> ClickKind {
        let held = held_modifiers(keys);
        if self.file.force_attack.held_in(held) {
            ClickKind::ForceAttack
        } else if self.file.waypoints.held_in(held) {
            ClickKind::Waypoint
        } else {
            ClickKind::Plain
        }
    }

    /// Whether the modifiers that send a waypoint are held, others with them or not.
    pub(crate) fn waypoints(&self, keys: &ButtonInput<KeyCode>) -> bool {
        self.file.waypoints.held_in(held_modifiers(keys))
    }

    fn chords(&self, act: Act) -> &[Chord] {
        let file = &self.file;
        match act {
            Act::Stop => &file.stop,
            Act::DropBuild => &file.drop_build,
            Act::Shop => &file.shop,
            Act::Perks => &file.perks,
            Act::Pause => &file.pause,
            Act::Slower => &file.slower,
            Act::Faster => &file.faster,
            Act::Save => &file.save,
            Act::Load => &file.load,
            Act::Report => &file.report,
            Act::Vitals => &file.vitals,
            Act::SelectArmy => &file.select_army,
            Act::SelectAircraft => &file.select_aircraft,
            Act::SelectMatching => &file.select_matching,
            Act::NextUnit => &file.next_unit,
            Act::PreviousUnit => &file.previous_unit,
            Act::NextWorker => &file.next_worker,
            Act::PreviousWorker => &file.previous_worker,
            Act::IdleWorker => &file.idle_worker,
            Act::SelectHero => &file.select_hero,
            Act::ViewBase => &file.view_base,
            Act::ViewEvent => &file.view_event,
            Act::Scatter => &file.scatter,
            Act::Formation => &file.formation,
            Act::PlaceBeacon => &file.place_beacon,
            Act::DeleteBeacon => &file.delete_beacon,
            Act::ChatEveryone => &file.chat_everyone,
            Act::ChatAllies => &file.chat_allies,
            Act::Diplomacy => &file.diplomacy,
            Act::ScrollLeft => &file.scroll_left,
            Act::ScrollRight => &file.scroll_right,
            Act::ScrollUp => &file.scroll_up,
            Act::ScrollDown => &file.scroll_down,
            Act::ZoomIn => &file.zoom_in,
            Act::ZoomOut => &file.zoom_out,
            Act::TurnLeft => &file.turn_left,
            Act::TurnRight => &file.turn_right,
            Act::ResetCamera => &file.reset_camera,
        }
    }
}

/// The keys of the modifiers, of either side.
const MODIFIERS: [KeyCode; 6] = [
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
    KeyCode::ControlLeft,
    KeyCode::ControlRight,
    KeyCode::AltLeft,
    KeyCode::AltRight,
];

/// The modifiers held, each of either side.
fn held_modifiers(keys: &ButtonInput<KeyCode>) -> KeyModifiers {
    KeyModifiers {
        shift: keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
        control: keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]),
        alt: keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]),
    }
}

/// Bevy's code of `key`, whose names are the W3C's too.
const fn code(key: Key) -> KeyCode {
    /// Maps each key named to Bevy's code of its name.
    macro_rules! codes {
        ($($name:ident),* $(,)?) => {
            match key {
                $(Key::$name => KeyCode::$name),*
            }
        };
    }
    codes! {
        Backquote, Backslash, BracketLeft, BracketRight, Comma,
        Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
        Equal,
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM,
        KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
        Minus, Period, Quote, Semicolon, Slash,
        Backspace, Enter, Space, Tab,
        Delete, End, Home, Insert, PageDown, PageUp,
        ArrowDown, ArrowLeft, ArrowRight, ArrowUp,
        Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9,
        NumpadAdd, NumpadDecimal, NumpadDivide, NumpadEnter, NumpadMultiply, NumpadSubtract,
        Escape,
        F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
    }
}

#[cfg(test)]
mod tests;
