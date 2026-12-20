use std::ops::Range;

use bevy_ecs::query::{Has, QueryState, ROQueryItem};
use bevy_ecs::world::World;
use campfire_actions::Targets;
use campfire_common::{PlayerSlot, Ticks};
use campfire_declarations::ById;
use campfire_players::Player;
use campfire_script::{
    AnyKeptRows, CapabilityRefusal, Checked, ColumnRows, KeptRows, RowFill, RunMove, ScriptList,
    ScriptValue, ScriptWindow, Unit, View, ViewColumn,
};
use campfire_units::{BodyUnit, Dead, Life, UnitLife};
use campfire_values::{Team, UnitTags, UnitType};
use campfire_visibility::DataKind;

use crate::combat_book::CombatBook;
use crate::error::CombatRefusal;
use crate::last_damage::LastDamage;
use crate::on_death::OnDeath;
use crate::player_attackers::PlayerAttackers;
use crate::recent_attack::RecentAttack;
use crate::recent_attackers::RecentAttackers;

/// The parts of a unit combat reads into its row: whether it is dead, whether it is a body unit,
/// its life and tags, and who struck it recently.
pub(crate) type RowReads = (
    Has<Dead>,
    Has<BodyUnit>,
    Option<&'static Life>,
    Option<&'static UnitTags>,
    Option<&'static RecentAttackers>,
);

/// What combat adds to the script view: what each unit type does at its death, the types' lives,
/// and the recent attacks on each unit, a run for each row, in one buffer.
#[derive(Debug, Default)]
pub struct CombatColumn {
    rows: KeptRows<CombatRows>,
    /// The types' book of deaths, which each read shares.
    deaths: Option<ById<UnitType, OnDeath>>,
    /// How long the mode remembers a strike, the longest window a script may ask of.
    attackers_kept: Option<Ticks>,
    /// The types' book of lives, which each read shares, so a client that does not hold a unit's
    /// life knows its body has one.
    lives: Option<ById<UnitType, Life>>,
    /// Who attacked each player, as each read begins, through one query of the players.
    players: Option<QueryState<(&'static Player, &'static PlayerAttackers)>>,
    attacked: Vec<Attacked>,
}

/// A player whose units took damage of another player's side, `by`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Attacked {
    player: PlayerSlot,
    by: PlayerSlot,
}

/// The rows of one read of the combat column: each row's recent attacks, a run in one buffer, and
/// who dealt its last damage.
#[derive(Debug, Default, PartialEq, Eq)]
struct CombatRows {
    attacks: Vec<RecentAttack>,
    /// Where each row's run starts.
    starts: Vec<u32>,
    last: Vec<LastDamage>,
}

impl ViewColumn for CombatColumn {
    fn kept(&self) -> &dyn AnyKeptRows {
        &self.rows
    }

    fn kept_mut(&mut self) -> &mut dyn AnyKeptRows {
        &mut self.rows
    }

    fn begin(&mut self, world: &World) -> bool {
        self.deaths = world.get_resource::<ById<UnitType, OnDeath>>().cloned();
        let book = world.get_resource::<CombatBook>();
        self.attackers_kept = book.and_then(|book| book.attackers_kept);
        self.lives = world.get_resource::<ById<UnitType, Life>>().cloned();
        let players = self.players.get_or_insert_with(|| {
            QueryState::try_new(world).expect("the install registers every declared component")
        });
        players.update_archetypes(world);
        self.attacked.clear();
        for (player, attackers) in players.iter_manual(world) {
            let player_slot = player.player_slot();
            let attacked = attackers.iter().map(|by| Attacked {
                player: player_slot,
                by,
            });
            self.attacked.extend(attacked);
        }
        self.attacked.sort_unstable();
        false
    }

    /// None: it reads no team's sight.
    fn hides(&self, _: usize, _: Team) -> bool {
        false
    }
}

impl ColumnRows for CombatRows {
    fn clear(&mut self) {
        self.attacks.clear();
        self.starts.clear();
        self.last.clear();
    }

    fn push_from(&mut self, from: &Self, rows: Range<usize>) {
        let first = from.starts[rows.start];
        let end = from.end(rows.end - 1);
        let moved = RunMove::new(first, self.attacks.len());
        let starts = from.starts[rows.clone()].iter();
        self.starts.extend(starts.map(|&start| moved.at(start)));
        self.last.extend_from_slice(&from.last[rows]);
        self.attacks
            .extend_from_slice(&from.attacks[first as usize..end as usize]);
    }

