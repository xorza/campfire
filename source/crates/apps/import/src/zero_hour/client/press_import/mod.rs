use campfire_client_files::{Chord, Key, KeyModifiers, KeysFile, Press};

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::ini::command_map_ini::{
    CommandMapIni, GROUPS, GroupEvent, MetaEvent, OwnEvent, VIEWS, ViewEvent,
};
use crate::zero_hour::format::ini::mouse_ini::MouseIni;

/// The milliseconds of a second.
const MILLISECONDS: f32 = 1000.0;

/// The imported package's keys (12-client.md, Keys are the mode's data):
/// - each act of an event of `map`, its control groups', its saved views', its sets', its stop,
///   its scatter and its formation, the event's chord, and the modifiers of a right click that
///   force an attack and send a waypoint, those that begin the game's modes, none where the map
///   gives none (09-zero-hour.md, The import writes the original's key map; 09-zero-hour.md, The
///   import writes the keys of the new events);
/// - none for an avatar's casts and learning, its items and the shop, which the game lacks;
/// - the engine's own for its other acts, each with Shift where a chord written above or a key
///   of `panel`'s buttons takes it (09-zero-hour.md, The engine's acts the game lacks);
/// - and its press, `mouse`'s, which drags past its `DragTolerance` pixels and clicks within its
///   `DragToleranceMS`, its double click the engine's, as Zero Hour takes Windows'. The game's
///   pixels are taken as logical pixels.
///
/// An error for a row of `map` with a slot of no chord before one of a chord, or keys that give
/// one chord twice (09-zero-hour.md, A map the keys file cannot hold fails the import).
#[expect(
    clippy::cast_precision_loss,
    reason = "the pixels and the milliseconds `Mouse.ini` sets are far below 2²⁴, exact in f32"
)]
pub(crate) fn keys_file(
    mouse: &MouseIni,
    map: &CommandMapIni,
    panel: &[Key],
) -> Result<KeysFile, ZeroHourError> {
    let own = |event| map.chord(MetaEvent::Own(event)).into_iter().collect();
    let held = |event| {
        map.modifiers(MetaEvent::Own(event))
            .unwrap_or(KeyModifiers::NONE)
    };
    let group = |event| row(map, GROUPS.map(|slot| MetaEvent::Group(event, slot)));
    let view = |event| row(map, VIEWS.map(|slot| MetaEvent::View(event, slot)));
    let mut keys = KeysFile {
        cast: Vec::new(),
        learn: Vec::new(),
        items: Vec::new(),
        shop: Vec::new(),
        stop: own(OwnEvent::Stop),
        select_army: own(OwnEvent::SelectAll),
        select_aircraft: own(OwnEvent::SelectAllAircraft),
        select_matching: own(OwnEvent::SelectMatchingUnits),
        next_unit: own(OwnEvent::SelectNextUnit),
        previous_unit: own(OwnEvent::SelectPrevUnit),
        next_worker: own(OwnEvent::SelectNextWorker),
        previous_worker: own(OwnEvent::SelectPrevWorker),
        idle_worker: own(OwnEvent::SelectNextIdleWorker),
        select_hero: own(OwnEvent::SelectHero),
        view_base: own(OwnEvent::ViewCommandCenter),
        view_event: own(OwnEvent::ViewLastRadarEvent),
        scatter: own(OwnEvent::Scatter),
        formation: own(OwnEvent::CreateFormation),
        place_beacon: own(OwnEvent::PlaceBeacon),
        delete_beacon: own(OwnEvent::DeleteBeacon),
        chat_everyone: own(OwnEvent::ChatEveryone),
        chat_allies: own(OwnEvent::ChatAllies),
        diplomacy: own(OwnEvent::Diplomacy),
        force_attack: held(OwnEvent::BeginForceAttack),
        waypoints: held(OwnEvent::BeginWaypoints),
        group_make: group(GroupEvent::Create)?,
        group_select: group(GroupEvent::Select)?,
        group_add: group(GroupEvent::Add)?,
        group_view: group(GroupEvent::View)?,
        view_save: view(ViewEvent::Save)?,
        view_recall: view(ViewEvent::Recall)?,
        press: Press {
            drag_px: mouse.drag_tolerance as f32,
            click_s: mouse.drag_tolerance_ms as f32 / MILLISECONDS,
            ..Press::default()
        },
        ..KeysFile::default()
    };
    shift_taken(&mut keys, panel);
    match keys.repeated() {
        None => Ok(keys),
        Some(chord) => Err(ZeroHourError::RepeatedChord(chord)),
    }
}

/// The chords of `events`, one for each slot in turn, up to the first of no chord; an error for a
/// slot of no chord before one of a chord.
fn row(
    map: &CommandMapIni,
    events: impl IntoIterator<Item = MetaEvent>,
) -> Result<Vec<Chord>, ZeroHourError> {
    let mut chords = Vec::new();
    let mut missing = None;
    for event in events {
        match (map.chord(event), missing) {
            (Some(_), Some(missing)) => return Err(ZeroHourError::KeyRow(missing)),
            (Some(chord), None) => chords.push(chord),
            (None, _) => missing = missing.or(Some(event)),
        }
    }
    Ok(chords)
}

/// Gives Shift to each chord of `keys`' acts the import keeps the engine's for, as the game has no
/// event of them, that a chord of an act it writes or a key of `panel`'s buttons takes.
fn shift_taken(keys: &mut KeysFile, panel: &[Key]) {
    let KeysFile {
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
    } = keys;
    let written = [
        &*cast,
        &*learn,
        &*items,
        &*shop,
        &*stop,
        &*select_army,
        &*select_aircraft,
        &*select_matching,
        &*next_unit,
        &*previous_unit,
        &*next_worker,
        &*previous_worker,
        &*idle_worker,
        &*select_hero,
        &*view_base,
        &*view_event,
        &*scatter,
        &*formation,
        &*place_beacon,
        &*delete_beacon,
        &*chat_everyone,
        &*chat_allies,
        &*diplomacy,
        &*group_make,
        &*group_select,
        &*group_add,
        &*group_view,
        &*view_save,
        &*view_recall,
    ];
    let taken: Vec<Chord> = (written.into_iter().flatten().copied())
        .chain(panel.iter().map(|&key| Chord::plain(key)))
        .collect();
    let engine = [
        drop_build,
        perks,
        pause,
        slower,
        faster,
        save,
        load,
        report,
        vitals,
        scroll_left,
        scroll_right,
        scroll_up,
        scroll_down,
        zoom_in,
        zoom_out,
        turn_left,
        turn_right,
        reset_camera,
    ];
    for chords in engine {
        for chord in chords.iter_mut().filter(|chord| taken.contains(chord)) {
            chord.modifiers.shift = true;
        }
    }
}

#[cfg(test)]
mod tests;
