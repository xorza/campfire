use std::fmt;

use bevy_math::Vec2;
use campfire_common::{EnumAll, EnumIdents};
use campfire_values::PackagePath;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::client_file::{ClientFile, ClientFormat};
use crate::client_path;

/// A mode's `client/keys.toml`: the keys of each of the client's actions, each a list of
/// chords, any of which does it; a field the file does not give keeps the engine's own keys, as
/// a mode of no file does (12-client.md, Keys are the mode's data). A chord does one action,
/// or one slot of one row (12-client.md, A chord does one act).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KeysFile {
    /// The chords that cast the avatar's abilities, one for each of its slots in their order.
    pub cast: Vec<Chord>,
    /// The chords that learn the next rank of the avatar's abilities, as `cast` gives them.
    pub learn: Vec<Chord>,
    /// The chords that cast the actions of the inventory's slots, one for each slot in their
    /// order: the inventory bar has a slot for each.
    pub items: Vec<Chord>,
    /// The chords that stop the selection.
    pub stop: Vec<Chord>,
    /// The chords that drop the build the player places.
    pub drop_build: Vec<Chord>,
    /// The chords that show and hide the shop.
    pub shop: Vec<Chord>,
    /// The chords that show and hide the panel of perks.
    pub perks: Vec<Chord>,
    /// The chords that pause a local match and play it on, step its speed down and up, save it,
    /// and load its latest save.
    pub pause: Vec<Chord>,
    pub slower: Vec<Chord>,
    pub faster: Vec<Chord>,
    pub save: Vec<Chord>,
    pub load: Vec<Chord>,
    /// The chords that write a report of what the client shows, for a bug the player sees
    /// (12-client.md, A report is a folder of plain files).
    pub report: Vec<Chord>,
    /// The chords that show and hide the panel of the client's vitals (02-engine-core.md, One
    /// overlay, on Ctrl+F10).
    pub vitals: Vec<Chord>,
    /// The chords that select the player's army, its aircraft and its units of the selection's
    /// types, the next and the previous of its units and of its workers, its next idle worker
    /// and its hero, the one that looks at its base, and the one that looks at the minimap's last
    /// event (12-client.md, The mode names what each key takes; 12-client.md, Radar
    /// events).
    pub select_army: Vec<Chord>,
    pub select_aircraft: Vec<Chord>,
    pub select_matching: Vec<Chord>,
    pub next_unit: Vec<Chord>,
    pub previous_unit: Vec<Chord>,
    pub next_worker: Vec<Chord>,
    pub previous_worker: Vec<Chord>,
    pub idle_worker: Vec<Chord>,
    pub select_hero: Vec<Chord>,
    pub view_base: Vec<Chord>,
    pub view_event: Vec<Chord>,
    /// The chords that scatter the selection and that make it a formation or break the one it
    /// holds (12-client.md, Scatter and formation are acts of the keys file).
    pub scatter: Vec<Chord>,
    pub formation: Vec<Chord>,
    /// The chords that start placing the player's beacon and that remove the beacons of the
    /// selection (04-capabilities/control.md, Beacons).
    pub place_beacon: Vec<Chord>,
    pub delete_beacon: Vec<Chord>,
    /// The chords that open the chat to everyone and to the player's allies, and send the line
    /// written while it is open (08-sessions.md, Chat).
    pub chat_everyone: Vec<Chord>,
    pub chat_allies: Vec<Chord>,
    /// The chords that show and hide the diplomacy screen (12-client.md, The diplomacy
    /// screen).
    pub diplomacy: Vec<Chord>,
    /// The chords that make, select, add and look at a control group, one for each group in
    /// their order, and the ones that save and recall a view of the camera, one for each view
    /// (12-client.md, Groups and saved views are the client's).
    pub group_make: Vec<Chord>,
    pub group_select: Vec<Chord>,
    pub group_add: Vec<Chord>,
    pub group_view: Vec<Chord>,
    pub view_save: Vec<Chord>,
    pub view_recall: Vec<Chord>,
    /// The chords held that scroll the camera, zoom it and turn it, and the ones that set it
    /// back.
    pub scroll_left: Vec<Chord>,
    pub scroll_right: Vec<Chord>,
    pub scroll_up: Vec<Chord>,
    pub scroll_down: Vec<Chord>,
    pub zoom_in: Vec<Chord>,
    pub zoom_out: Vec<Chord>,
    pub turn_left: Vec<Chord>,
    pub turn_right: Vec<Chord>,
    pub reset_camera: Vec<Chord>,
    /// The modifiers held with a drag of the middle button that orbit the camera, where none
    /// pans it.
    pub orbit: KeyModifiers,
    /// The modifiers held with a click or a drag that add to the selection, or take away a click's
    /// units all selected, and with a double click that selects a type on the map, not the screen
    /// alone, as Zero Hour's prefer-selection key and its alt do (12-client.md,
    /// Shift adds, a double click takes a kind).
    pub add: KeyModifiers,
    pub across_map: KeyModifiers,
    /// The modifiers held with a right click that force an attack at the unit under the cursor
    /// or the ground, and that send a waypoint to the ground, the first where both are held
    /// (12-client.md, Two held modifiers change a click's order).
    pub force_attack: KeyModifiers,
    pub waypoints: KeyModifiers,
    /// What a press of a button is, a selection's and the camera's.
    pub press: Press,
}

