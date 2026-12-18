use std::collections::BTreeMap;
use std::fmt;

use campfire_client_files::{Chord, Key, KeyModifiers};
use campfire_common::NamedEnum;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{BlockKinds, FlagSet, IniLine, IniText};

/// What the import reads of Zero Hour's `CommandMap.ini` files, as `MetaMap::parseMetaMap` reads
/// them: the mapping of each event the import converts, a block of an event already read
/// changing the fields it gives, each field of an event no block gave the default
/// `MetaMap::getMetaMapRec` gives, and the blocks of the events it does not convert passed over.
#[derive(Debug, Default)]
pub(crate) struct CommandMapIni {
    mappings: BTreeMap<MetaEvent, KeyMapping>,
}

/// An event of the map the import converts, by its name in `GameMessageMetaTypeNames`: a control
/// group's, of the groups 0 to 9; a saved view's, of the views 1 to 8; or one of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MetaEvent {
    Group(GroupEvent, u8),
    View(ViewEvent, u8),
    Own(OwnEvent),
}

/// An event of a control group, by its name less its group's digit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, NamedEnum)]
pub enum GroupEvent {
    #[name = "create_team"]
    Create,
    #[name = "select_team"]
    Select,
    #[name = "add_team"]
    Add,
    #[name = "view_team"]
    View,
}

/// An event of a saved view, by its name less its view's digit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, NamedEnum)]
pub enum ViewEvent {
    #[name = "save_view"]
    Save,
    #[name = "view_view"]
    Recall,
}

/// An event of no group and no view the import converts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, NamedEnum)]
pub enum OwnEvent {
    SelectAll,
    SelectAllAircraft,
    SelectMatchingUnits,
    SelectNextUnit,
    SelectPrevUnit,
    SelectNextWorker,
    SelectPrevWorker,
    SelectNextIdleWorker,
    SelectHero,
    ViewCommandCenter,
    ViewLastRadarEvent,
    Stop,
    Scatter,
    CreateFormation,
    PlaceBeacon,
    DeleteBeacon,
    ChatEveryone,
    ChatAllies,
    Diplomacy,
    #[name = "begin_forceattack"]
    BeginForceAttack,
    BeginWaypoints,
}

/// What a block maps its event to: a key, none for `KEY_NONE`; the key's transition; the modifiers
/// held with it, matched exactly; and whether the game takes it in a match, its `UseableIn`
/// holding `GAME`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct KeyMapping {
    key: Option<Key>,
    transition: Transition,
    modifiers: KeyModifiers,
    in_game: bool,
}

/// A key's transition that a mapping takes, `MappableKeyTransition`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Transition {
    Down,
    Up,
    DoubleDown,
}

/// A mapping's `UseableIn`, of which the import reads `GAME` alone, as a set of flags of
/// `TheCommandUsableInNames`.
#[derive(Debug, Clone, Copy, Default)]
struct UsableIn {
    game: bool,
}

/// The groups' digits, `CREATE_TEAM0` to `9`, and the views', `SAVE_VIEW1` to `8`.
pub(crate) const GROUPS: core::ops::RangeInclusive<u8> = 0..=9;
pub(crate) const VIEWS: core::ops::RangeInclusive<u8> = 1..=8;

/// The transitions by their names, `TransitionNames`.
const TRANSITIONS: &[(&str, Transition)] = &[
    ("DOWN", Transition::Down),
    ("UP", Transition::Up),
    ("DOUBLEDOWN", Transition::DoubleDown),
];

/// The modifiers by their names, `ModifierNames`.
const MODIFIERS: &[(&str, KeyModifiers)] = &[
    ("NONE", KeyModifiers::NONE),
    ("CTRL", modifiers(false, true, false)),
    ("ALT", modifiers(false, false, true)),
    ("SHIFT", modifiers(true, false, false)),
    ("CTRL_ALT", modifiers(false, true, true)),
    ("SHIFT_CTRL", modifiers(true, true, false)),
    ("SHIFT_ALT", modifiers(true, false, true)),
    ("SHIFT_ALT_CTRL", modifiers(true, true, true)),
];

