use core::time::Duration;

use bevy::app::{App, Plugin, Update};
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity_disabling::Disabled;
use bevy::ecs::message::MessageWriter;
use bevy::ecs::query::{Allow, Has};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::math::Vec2;
use bevy::time::{Real, Time};
use campfire_client_files::Press;
use campfire_production::Sold;
use campfire_sim::{EntityIndex, Position, StableId, Unpredicted};
use campfire_units::{Dead, Destination, Owner};

use crate::input_map::{ChordRow, InputMap};
use crate::own_player::OwnPlayer;
use crate::selection::{Selection, SelectionSystems, SelectionVoice};
use crate::view::camera_rig::CameraRig;
use crate::view::float_num::FloatNum;

/// The player's control groups, which the keys file's rows of groups make, select, add and
/// look at, one group for each slot (selection-and-camera.md, Groups and saved views are the
/// client's).
#[derive(Debug)]
pub(crate) struct ControlGroupsPlugin;

/// The units of each control group, the client's alone, by stable id, each unit in one group at
/// most (selection-and-camera.md, A unit is in one group), and the scratch of a group's units a
/// key chooses.
#[derive(Resource, Debug, Default)]
struct ControlGroups {
    units: Vec<Grouped>,
    chosen: Vec<StableId>,
}

/// A unit of a group, and the group's slot in the rows of groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Grouped {
    unit: StableId,
    group: usize,
}

/// The last select or add of a group, which the same group's again within the double click time
/// doubles.
#[derive(Resource, Debug, Default)]
struct GroupTaps(Option<GroupTap>);

/// A select or an add of a group: its slot, and the app's time at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GroupTap {
    group: usize,
    at: Duration,
}

/// A key of a group that went down: what it does, its group's slot, and whether it is a select or
/// an add that doubles the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GroupPress {
    key: GroupKey,
    group: usize,
    doubled: bool,
}

/// What a group's key does, its row's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GroupKey {
    Make,
    Choose(Choice),
    View,
}

/// How a group's key chooses its units: in place of the selection, or added to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    Select,
    Add,
}

/// A unit of a group that is still the player's own, living and not sold: whether it rides
/// another, whether it walks, and its ground point.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Member {
    rides: bool,
    walks: bool,
    at: Vec2,
}

/// What a key of a group asks: whether the selection changed and answers with its voice, and the
/// point the camera looks at, if it moves.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct GroupAnswer {
    changed: bool,
    voice: bool,
    look_at: Option<Vec2>,
}

/// Each unit's part a group's key reads: its player, whether it is sold, dead or out of the
/// world, as a rider is, whether it walks, and its place.
type MemberParts<'w, 's> = Query<
    'w,
    's,
    (
        &'static Owner,
        (Has<Sold>, Has<Dead>, Has<Disabled>),
        Has<Destination>,
        &'static Position,
    ),
    (Allow<Unpredicted>, Allow<Disabled>),
>;

impl Plugin for ControlGroupsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ControlGroups>();
        app.init_resource::<GroupTaps>();
        app.add_systems(Update, Self::press_keys.in_set(SelectionSystems));
    }
}