/// A package's file is untrusted, so a file whose chords give one chord to two actions or slots,
/// after the engine's keys fill the fields it does not give, fails to read, naming the chord; so
/// does one whose force-attack and waypoint modifiers are the same, which would leave the
/// waypoints none.
impl<'de> Deserialize<'de> for KeysFile {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let file = Unchecked::deserialize(deserializer)?;
        if let Some(chord) = file.repeated() {
            return Err(D::Error::custom(format!(
                "the chord `{chord}` does more than one action"
            )));
        }
        if file.force_attack == file.waypoints && file.waypoints != KeyModifiers::NONE {
            return Err(D::Error::custom(
                "a right click's force-attack and waypoint modifiers differ",
            ));
        }
        Ok(file)
    }
}

/// The keys file as its text gives it, before its chords are checked.
#[derive(Debug, Deserialize)]
#[serde(
    remote = "KeysFile",
    default = "KeysFile::default",
    deny_unknown_fields
)]
struct Unchecked {
    cast: Vec<Chord>,
    learn: Vec<Chord>,
    items: Vec<Chord>,
    stop: Vec<Chord>,
    drop_build: Vec<Chord>,
    shop: Vec<Chord>,
    perks: Vec<Chord>,
    pause: Vec<Chord>,
    slower: Vec<Chord>,
    faster: Vec<Chord>,
    save: Vec<Chord>,
    load: Vec<Chord>,
    report: Vec<Chord>,
    vitals: Vec<Chord>,
    select_army: Vec<Chord>,
    select_aircraft: Vec<Chord>,
    select_matching: Vec<Chord>,
    next_unit: Vec<Chord>,
    previous_unit: Vec<Chord>,
    next_worker: Vec<Chord>,
    previous_worker: Vec<Chord>,
    idle_worker: Vec<Chord>,
    select_hero: Vec<Chord>,
    view_base: Vec<Chord>,
    view_event: Vec<Chord>,
    scatter: Vec<Chord>,
    formation: Vec<Chord>,
    place_beacon: Vec<Chord>,
    delete_beacon: Vec<Chord>,
    chat_everyone: Vec<Chord>,
    chat_allies: Vec<Chord>,
    diplomacy: Vec<Chord>,
    group_make: Vec<Chord>,
    group_select: Vec<Chord>,
    group_add: Vec<Chord>,
    group_view: Vec<Chord>,
    view_save: Vec<Chord>,
    view_recall: Vec<Chord>,
    scroll_left: Vec<Chord>,
    scroll_right: Vec<Chord>,
    scroll_up: Vec<Chord>,
    scroll_down: Vec<Chord>,
    zoom_in: Vec<Chord>,
    zoom_out: Vec<Chord>,
    turn_left: Vec<Chord>,
    turn_right: Vec<Chord>,
    reset_camera: Vec<Chord>,
    orbit: KeyModifiers,
    add: KeyModifiers,
    across_map: KeyModifiers,
    force_attack: KeyModifiers,
    waypoints: KeyModifiers,
    press: Press,
}

