use std::ops::Range;

use bevy_ecs::query::{QueryState, ROQueryItem, With, Without};
use bevy_ecs::world::{World, WorldId};
use campfire_declarations::ById;
use campfire_script::{
    AnyKeptRows, Checked, ColumnRows, KeptRows, RowFill, ScriptList, ScriptValue, Unit, View,
    ViewColumn,
};
use campfire_sim::StableId;
use campfire_states::Replication;
use campfire_units::{Dead, Owner};
use campfire_values::{Team, UnitType};

use crate::enter_spec::EnterSpec;
use crate::rider_size::RiderSize;
use crate::riders::Riders;

/// The parts of a unit interaction adds to its row of the script view.
pub(crate) type RowReads = (
    Option<&'static Riders>,
    &'static UnitType,
    Option<&'static Owner>,
);

/// What interaction adds to the script view: each container's riders and the room it has left,
/// which its owner receives as it receives the riders (04-capabilities/interaction.md, A script
/// reads a container's riders); the entries and the riders' sizes, by which a container counts
/// the room a rider takes; and the room each player's network holds, which each of its
/// containers shares.
#[derive(Debug, Default)]
pub struct InteractionColumn {
    rows: KeptRows<InteractionRows>,
    specs: ById<UnitType, EnterSpec>,
    sizes: ById<UnitType, RiderSize>,
    /// The room the riders of each player's network take together, by player slot.
    networks: Vec<u64>,
    /// `networks` as the last read took them, which a read compares its own with.
    networks_before: Vec<u64>,
    /// The living containers, of the world the query was made for.
    containers: Option<(WorldId, Containers)>,
}

