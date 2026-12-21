use std::slice;

use bevy::app::{App, Plugin, Update};
use bevy::ecs::message::MessageWriter;
use bevy::ecs::query::Allow;
use bevy::ecs::schedule::{IntoScheduleConfigs, SystemSet};
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input::mouse::MouseButton;
use bevy::state::state::State;
use campfire_actions::{ActionBook, ActionSlots, SlotKindBook, SlotKinds, UseGroup};
use campfire_capabilities::{Directive, Order};
use campfire_orders::OrdersDirective;
use campfire_session::PendingOrders;
use campfire_sim::{EntityIndex, StableId, Unpredicted};
use campfire_values::{Relation, Team, UnitTags};

use crate::input_map::{Act, ChordRow, ClickKind, InputMap};
use crate::input_mode::InputMode;
use crate::orders::cast_takes::CastTakes;
use crate::own_player::OwnPlayer;
use crate::pointer::Pointer;
use crate::right_click::{ClickAt, ClickSystems, RightClick};
use crate::selection::{Selection, SelectionSystems, SelectionVoice};
use crate::view::float_num;

pub(crate) mod cast_takes;

/// Turns the player's clicks and keys into orders: reads each right click on the ground, which the
/// click modules of the mode's capabilities look at first, and orders what no module took, the
/// selection, as one group order, to attack an enemy under the cursor, and anywhere else but the
/// UI to walk there, or by a click with a modifier held, before any module, to force an attack or
/// send a waypoint; the stop chord stops it (02-engine-core.md, A selection of the player's own
/// units), the scatter's and the formation's chords scatter it and make or break its formation,
/// and the beacon's delete chord removes its beacons; while the player places a build, the right
/// click is the preview's. The key map's cast chords cast the avatar's abilities, the slots of the
/// kinds whose ranks the player learns, in order, as the item chords find the inventory's slots by
/// its kind and cast their actions. A chord aims as its slot's action takes: at the unit under the
/// cursor, at the ground point under it, or at nothing.
#[derive(Debug)]
pub(crate) struct OrdersPlugin;

/// The systems that turn clicks and keys into orders, which the build preview reads the clicks
/// after.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct OrderSystems;

/// A unit's slots, and the slot kind of its inventory's, if it carries one.
type Casters<'w, 's> =
    Query<'w, 's, (&'static ActionSlots, Option<&'static UseGroup>), Allow<Unpredicted>>;

impl Plugin for OrdersPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RightClick>();
        app.configure_sets(
            Update,
            (
                ClickSystems::Read,
                ClickSystems::Modified,
                ClickSystems::Gather,
                ClickSystems::Repair,
                ClickSystems::Use,
                ClickSystems::Rally,
                ClickSystems::Walk,
            )
                .chain()
                .in_set(OrderSystems),
        );
        app.configure_sets(Update, OrderSystems.after(SelectionSystems));
        app.add_systems(
            Update,
            (
                Self::read_click.in_set(ClickSystems::Read),
                Self::modified.in_set(ClickSystems::Modified),
                Self::walk.in_set(ClickSystems::Walk),
                Self::cast.run_if(Self::cast_pressed).in_set(OrderSystems),
                Self::stop
                    .run_if(InputMap::on(&[Act::Stop]))
                    .in_set(OrderSystems),
                Self::scatter
                    .run_if(InputMap::on(&[Act::Scatter]))
                    .in_set(OrderSystems),
                Self::formation
                    .run_if(InputMap::on(&[Act::Formation]))
                    .in_set(OrderSystems),
                Self::delete_beacon
                    .run_if(InputMap::on(&[Act::DeleteBeacon]))
                    .in_set(OrderSystems),
            ),
        );
    }
}

impl OrdersPlugin {
    /// Reads this frame's right click on the ground, in the select mode, off the UI: none else.
    fn read_click(
        pointer: Pointer<'_, '_>,
        selection: Res<'_, Selection>,
        (buttons, mode): (Res<'_, ButtonInput<MouseButton>>, Res<'_, State<InputMode>>),
        mut click: ResMut<'_, RightClick>,
    ) {
        let clicked = buttons.just_pressed(MouseButton::Right)
            && *mode.get() == InputMode::Select
            && !pointer.is_over_ui();
        let at = clicked
            .then(|| pointer.ground())
            .flatten()
            .map(|point| ClickAt {
                under: pointer.unit_under(selection.get()),
                point,
            });
        click.set(at);
    }