/// The one rule of every press of a button, a selection's and the camera's: it drags once the
/// cursor moves more than `drag_px` logical pixels along either axis from where the button went
/// down, as Zero Hour's `SelectionTranslator` drags past `Mouse.ini`'s `DragTolerance`, one that
/// does not drag is a click while it lasts at most `click_s` seconds, and a click on the unit the
/// last one clicked, at most `double_s` seconds after it, is a double click
/// (12-client.md, Keys are the mode's data).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Press {
    pub drag_px: f32,
    pub click_s: f32,
    pub double_s: f32,
}

impl Press {
    /// Whether a press that went down at `from` drags with the cursor at `to`.
    pub fn drags(self, from: Vec2, to: Vec2) -> bool {
        (to - from).abs().max_element() > self.drag_px
    }

    /// Whether a press that did not drag, held for `seconds`, is a click.
    pub fn clicks(self, seconds: f64) -> bool {
        seconds <= f64::from(self.click_s)
    }

    /// Whether a click `seconds` after the last one on its unit is a double click.
    pub fn doubles(self, seconds: f64) -> bool {
        seconds <= f64::from(self.double_s)
    }
}

/// The engine's own press: Windows' default `SM_CXDRAG` and `SM_CYDRAG` of 4 pixels, so a hand
/// that shakes as it clicks still clicks, a click of up to 0.2 seconds, and Windows' default
/// double click time of 0.5 seconds (`GetDoubleClickTime`), by which Zero Hour's double click
/// comes.
impl Default for Press {
    fn default() -> Self {
        Self {
            drag_px: 4.0,
            click_s: 0.2,
            double_s: 0.5,
        }
    }
}

/// A package's file is untrusted, so a press of a length or a time not finite, or negative,
/// fails to read; a field it does not give keeps the engine's.
impl<'de> Deserialize<'de> for Press {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            drag_px: Option<f32>,
            click_s: Option<f32>,
            double_s: Option<f32>,
        }
        let Fields {
            drag_px,
            click_s,
            double_s,
        } = Fields::deserialize(deserializer)?;
        let engine = Self::default();
        let press = Self {
            drag_px: drag_px.unwrap_or(engine.drag_px),
            click_s: click_s.unwrap_or(engine.click_s),
            double_s: double_s.unwrap_or(engine.double_s),
        };
        let held = [press.drag_px, press.click_s, press.double_s]
            .iter()
            .all(|value| value.is_finite() && *value >= 0.0);
        if held {
            Ok(press)
        } else {
            Err(D::Error::custom(
                "a press's drag_px, click_s and double_s are finite and at least 0",
            ))
        }
    }
}

/// A key with the modifiers held with it, written as their names and its own joined by `+`, as
/// `Control+KeyQ`: it is pressed when its key is and its modifiers are exactly the ones held, as
/// Zero Hour's `MetaMap` matches a key's modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    pub key: Key,
    pub modifiers: KeyModifiers,
}

/// What a key's cap shows of a chord: its modifiers' names and its key's label, joined by `+`,
/// as `Control+Q`.
#[derive(Debug, Clone, Copy)]
pub struct ChordLabel(Chord);

/// The modifiers a chord holds, each of either side of the keyboard, written as their names
/// joined by `+`, as `Shift+Control`, and none as an empty text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeyModifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
}