/// The keys by their names, `KeyNames`, each the key in its place on the keyboard.
const KEYS: &[(&str, Option<Key>)] = &[
    ("KEY_KP0", Some(Key::Numpad0)),
    ("KEY_KP1", Some(Key::Numpad1)),
    ("KEY_KP2", Some(Key::Numpad2)),
    ("KEY_KP3", Some(Key::Numpad3)),
    ("KEY_KP4", Some(Key::Numpad4)),
    ("KEY_KP5", Some(Key::Numpad5)),
    ("KEY_KP6", Some(Key::Numpad6)),
    ("KEY_KP7", Some(Key::Numpad7)),
    ("KEY_KP8", Some(Key::Numpad8)),
    ("KEY_KP9", Some(Key::Numpad9)),
    ("KEY_KPDEL", Some(Key::NumpadDecimal)),
    ("KEY_KPSTAR", Some(Key::NumpadMultiply)),
    ("KEY_KPMINUS", Some(Key::NumpadSubtract)),
    ("KEY_KPPLUS", Some(Key::NumpadAdd)),
    ("KEY_KPENTER", Some(Key::NumpadEnter)),
    ("KEY_KPSLASH", Some(Key::NumpadDivide)),
    ("KEY_ESC", Some(Key::Escape)),
    ("KEY_BACKSPACE", Some(Key::Backspace)),
    ("KEY_ENTER", Some(Key::Enter)),
    ("KEY_SPACE", Some(Key::Space)),
    ("KEY_TAB", Some(Key::Tab)),
    ("KEY_F1", Some(Key::F1)),
    ("KEY_F2", Some(Key::F2)),
    ("KEY_F3", Some(Key::F3)),
    ("KEY_F4", Some(Key::F4)),
    ("KEY_F5", Some(Key::F5)),
    ("KEY_F6", Some(Key::F6)),
    ("KEY_F7", Some(Key::F7)),
    ("KEY_F8", Some(Key::F8)),
    ("KEY_F9", Some(Key::F9)),
    ("KEY_F10", Some(Key::F10)),
    ("KEY_F11", Some(Key::F11)),
    ("KEY_F12", Some(Key::F12)),
    ("KEY_A", Some(Key::KeyA)),
    ("KEY_B", Some(Key::KeyB)),
    ("KEY_C", Some(Key::KeyC)),
    ("KEY_D", Some(Key::KeyD)),
    ("KEY_E", Some(Key::KeyE)),
    ("KEY_F", Some(Key::KeyF)),
    ("KEY_G", Some(Key::KeyG)),
    ("KEY_H", Some(Key::KeyH)),
    ("KEY_I", Some(Key::KeyI)),
    ("KEY_J", Some(Key::KeyJ)),
    ("KEY_K", Some(Key::KeyK)),
    ("KEY_L", Some(Key::KeyL)),
    ("KEY_M", Some(Key::KeyM)),
    ("KEY_N", Some(Key::KeyN)),
    ("KEY_O", Some(Key::KeyO)),
    ("KEY_P", Some(Key::KeyP)),
    ("KEY_Q", Some(Key::KeyQ)),
    ("KEY_R", Some(Key::KeyR)),
    ("KEY_S", Some(Key::KeyS)),
    ("KEY_T", Some(Key::KeyT)),
    ("KEY_U", Some(Key::KeyU)),
    ("KEY_V", Some(Key::KeyV)),
    ("KEY_W", Some(Key::KeyW)),
    ("KEY_X", Some(Key::KeyX)),
    ("KEY_Y", Some(Key::KeyY)),
    ("KEY_Z", Some(Key::KeyZ)),
    ("KEY_1", Some(Key::Digit1)),
    ("KEY_2", Some(Key::Digit2)),
    ("KEY_3", Some(Key::Digit3)),
    ("KEY_4", Some(Key::Digit4)),
    ("KEY_5", Some(Key::Digit5)),
    ("KEY_6", Some(Key::Digit6)),
    ("KEY_7", Some(Key::Digit7)),
    ("KEY_8", Some(Key::Digit8)),
    ("KEY_9", Some(Key::Digit9)),
    ("KEY_0", Some(Key::Digit0)),
    ("KEY_MINUS", Some(Key::Minus)),
    ("KEY_EQUAL", Some(Key::Equal)),
    ("KEY_LBRACKET", Some(Key::BracketLeft)),
    ("KEY_RBRACKET", Some(Key::BracketRight)),
    ("KEY_SEMICOLON", Some(Key::Semicolon)),
    ("KEY_APOSTROPHE", Some(Key::Quote)),
    ("KEY_TICK", Some(Key::Backquote)),
    ("KEY_BACKSLASH", Some(Key::Backslash)),
    ("KEY_COMMA", Some(Key::Comma)),
    ("KEY_PERIOD", Some(Key::Period)),
    ("KEY_SLASH", Some(Key::Slash)),
    ("KEY_UP", Some(Key::ArrowUp)),
    ("KEY_DOWN", Some(Key::ArrowDown)),
    ("KEY_LEFT", Some(Key::ArrowLeft)),
    ("KEY_RIGHT", Some(Key::ArrowRight)),
    ("KEY_HOME", Some(Key::Home)),
    ("KEY_END", Some(Key::End)),
    ("KEY_PGUP", Some(Key::PageUp)),
    ("KEY_PGDN", Some(Key::PageDown)),
    ("KEY_INS", Some(Key::Insert)),
    ("KEY_DEL", Some(Key::Delete)),
    ("KEY_NONE", None),
];

/// The modifiers of `shift`, `control` and `alt`.
const fn modifiers(shift: bool, control: bool, alt: bool) -> KeyModifiers {
    KeyModifiers {
        shift,
        control,
        alt,
    }
}