    fn len(&self) -> usize {
        self.starts.len()
    }
}

impl CombatRows {
    fn push(&mut self, recent: Option<&RecentAttackers>) {
        self.starts
            .push(u32::try_from(self.attacks.len()).expect("attacks fit u32"));
        self.attacks
            .extend(recent.into_iter().flat_map(RecentAttackers::iter));
        let last = recent.map(RecentAttackers::last);
        self.last.push(last.unwrap_or_default());
    }

    /// The recent attacks on the unit in row `row`.
    fn run(&self, row: usize) -> &[RecentAttack] {
        &self.attacks[self.starts[row] as usize..self.end(row) as usize]
    }

    /// Where the run of row `row` ends.
    fn end(&self, row: usize) -> u32 {
        let end = self.starts.get(row + 1).copied();
        end.unwrap_or_else(|| u32::try_from(self.attacks.len()).expect("attacks fit u32"))
    }
}

impl CombatColumn {
    /// Whether `unit` stays when it dies, for the mode to bring back, as its type says; none does
    /// in a view with no combat.
    pub(crate) fn stays(unit: &Unit) -> Checked<bool> {
        let unit_type = unit.read(|row| row.unit_type)?;
        let view = unit.view();
        let stays = view.column(|column: &Self| {
            let deaths = column.deaths.as_ref();
            deaths.and_then(|deaths| deaths.get(unit_type)) == Some(&OnDeath::Stay)
        });
        Ok(stays.unwrap_or(false))
    }

    /// `unit.recent_attackers(ms)`: the living units that struck `unit` within the last `ms`
    /// milliseconds, rounded up to whole ticks, by stable id; none in a view with no combat. A
    /// window longer than the mode remembers a strike fails, as it would give fewer attackers
    /// than it names.
    pub(crate) fn recent_attackers(unit: &Unit, ms: ScriptWindow) -> Checked<ScriptList> {
        let view = unit.view();
        let (window, now) = (ms.get(), view.now());
        let row = unit.admit(DataKind::Server)?;
        let kept = view.column(|column: &Self| column.attackers_kept).flatten();
        if kept.is_some_and(|kept| window > kept) {
            return Err(CombatRefusal::WindowPastKept.fail().into());
        }
        let attackers = view.column(|column: &Self| {
            column
                .rows
                .now()
                .run(row)
                .iter()
                // A strike later than the view's tick, as a rollback can leave, is not recent.
                .filter(|attack| now.since(attack.tick).is_some_and(|age| age <= window))
                .filter_map(|attack| view.unit(attack.source))
                .filter(|attacker| {
                    let alive = attacker.read(|row| row.alive);
                    alive.expect("a unit of the view has its row")
                })
                .map(ScriptValue::of)
                .collect()
        });
        Ok(attackers.unwrap_or_default())
    }

    /// Whether `by`'s side dealt damage to a unit of `player_slot`'s in the match as `view` read
    /// it; false in a view with no combat.
    pub(crate) fn attacked_by(view: &View, player_slot: PlayerSlot, by: PlayerSlot) -> bool {
        let attacked = Attacked {
            player: player_slot,
            by,
        };
        let found = view.column(|column: &Self| column.attacked.binary_search(&attacked).is_ok());
        found.unwrap_or(false)
    }

    /// Who dealt the last damage `unit` took, no one before any and in a view with no combat.
    pub(crate) fn last_damage(unit: &Unit) -> Checked<LastDamage> {
        let row = unit.admit(DataKind::Server)?;
        let last = unit
            .view()
            .column(|column: &Self| column.rows.now().last[row]);
        Ok(last.unwrap_or_default())
    }

    /// Fills a row of the script view with what combat holds: whether the unit lives and whether it
    /// may be a target, in the core's row; who struck it recently and whose damage was last, in
    /// combat's column.
    pub(super) fn fill_row(parts: ROQueryItem<'_, '_, RowReads>, fill: &mut RowFill<'_, Self>) {
        let (dead, body, life, tags, recent) = parts;
        fill.row.alive = campfire_units::lives(dead, life);
        let lives = fill.column.lives.as_ref();
        let typed = lives.is_some_and(|lives| lives.get(fill.row.unit_type).is_some());
        let life = UnitLife::of(life, body, typed);
        fill.row.targetable = <Targets<'_, '_>>::targetable(dead, life, tags);
        fill.column.rows.now_mut().push(recent);
    }
}