/// A key of the keyboard but a modifier, by the W3C's `KeyboardEvent.code` name, which names a
/// key by its place, whatever a layout prints on it, in the order the W3C's tables list them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll, EnumIdents)]
pub enum Key {
    Backquote,
    Backslash,
    BracketLeft,
    BracketRight,
    Comma,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Equal,
    KeyA,
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeyH,
    KeyI,
    KeyJ,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyO,
    KeyP,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyU,
    KeyV,
    KeyW,
    KeyX,
    KeyY,
    KeyZ,
    Minus,
    Period,
    Quote,
    Semicolon,
    Slash,
    Backspace,
    Enter,
    Space,
    Tab,
    Delete,
    End,
    Home,
    Insert,
    PageDown,
    PageUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
    NumpadAdd,
    NumpadDecimal,
    NumpadDivide,
    NumpadEnter,
    NumpadMultiply,
    NumpadSubtract,
    Escape,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
}

impl Key {
    /// Its `KeyboardEvent.code` name, its identifier.
    pub const fn name(self) -> &'static str {
        Self::IDENTS[self as usize]
    }
}

impl KeysFile {
    /// Where a mode's package holds it.
    pub fn path() -> PackagePath {
        client_path::parse("client/keys.toml")
    }

    /// Every chord of every action and slot, in the order of its fields.
    pub fn chords(&self) -> impl Iterator<Item = Chord> + '_ {
        let Self {
            cast,
            learn,
            items,
            stop,
            drop_build,
            shop,
            perks,
            pause,
            slower,
            faster,
            save,
            load,
            report,
            vitals,
            select_army,
            select_aircraft,
            select_matching,
            next_unit,
            previous_unit,
            next_worker,
            previous_worker,
            idle_worker,
            select_hero,
            view_base,
            view_event,
            scatter,
            formation,
            place_beacon,
            delete_beacon,
            chat_everyone,
            chat_allies,
            diplomacy,
            group_make,
            group_select,
            group_add,
            group_view,
            view_save,
            view_recall,
            scroll_left,
            scroll_right,
            scroll_up,
            scroll_down,
            zoom_in,
            zoom_out,
            turn_left,
            turn_right,
            reset_camera,
            orbit: _,
            add: _,
            across_map: _,
            force_attack: _,
            waypoints: _,
            press: _,
        } = self;
        [
            cast,
            learn,
            items,
            stop,
            drop_build,
            shop,
            perks,
            pause,
            slower,
            faster,
            save,
            load,
            report,
            vitals,
            select_army,
            select_aircraft,
            select_matching,
            next_unit,
            previous_unit,
            next_worker,
            previous_worker,
            idle_worker,
            select_hero,
            view_base,
            view_event,
            scatter,
            formation,
            place_beacon,
            delete_beacon,
            chat_everyone,
            chat_allies,
            diplomacy,
            group_make,
            group_select,
            group_add,
            group_view,
            view_save,
            view_recall,
            scroll_left,
            scroll_right,
            scroll_up,
            scroll_down,
            zoom_in,
            zoom_out,
            turn_left,
            turn_right,
            reset_camera,
        ]
        .into_iter()
        .flatten()
        .copied()
    }

    /// The first chord that does two actions, or one action's two slots, or is twice in one list.
    /// Of the 90 keys' 8 sets of modifiers, a file holds at most 720 chords before one repeats, so
    /// the search over an untrusted file's chords stops within 721 of them.
    pub fn repeated(&self) -> Option<Chord> {
        let chords: Vec<Chord> = self.chords().collect();
        chords
            .iter()
            .enumerate()
            .find(|&(at, chord)| chords[..at].contains(chord))
            .map(|(_, &chord)| chord)
    }
}