/// Each living container's owner, type and riders.
type Containers =
    QueryState<(&'static Owner, &'static UnitType, &'static Riders), (With<Riders>, Without<Dead>)>;

/// The rows of one read: each unit's, and the riders of them all, in the rows' order.
#[derive(Debug, Default, PartialEq, Eq)]
struct InteractionRows {
    rows: Vec<InteractionRow>,
    riders: Vec<StableId>,
}

/// A unit's row: the room its container has left, none for no container, and its riders' run of
/// the read's riders.
#[derive(Debug, Clone, PartialEq, Eq)]
struct InteractionRow {
    room: Option<u32>,
    riders: Range<u32>,
}

impl InteractionRows {
    fn push(&mut self, room: Option<u32>, riders: impl Iterator<Item = StableId>) {
        let start = u32::try_from(self.riders.len()).expect("a read's riders count in u32");
        self.riders.extend(riders);
        let end = u32::try_from(self.riders.len()).expect("a read's riders count in u32");
        self.rows.push(InteractionRow {
            room,
            riders: start..end,
        });
    }

    fn riders(&self, row: usize) -> &[StableId] {
        let Range { start, end } = self.rows[row].riders;
        &self.riders[start as usize..end as usize]
    }

    /// The row whose riders hold `rider`, none for a rider of no row: the rows' runs follow one
    /// another, so the run past the rider's place is the first whose end lies past it.
    fn row_of(&self, rider: StableId) -> Option<usize> {
        let at = u32::try_from(self.riders.iter().position(|&held| held == rider)?)
            .expect("a read's riders count in u32");
        Some(self.rows.partition_point(|row| row.riders.end <= at))
    }
}

impl ColumnRows for InteractionRows {
    fn clear(&mut self) {
        self.rows.clear();
        self.riders.clear();
    }

    fn push_from(&mut self, from: &Self, rows: Range<usize>) {
        self.rows.reserve(rows.len());
        for at in rows {
            self.push(from.rows[at].room, from.riders(at).iter().copied());
        }
    }

    fn len(&self) -> usize {
        self.rows.len()
    }
}

impl ViewColumn for InteractionColumn {
    fn kept(&self) -> &dyn AnyKeptRows {
        &self.rows
    }

    fn kept_mut(&mut self) -> &mut dyn AnyKeptRows {
        &mut self.rows
    }

    /// Takes the books and each network's room; every row fills again when a network's room
    /// changed, as a container's room is its network's, which its own parts do not show.
    fn begin(&mut self, world: &World) -> bool {
        self.specs = world.resource::<ById<UnitType, EnterSpec>>().clone();
        self.sizes = world.resource::<ById<UnitType, RiderSize>>().clone();
        std::mem::swap(&mut self.networks, &mut self.networks_before);
        let networks = &mut self.networks;
        networks.clear();
        if self
            .containers
            .as_ref()
            .is_none_or(|(id, _)| *id != world.id())
        {
            self.containers = world.try_query_filtered().map(|query| (world.id(), query));
        }
        if let Some((_, containers)) = &mut self.containers {
            for (owner, &unit_type, riders) in containers.iter(world) {
                if !self.specs.get(unit_type).is_some_and(|spec| spec.network) {
                    continue;
                }
                let at = owner.player_slot().index();
                if networks.len() <= at {
                    networks.resize(at + 1, 0);
                }
                networks[at] += riders.room();
            }
        }
        self.networks != self.networks_before
    }

    /// None: it reads no team's sight.
    fn hides(&self, _: usize, _: Team) -> bool {
        false
    }
}

impl InteractionColumn {
    /// `unit.passengers`: the stable ids of `unit`'s riders, in the order they entered; none for
    /// no container, or in a view with no interaction.
    pub(crate) fn passengers(unit: &Unit) -> Checked<ScriptList> {
        let row = unit.admit(Riders::KIND)?;
        let riders = unit.view().column(|column: &Self| {
            let rows = column.rows.now();
            (rows.riders(row).iter())
                // An id's bits as an int, as `unit.id` gives them.
                .map(|&id| ScriptValue::of(u64::from(id).cast_signed()))
                .collect()
        });
        Ok(riders.unwrap_or_default())
    }

    /// `ctx.container_of(id)`: the container the unit `id` rides in, as its row's riders hold it;
    /// `()` for a unit that rides nothing, in a view with no interaction, or a container whose
    /// riders the viewer does not receive.
    pub(crate) fn container_of(view: &View, rider: StableId) -> ScriptValue {
        let row = view
            .column(|column: &Self| column.rows.now().row_of(rider))
            .flatten();
        let admitted = row.filter(|&row| view.admit_row(row, Riders::KIND).is_ok());
        let container = admitted.map(|row| view.read_row(row, |row| row.id));
        view.unit_value(container)
    }

    /// `unit.is_garrison`: whether `unit`'s entry gives it its riders' side; false for no container,
    /// or in a view with no interaction.
    pub(crate) fn is_garrison(unit: &Unit) -> Checked<bool> {
        let unit_type = unit.read(|row| row.unit_type)?;
        let garrison = unit
            .view()
            .column(|column: &Self| column.specs.get(unit_type).is_some_and(|spec| spec.capture));
        Ok(garrison.unwrap_or(false))
    }

    /// `unit.room`: the room `unit`'s container has left, `()` for no container, or in a view
    /// with no interaction.
    pub(crate) fn room(unit: &Unit) -> Checked<ScriptValue> {
        let row = unit.admit(Riders::KIND)?;
        let room = unit
            .view()
            .column(|column: &Self| column.rows.now().rows[row].room);
        Ok(room
            .flatten()
            .map_or(ScriptValue::UNIT, |room| ScriptValue::of(i64::from(room))))
    }

    /// `unit.room_of(rider)`: the room `rider` takes of `unit`'s container, as its entry counts
    /// it, `()` when `unit` is no container or `rider` rides nothing.
    pub(crate) fn room_of(unit: &Unit, rider: &Unit) -> Checked<ScriptValue> {
        let container = unit.read(|row| row.unit_type)?;
        let rides = rider.read(|row| row.unit_type)?;
        let room = unit.view().column(|column: &Self| {
            let spec = column.specs.get(container)?;
            let size = column.sizes.get(rides)?;
            Some(spec.counts.room_of(size.get()))
        });
        Ok(room
            .flatten()
            .map_or(ScriptValue::UNIT, |room| ScriptValue::of(i64::from(room))))
    }

    /// Fills a row of the script view with the unit's riders and the room its container has
    /// left, its network's for a network's container.
    pub(super) fn fill_row(
        (riders, &unit_type, owner): ROQueryItem<'_, '_, RowReads>,
        fill: &mut RowFill<'_, Self>,
    ) {
        let column = &mut *fill.column;
        let room = riders.and_then(|riders| column.left(riders, unit_type, owner));
        let ids = riders
            .into_iter()
            .flat_map(Riders::iter)
            .map(|rider| rider.id);
        column.rows.now_mut().push(room, ids);
    }

    /// The room a container of `unit_type` that holds `riders` and `owner`'s player holds has
    /// left, as its entry counts it; none for a type of no entry.
    fn left(&self, riders: &Riders, unit_type: UnitType, owner: Option<&Owner>) -> Option<u32> {
        let spec = self.specs.get(unit_type)?;
        let network = || {
            let at = owner?.player_slot().index();
            Some(self.networks.get(at).copied().unwrap_or(0))
        };
        let left = u64::from(spec.capacity).saturating_sub(riders.held(spec, network));
        Some(u32::try_from(left).expect("a room left is below its capacity"))
    }
}

#[cfg(test)]
mod tests {
    use campfire_common::{PlayerSlot, StableNumber};
    use campfire_declarations::ByIdBuilder;
    use campfire_values::{ActionId, ModifierId};

    use crate::enter_spec::RiderChange;
    use crate::riders::Rider;

    use super::*;

    #[test]
    fn a_containers_room_left_is_its_own_riders_its_networks_or_its_whole_capacity() {
        // A bunker of 5 holding 2 of room 1 and 2, a tunnel of 10 whose player 1's network holds
        // 4, and a bike of 1 whose rider changes it, which holds 1.
        let ids = |at: u16| UnitType::new(at);
        let (bunker, tunnel, bike, soldier) = (ids(0), ids(1), ids(2), ids(3));
        let spec = |capacity| EnterSpec::builder(ActionId::new(0), capacity);
        let change = RiderChange {
            unit_type: soldier,
            modifier: ModifierId::new(0),
        };
        let mut specs = ByIdBuilder::default();
        specs.set(bunker, spec(5).build());
        specs.set(tunnel, spec(10).network(true).build());
        specs.set(bike, spec(1).changes(Box::new([change])).build());
        let column = InteractionColumn {
            specs: specs.build(),
            networks: vec![0, 4],
            ..InteractionColumn::default()
        };
        let rider = |id: u64, room| Rider {
            id: StableId::from(StableNumber::new(id)),
            room,
            leaves: false,
            point: None,
        };
        let two = Riders::unchecked([rider(7, 1), rider(8, 2)], None);
        let one = Riders::unchecked([rider(9, 1)], None);
        let none = Riders::default();
        let player = |slot| Owner::new(PlayerSlot::new(slot));
        // 5 - 3 = 2; whoever holds it, the bunker counts its own riders.
        assert_eq!(column.left(&two, bunker, Some(&player(1))), Some(2));
        assert_eq!(column.left(&none, bunker, None), Some(5));
        // Player 1's tunnel holds its network's 4 whatever it holds itself: 10 - 4 = 6; player
        // 0's network holds none, 10; and a tunnel no player holds counts its own, 10 - 3 = 7.
        assert_eq!(column.left(&none, tunnel, Some(&player(1))), Some(6));
        assert_eq!(column.left(&two, tunnel, Some(&player(0))), Some(10));
        assert_eq!(column.left(&two, tunnel, None), Some(7));
        // The bike takes a rider of a change in place of the one inside: its whole 1.
        assert_eq!(column.left(&one, bike, Some(&player(0))), Some(1));
        // A type of no entry has no room.
        assert_eq!(column.left(&none, soldier, None), None);
    }

    #[test]
    fn the_rows_keep_their_riders_as_they_join_and_are_kept() {
        // The rows hold riders 4 and 9, none of a container with room 3, none of no container,
        // and 1: runs 0..2, 2..2, 2..2 and 2..3.
        let ids = |ids: &[u64]| {
            (ids.iter())
                .map(|&id| StableId::from(StableNumber::new(id)))
                .collect::<Vec<_>>()
        };
        let mut read = InteractionRows::default();
        for (room, riders) in [
            (Some(0), ids(&[4, 9])),
            (Some(3), ids(&[])),
            (None, ids(&[])),
            (Some(1), ids(&[1])),
        ] {
            read.push(room, riders.into_iter());
        }
        let runs: Vec<Range<u32>> = read.rows.iter().map(|row| row.riders.clone()).collect();
        assert_eq!(runs, [0..2, 2..2, 2..2, 2..3]);
        assert_eq!(read.riders(0), ids(&[4, 9]));
        // Rider 9 rides the first row's container, 1 the fourth's, and 5 none.
        let [nine, one, five] = [9, 1, 5].map(|id| StableId::from(StableNumber::new(id)));
        assert_eq!(
            [nine, one, five].map(|rider| read.row_of(rider)),
            [Some(0), Some(3), None]
        );
        // Kept whole, the next read holds the same; kept from its third row on, its riders' run
        // is 0..1.
        let mut next = InteractionRows::default();
        next.push_from(&read, 0..4);
        assert_eq!(next, read);
        next.clear();
        next.push_from(&read, 2..4);
        assert_eq!(next.len(), 2);
        assert_eq!(next.rows[1].riders, 0..1);
        assert_eq!(next.rows[1].room, Some(1));
        assert_eq!(next.riders(1), ids(&[1]));
    }
}