impl ControlGroupsPlugin {
    /// Does what each key of a group that went down this frame asks, in the rows' order.
    fn press_keys(
        (input, keys, time): (
            Res<'_, InputMap>,
            Res<'_, ButtonInput<KeyCode>>,
            Res<'_, Time<Real>>,
        ),
        (own, index, parts): (OwnPlayer<'_, '_>, Res<'_, EntityIndex>, MemberParts<'_, '_>),
        (mut groups, mut taps): (ResMut<'_, ControlGroups>, ResMut<'_, GroupTaps>),
        (mut selection, mut voices): (ResMut<'_, Selection>, MessageWriter<'_, SelectionVoice>),
        mut rig: ResMut<'_, CameraRig>,
    ) {
        let rows = [
            (ChordRow::GroupMake, GroupKey::Make),
            (ChordRow::GroupSelect, GroupKey::Choose(Choice::Select)),
            (ChordRow::GroupAdd, GroupKey::Choose(Choice::Add)),
            (ChordRow::GroupView, GroupKey::View),
        ];
        let player_slot = own.player_slot();
        let member = |unit: StableId| {
            let (owner, (sold, dead, rides), walks, position) = parts.get(index.get(unit)?).ok()?;
            let own = Some(owner.player_slot()) == player_slot && !sold && !dead;
            let at = position.get();
            own.then(|| Member {
                rides,
                walks,
                at: Vec2::new(at.x.float(), at.z.float()),
            })
        };
        for (row, key) in rows {
            for (group, &chord) in input.row(row).iter().enumerate() {
                if !InputMap::chord_pressed(chord, &keys) {
                    continue;
                }
                let tap = GroupTap {
                    group,
                    at: time.elapsed(),
                };
                let press = GroupPress {
                    key,
                    group,
                    doubled: matches!(key, GroupKey::Choose(_)) && taps.tap(tap, input.press()),
                };
                let chosen = selection.bypass_change_detection();
                let answer = groups.press(press, chosen, member);
                if answer.changed {
                    selection.set_changed();
                }
                if answer.voice {
                    voices.write(SelectionVoice::Select);
                }
                if let Some(point) = answer.look_at {
                    rig.look_at(point);
                }
            }
        }
    }
}

impl ControlGroups {
    /// Does what `press` asks of `selection` and of the units `member` says are still the
    /// player's (selection-and-camera.md, A select replaces, an add adds, a view looks). A unit
    /// no longer the player's leaves its group first; a rider stays, but no key selects it or
    /// looks at it.
    fn press(
        &mut self,
        press: GroupPress,
        selection: &mut Selection,
        member: impl Fn(StableId) -> Option<Member>,
    ) -> GroupAnswer {
        let GroupPress {
            key,
            group,
            doubled,
        } = press;
        self.units.retain(|grouped| member(grouped.unit).is_some());
        if key == GroupKey::Make {
            self.make(group, selection.get());
            return GroupAnswer::default();
        }
        let members = &mut self.chosen;
        members.clear();
        members.extend(
            Self::in_group(&self.units, group)
                .filter(|&unit| member(unit).is_some_and(|member| !member.rides)),
        );
        // A group's camera looks at its newest unit (selection-and-camera.md, A group centers on
        // its newest unit).
        let look_at = members
            .last()
            .and_then(|&unit| member(unit))
            .map(|newest| newest.at);
        let GroupKey::Choose(choice) = key else {
            return GroupAnswer {
                look_at,
                ..GroupAnswer::default()
            };
        };
        let held = selection.get();
        let look_at = look_at.filter(|_| doubled);
        if doubled && members.iter().all(|unit| held.binary_search(unit).is_ok()) {
            return GroupAnswer {
                look_at,
                ..GroupAnswer::default()
            };
        }
        // An add drops a selection of a unit that does not walk, or all of it for a group whose
        // first unit does not, as Zero Hour drops a structure.
        let still = |unit: Option<&StableId>| {
            unit.and_then(|&unit| member(unit))
                .is_some_and(|member| !member.walks)
        };
        let changed = match choice {
            Choice::Add if !still(held.first()) && !still(members.first()) => {
                selection.add(members, |_| None)
            }
            Choice::Select | Choice::Add => selection.pick(members, |_| None),
        };
        GroupAnswer {
            changed,
            voice: changed && choice == Choice::Select,
            look_at,
        }
    }

    /// Makes `group` of `units`, in stable id order, each taken out of any other group; none
    /// empties it.
    fn make(&mut self, group: usize, units: &[StableId]) {
        debug_assert!(units.is_sorted(), "a selection is in stable id order");
        self.units.retain(|grouped| {
            grouped.group != group && units.binary_search(&grouped.unit).is_err()
        });
        self.units
            .extend(units.iter().map(|&unit| Grouped { unit, group }));
        self.units.sort_unstable_by_key(|grouped| grouped.unit);
    }

    /// The units of `group` of `units`, in stable id order.
    fn in_group(units: &[Grouped], group: usize) -> impl Iterator<Item = StableId> + '_ {
        units
            .iter()
            .filter(move |grouped| grouped.group == group)
            .map(|grouped| grouped.unit)
    }
}

impl GroupTaps {
    /// Notes `tap`; whether it doubles the last, of the same group within `rule`'s double click
    /// time before it.
    fn tap(&mut self, tap: GroupTap, rule: Press) -> bool {
        let doubles = self.0.is_some_and(|last| {
            last.group == tap.group && rule.doubles((tap.at - last.at).as_secs_f64())
        });
        self.0 = Some(tap);
        doubles
    }
}

#[cfg(test)]
mod tests;