/// The engine's own keys: Q, W, E and R cast and, with Control, learn; 1 to 6 cast the items; S
/// stops; Escape drops a build; P shows the shop; G shows the perks; Space pauses, minus and equals
/// or the keypad's minus and plus step the speed, F5 saves and F9 loads; the arrows scroll, and the
/// keypad's 8, 2, 4 and 6 zoom and turn, as the arrows do with Alt, for a keyboard with no keypad;
/// the keypad's 5 and Alt with Backspace set the camera back; Control with the middle button orbits
/// it; Shift adds to the selection and Alt takes a double click's type across the map, as Zero
/// Hour's do (12-client.md, Every key on a keyboard with no keypad); and a right click with
/// Control forces an attack and with Shift sends a waypoint, as OpenRA's and StarCraft II's do
/// (12-client.md, Two held modifiers change a click's order). The selection's sets, its
/// groups, the camera's views, the scatter, the formation and the beacons take none, as a MOBA has
/// no group and its items take the digits (12-client.md, The selection's and the camera's
/// keys are acts of the keys file).
impl Default for KeysFile {
    fn default() -> Self {
        let alt = KeyModifiers {
            alt: true,
            ..KeyModifiers::NONE
        };
        let control = KeyModifiers {
            control: true,
            ..KeyModifiers::NONE
        };
        let shift = KeyModifiers {
            shift: true,
            ..KeyModifiers::NONE
        };
        let plain = |keys: &[Key]| keys.iter().map(|&key| Chord::plain(key)).collect();
        let with = |key, modifiers| Chord { key, modifiers };
        let casts = [Key::KeyQ, Key::KeyW, Key::KeyE, Key::KeyR];
        Self {
            cast: plain(&casts),
            learn: casts.iter().map(|&key| with(key, control)).collect(),
            items: plain(&[
                Key::Digit1,
                Key::Digit2,
                Key::Digit3,
                Key::Digit4,
                Key::Digit5,
                Key::Digit6,
            ]),
            stop: plain(&[Key::KeyS]),
            drop_build: plain(&[Key::Escape]),
            shop: plain(&[Key::KeyP]),
            perks: plain(&[Key::KeyG]),
            pause: plain(&[Key::Space]),
            slower: plain(&[Key::Minus, Key::NumpadSubtract]),
            faster: plain(&[Key::Equal, Key::NumpadAdd]),
            save: plain(&[Key::F5]),
            load: plain(&[Key::F9]),
            report: plain(&[Key::F12]),
            vitals: vec![with(Key::F10, control)],
            select_army: Vec::new(),
            select_aircraft: Vec::new(),
            select_matching: Vec::new(),
            next_unit: Vec::new(),
            previous_unit: Vec::new(),
            next_worker: Vec::new(),
            previous_worker: Vec::new(),
            idle_worker: Vec::new(),
            select_hero: Vec::new(),
            view_base: Vec::new(),
            view_event: Vec::new(),
            scatter: Vec::new(),
            formation: Vec::new(),
            place_beacon: Vec::new(),
            delete_beacon: Vec::new(),
            chat_everyone: Vec::new(),
            chat_allies: Vec::new(),
            diplomacy: Vec::new(),
            group_make: Vec::new(),
            group_select: Vec::new(),
            group_add: Vec::new(),
            group_view: Vec::new(),
            view_save: Vec::new(),
            view_recall: Vec::new(),
            scroll_left: plain(&[Key::ArrowLeft]),
            scroll_right: plain(&[Key::ArrowRight]),
            scroll_up: plain(&[Key::ArrowUp]),
            scroll_down: plain(&[Key::ArrowDown]),
            zoom_in: vec![Chord::plain(Key::Numpad8), with(Key::ArrowUp, alt)],
            zoom_out: vec![Chord::plain(Key::Numpad2), with(Key::ArrowDown, alt)],
            turn_left: vec![Chord::plain(Key::Numpad4), with(Key::ArrowLeft, alt)],
            turn_right: vec![Chord::plain(Key::Numpad6), with(Key::ArrowRight, alt)],
            reset_camera: vec![Chord::plain(Key::Numpad5), with(Key::Backspace, alt)],
            orbit: control,
            add: shift,
            across_map: alt,
            force_attack: control,
            waypoints: shift,
            press: Press::default(),
        }
    }
}

