use bevy_ecs::query::{Has, ROQueryItem};
use bevy_ecs::world::World;
use campfire_orders::{Guard, Hunt, WanderAbout};
use campfire_production::{Activity, ActivityParts, ActivityQuery};
use campfire_script::{AnyKeptRows, Checked, KeptRows, RowFill, Unit, View, ViewColumn};
use campfire_units::Dead;
use campfire_values::Team;

/// The parts of a unit that tell whether it stands idle: those its activity reads, and the
/// standing orders, a guard, a hunt and a wander; a dead one does not.
pub(crate) type RowReads = (
    ActivityQuery,
    Option<&'static Guard>,
    Option<&'static Hunt>,
    Option<&'static WanderAbout>,
    Has<Dead>,
);

/// Whether each unit of the script view stands idle, which a bot's and the mode's `ctx.is_idle`
/// read: no activity, as the probe and the console class one, and no standing order
/// (03-game-scripting.md, A unit of a standing order is not idle).
#[derive(Debug, Default)]
pub(crate) struct BotColumn {
    rows: KeptRows<Vec<bool>>,
}

impl ViewColumn for BotColumn {
    fn kept(&self) -> &dyn AnyKeptRows {
        &self.rows
    }

    fn kept_mut(&mut self) -> &mut dyn AnyKeptRows {
        &mut self.rows
    }

    fn begin(&mut self, _: &World) -> bool {
        false
    }

    /// None: it reads no team's sight.
    fn hides(&self, _: usize, _: Team) -> bool {
        false
    }
}

impl BotColumn {
    /// Fills the row of a unit: whether it stands idle.
    pub(super) fn fill_row(
        (parts, guard, hunt, wander, dead): ROQueryItem<'_, '_, RowReads>,
        fill: &mut RowFill<'_, Self>,
    ) {
        let ordered = guard.is_some_and(|guard| guard.post().is_some())
            || hunt.is_some_and(|hunt| hunt.seeking().is_some())
            || wander.is_some();
        let idle = ActivityParts::from(parts).activity() == Activity::Idle;
        fill.column.rows.now_mut().push(idle && !ordered && !dead);
    }

    /// Whether `unit` stood idle as the view read the units; one the view does not hold fails.
    pub(super) fn idle(view: &View, unit: &Unit) -> Checked<bool> {
        unit.read(|_| ())?;
        let row = view.row_index(unit.id);
        Ok(row.is_some_and(|row| {
            view.column(|column: &Self| column.rows.now()[row])
                .expect("the bots' module adds its column")
        }))
    }
}