impl CommandMapIni {
    /// Reads one INI file, each block's fields changing its event's mapping; an error for a block
    /// of another kind, or a field's value the game's lists do not hold.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        for block in IniText::of(bytes)
            .lines()
            .blocks(BlockKinds::One("commandmap"))
        {
            let block = block?;
            let Some(event) = MetaEvent::named(block.name()?) else {
                continue;
            };
            let mapping = self.mappings.entry(event).or_insert(KeyMapping::NONE);
            for line in &block.fields {
                mapping.set(line)?;
            }
        }
        Ok(())
    }

    /// The chord a match takes for `event`: its mapping's key, with its modifiers, pressed down in
    /// a match; none for a mapping of no key, of a key's release or a double press, or not of a
    /// match, which the import passes over.
    pub(crate) fn chord(&self, event: MetaEvent) -> Option<Chord> {
        self.mappings
            .get(&event)
            .copied()
            .and_then(KeyMapping::chord)
    }

    /// The modifiers a match takes for `event`, a mode of a click held while they are: its
    /// mapping's, of no key, pressed down in a match, as `MetaEventTranslator::onKeyEvent`
    /// begins a mode as the modifiers held change; none for a mapping of a key, of a release, of
    /// no modifier, or not of a match.
    pub(crate) fn modifiers(&self, event: MetaEvent) -> Option<KeyModifiers> {
        let mapping = self.mappings.get(&event)?;
        let held = mapping.key.is_none()
            && mapping.transition == Transition::Down
            && mapping.in_game
            && mapping.modifiers != KeyModifiers::NONE;
        held.then_some(mapping.modifiers)
    }

    /// Maps each event that no file gives a key to the key `MetaMap::generateMetaMap` gives it,
    /// of those the import converts: the next idle worker to Control with I.
    pub(crate) fn generate(&mut self) {
        let idle = MetaEvent::Own(OwnEvent::SelectNextIdleWorker);
        let mapping = self.mappings.entry(idle).or_insert(KeyMapping::NONE);
        if mapping.key.is_none() {
            *mapping = KeyMapping {
                key: Some(Key::KeyI),
                transition: Transition::Down,
                modifiers: modifiers(false, true, false),
                in_game: true,
            };
        }
    }
}

impl MetaEvent {
    /// The event of `name`, in either case; none for an event the import does not convert, or a
    /// group's or a view's of a digit the game does not list.
    fn named(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        if let Some(own) = OwnEvent::named(&name) {
            return Some(Self::Own(own));
        }
        let (event, digit) = name.split_at_checked(name.len().checked_sub(1)?)?;
        let digit = digit.parse::<u8>().ok()?;
        match (GroupEvent::named(event), ViewEvent::named(event)) {
            (Some(group), _) if GROUPS.contains(&digit) => Some(Self::Group(group, digit)),
            (_, Some(view)) if VIEWS.contains(&digit) => Some(Self::View(view, digit)),
            _ => None,
        }
    }
}

/// Its name in `GameMessageMetaTypeNames`, as `SELECT_TEAM3`.
impl fmt::Display for MetaEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (name, digit) = match *self {
            Self::Group(event, digit) => (event.name(), Some(digit)),
            Self::View(event, digit) => (event.name(), Some(digit)),
            Self::Own(event) => (event.name(), None),
        };
        f.write_str(&name.to_ascii_uppercase())?;
        digit.map_or(Ok(()), |digit| write!(f, "{digit}"))
    }
}

impl KeyMapping {
    /// A mapping no block gave a field of, as `MetaMap::getMetaMapRec` makes it.
    const NONE: Self = Self {
        key: None,
        transition: Transition::Down,
        modifiers: KeyModifiers::NONE,
        in_game: false,
    };

    /// Sets the field of `line`; a field the import does not read, as `Category`, changes
    /// nothing.
    fn set(&mut self, line: &IniLine<'_>) -> Result<(), IniError> {
        match line.word() {
            "key" => self.key = line.listed(KEYS)?,
            "transition" => self.transition = line.listed(TRANSITIONS)?,
            "modifiers" => self.modifiers = line.listed(MODIFIERS)?,
            "useablein" => {
                let mut usable = UsableIn { game: self.in_game };
                line.set_flags(&mut usable)?;
                self.in_game = usable.game;
            }
            _ => {}
        }
        Ok(())
    }

    /// Its chord, when it maps a key pressed down in a match.
    fn chord(self) -> Option<Chord> {
        let taken = self.transition == Transition::Down && self.in_game;
        let key = self.key.filter(|_| taken)?;
        Some(Chord {
            key,
            modifiers: self.modifiers,
        })
    }
}

impl FlagSet for UsableIn {
    fn clear(&mut self) {
        *self = Self::default();
    }

    fn set(&mut self, name: &str, on: bool) -> bool {
        if name.eq_ignore_ascii_case("game") {
            self.game = on;
        }
        ["shell", "game", "observer"]
            .iter()
            .any(|listed| name.eq_ignore_ascii_case(listed))
    }
}

#[cfg(test)]
mod tests;