    /// Orders the selection by the click no module took: to attack the enemy or the attackable
    /// neutral unit under the cursor, or to walk to the ground point.
    fn walk(
        own: OwnPlayer<'_, '_>,
        (index, tags): (Res<'_, EntityIndex>, Query<'_, '_, &UnitTags>),
        selection: Res<'_, Selection>,
        mut click: ResMut<'_, RightClick>,
        mut orders: ResMut<'_, PendingOrders>,
        mut voices: MessageWriter<'_, SelectionVoice>,
    ) {
        let Some(at) = click.get() else {
            return;
        };
        click.take();
        let relation = |team| own.relation_to(team);
        let attackable = |unit| {
            let tags = index.get(unit).and_then(|unit| tags.get(unit).ok());
            tags.is_some_and(|tags| tags.properties.is_attackable())
        };
        let directive = Self::click_directive(at, relation, attackable);
        let voice = match directive {
            Some(Directive::Orders(
                OrdersDirective::Attack { .. } | OrdersDirective::ForceAttack { .. },
            )) => SelectionVoice::Attack,
            _ => SelectionVoice::Move,
        };
        if let Some(order) = directive.and_then(|directive| selection.order(directive)) {
            orders.push(order);
            voices.write(voice);
        }
    }

    /// Orders the selection by a click with a modifier held, which it takes: to force an attack
    /// at the unit under the cursor, or else at the ground point, or to send a waypoint there
    /// (02-engine-core.md, Two held modifiers change a click's order).
    fn modified(
        (keys, input): (Res<'_, ButtonInput<KeyCode>>, Res<'_, InputMap>),
        selection: Res<'_, Selection>,
        mut click: ResMut<'_, RightClick>,
        mut orders: ResMut<'_, PendingOrders>,
        mut voices: MessageWriter<'_, SelectionVoice>,
    ) {
        let Some(at) = click.get() else {
            return;
        };
        let kind = input.click_kind(&keys);
        if kind == ClickKind::Plain {
            return;
        }
        click.take();
        let Some((directive, voice)) = Self::modified_directive(at, kind) else {
            return;
        };
        if let Some(order) = selection.order(directive) {
            orders.push(order);
            voices.write(voice);
        }
    }

    /// What a click at `at` of `kind`, not a plain one, orders, and the voice that answers it;
    /// none far off any map.
    fn modified_directive(at: ClickAt, kind: ClickKind) -> Option<(Directive, SelectionVoice)> {
        let to = float_num::ground_point(at.point)?;
        Some(match (kind, at.under) {
            (ClickKind::ForceAttack, Some(unit)) => (
                OrdersDirective::ForceAttack { target: unit.id }.into(),
                SelectionVoice::Attack,
            ),
            (ClickKind::ForceAttack, None) => (
                OrdersDirective::AttackGround { at: to }.into(),
                SelectionVoice::Attack,
            ),
            (ClickKind::Waypoint, _) => (
                OrdersDirective::Waypoint { to }.into(),
                SelectionVoice::Move,
            ),
            (ClickKind::Plain, _) => unreachable!("a plain click is the click modules'"),
        })
    }

    fn scatter(selection: Res<'_, Selection>, mut orders: ResMut<'_, PendingOrders>) {
        if let Some(order) = selection.order(OrdersDirective::Scatter) {
            orders.push(order);
        }
    }

    fn formation(selection: Res<'_, Selection>, mut orders: ResMut<'_, PendingOrders>) {
        if let Some(order) = selection.order(OrdersDirective::Formation) {
            orders.push(order);
        }
    }

    /// Removes the selection's beacons, its player's, as Zero Hour's `MSG_REMOVE_BEACON` takes
    /// those of the selection (04-capabilities/control.md, Beacons).
    fn delete_beacon(selection: Res<'_, Selection>, mut orders: ResMut<'_, PendingOrders>) {
        if let Some(order) = selection.order(OrdersDirective::RemoveBeacon) {
            orders.push(order);
        }
    }

    fn cast(
        (keys, input): (Res<'_, ButtonInput<KeyCode>>, Res<'_, InputMap>),
        pointer: Pointer<'_, '_>,
        own: OwnPlayer<'_, '_>,
        (book, kinds, avatars): (Res<'_, ActionBook>, Res<'_, SlotKindBook>, Casters<'_, '_>),
        mut orders: ResMut<'_, PendingOrders>,
    ) {
        let Some(avatar) = own.avatar() else {
            return;
        };
        let Ok((slots, group)) = avatars.get(avatar.entity) else {
            return;
        };
        let ground = pointer.ground();
        let under = pointer
            .unit_under(slice::from_ref(&avatar.id))
            .map(|unit| unit.id);
        let point = ground.and_then(float_num::position);
        let row = |row| Self::abilities(slots, &kinds.0).zip(input.row(row));
        let abilities = row(ChordRow::Cast);
        // An item chord past the inventory's slots casts nothing.
        let inventory = group.and_then(|group| {
            let kind = group.kind();
            let count = slots.iter().filter(|held| held.kind == kind).count();
            Some((slots.first_of(kind)?, count))
        });
        let items = inventory.into_iter().flat_map(|(first, count)| {
            let chords = input.row(ChordRow::Items);
            (first..).zip(&chords[..count.min(chords.len())])
        });
        for (slot, &chord) in abilities.chain(items) {
            if !InputMap::chord_pressed(chord, &keys) {
                continue;
            }
            let action = slots.slot(slot).and_then(|held| held.action);
            let aim = action
                .and_then(|action| book.get(action))
                .map(|action| &action.aim);
            let target = CastTakes::of(aim).target(under, point);
            orders.push(Order::one(
                avatar.id,
                OrdersDirective::Slot { slot, target },
            ));
        }
    }

    fn stop(selection: Res<'_, Selection>, mut orders: ResMut<'_, PendingOrders>) {
        if let Some(order) = selection.order(OrdersDirective::Stop) {
            orders.push(order);
        }
    }

    /// What a click at `at` orders a selection of a player whose side regards a team as
    /// `relation` says: an attack on the unit under the cursor when its team is hostile, a forced
    /// one, as no weapon selects a neutral unit, when its team is neutral and `attackable` says so
    /// of it, else a walk to the point; none far off any map (04-capabilities/control.md, A click
    /// may attack a neutral unit).
    fn click_directive(
        at: ClickAt,
        relation: impl Fn(Team) -> Option<Relation>,
        attackable: impl Fn(StableId) -> bool,
    ) -> Option<Directive> {
        let regarded = at
            .under
            .and_then(|unit| Some((unit.id, relation(unit.team)?)));
        let directive = match regarded {
            Some((target, Relation::Hostile)) => OrdersDirective::Attack { target },
            Some((target, Relation::Neutral)) if attackable(target) => {
                OrdersDirective::ForceAttack { target }
            }
            _ => OrdersDirective::Move {
                to: float_num::ground_point(at.point)?,
            },
        };
        Some(directive.into())
    }

    /// The slots of `slots` that hold abilities, of the kinds of `kinds` whose ranks the player
    /// learns, in their order.
    pub(crate) fn abilities<'a>(
        slots: &'a ActionSlots,
        kinds: &'a SlotKinds,
    ) -> impl Iterator<Item = u8> + 'a {
        let learned = slots
            .indexed()
            .filter(|(_, held)| kinds.first_rank(held.kind).is_none());
        learned.map(|(slot, _)| slot)
    }

    /// Whether a chord of a cast or an item went down this frame.
    fn cast_pressed(keys: Res<'_, ButtonInput<KeyCode>>, input: Res<'_, InputMap>) -> bool {
        [ChordRow::Cast, ChordRow::Items]
            .into_iter()
            .flat_map(|row| input.row(row))
            .any(|&chord| InputMap::chord_pressed(chord, &keys))
    }
}

#[cfg(test)]
mod tests;