impl Chord {
    /// `key` with no modifier.
    pub const fn plain(key: Key) -> Self {
        Self {
            key,
            modifiers: KeyModifiers::NONE,
        }
    }

    /// What a key's cap shows of it.
    pub const fn label(self) -> ChordLabel {
        ChordLabel(self)
    }

    /// The chord `text` writes; none for a key or a modifier it does not name, or a modifier
    /// named twice.
    fn parse(text: &str) -> Option<Self> {
        let (modifiers, key) = match text.rsplit_once('+') {
            Some((modifiers, key)) => (KeyModifiers::parse(modifiers)?, key),
            None => (KeyModifiers::NONE, text),
        };
        let key = Key::parse(key)?;
        Some(Self { key, modifiers })
    }
}

impl KeyModifiers {
    pub const NONE: Self = Self {
        shift: false,
        control: false,
        alt: false,
    };

    /// Whether each of its modifiers is held of `held`, and it names one; none is never held.
    pub const fn held_in(self, held: Self) -> bool {
        let any = self.shift || self.control || self.alt;
        any && (!self.shift || held.shift)
            && (!self.control || held.control)
            && (!self.alt || held.alt)
    }

    /// The modifiers `text` writes, none for an empty text; none for a name it does not know
    /// or one named twice.
    fn parse(text: &str) -> Option<Self> {
        let mut modifiers = Self::NONE;
        if text.is_empty() {
            return Some(modifiers);
        }
        for name in text.split('+') {
            let held = match name {
                "Shift" => &mut modifiers.shift,
                "Control" => &mut modifiers.control,
                "Alt" => &mut modifiers.alt,
                _ => return None,
            };
            if *held {
                return None;
            }
            *held = true;
        }
        Some(modifiers)
    }

    /// Each modifier held, with its name, in the order a chord writes them.
    fn named(self) -> impl Iterator<Item = &'static str> {
        [
            (self.shift, "Shift"),
            (self.control, "Control"),
            (self.alt, "Alt"),
        ]
        .into_iter()
        .filter_map(|(held, name)| held.then_some(name))
    }
}

impl Key {
    /// The key `name` names.
    fn parse(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|key| key.name() == name)
    }

    /// What a key's cap shows of it: a letter's or a digit's own, else its name.
    pub fn label(self) -> &'static str {
        let name = self.name();
        name.strip_prefix("Key")
            .or_else(|| name.strip_prefix("Digit"))
            .unwrap_or(name)
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for name in self.modifiers.named() {
            write!(f, "{name}+")?;
        }
        f.write_str(self.key.name())
    }
}

impl fmt::Display for ChordLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for name in self.0.modifiers.named() {
            write!(f, "{name}+")?;
        }
        f.write_str(self.0.key.label())
    }
}

impl fmt::Display for KeyModifiers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (at, name) in self.named().enumerate() {
            if at > 0 {
                f.write_str("+")?;
            }
            f.write_str(name)?;
        }
        Ok(())
    }
}

impl Serialize for Chord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// A package's file is untrusted, so a chord of a key or a modifier no chord names fails to read.
impl<'de> Deserialize<'de> for Chord {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| D::Error::custom("a chord is modifiers and a key by name"))
    }
}

impl Serialize for Key {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

/// A package's file is untrusted, so a key of no name fails to read.
impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| D::Error::custom("a key by its `KeyboardEvent.code` name"))
    }
}

impl Serialize for KeyModifiers {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for KeyModifiers {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| {
            D::Error::custom("modifiers are `Shift`, `Control` and `Alt`, each once")
        })
    }
}

impl ClientFile for KeysFile {
    const FORMAT: ClientFormat = ClientFormat::Toml;
}

#[cfg(test)]
mod tests;
