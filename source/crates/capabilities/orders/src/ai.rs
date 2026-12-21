use campfire_common::Ticks;
use campfire_declarations::{
    BookCx, BookError, ById, ByIdBuilder, NamedScript, NamedScripts, PerId, ScriptAt, ScriptParams,
};
use campfire_script::{Ctx, Hook, HookAnswer, HookDecl, ScriptId, ScriptRole, Unit};
use campfire_sim::MatchRate;
use campfire_stats::ModifierAppliers;
use campfire_units::ScriptBook;
use campfire_values::{PackageIndex, TimeTooLarge, UnitType};

use crate::ai_data::AiData;
use crate::error::AiError;
use crate::next_turn::{NextTurn, TurnSpec};

/// A unit type's AI: its script, and its period in whole ticks, at least one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ai {
    pub(crate) script: ThinkScript,
    pub(crate) period: Ticks,
}

/// An AI's compiled script, and the package of the type that names it, whose names it means
/// (06-script-api.md, A script means the names of the package that names it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ThinkScript {
    pub(crate) id: ScriptId,
    pub(crate) by: PackageIndex,
}

/// `on_think(ctx, unit)`: a unit's AI thinks, each period of its unit type's.
#[derive(Debug)]
pub(crate) struct OnThink;

impl HookDecl for OnThink {
    const NAME: &'static str = "on_think";
    const ANSWERS: HookAnswer = HookAnswer::Event;
    const ROLE: ScriptRole = ScriptRole::Ai;
    const PARAMS: &'static [&'static str] = &["ctx", "unit"];
    type Args = (Ctx, Unit);
}

impl Ai {
    /// The AI of `data`, whose script is `script`, which defines the hooks `scripts` gives, its
    /// period at `rate`, a tick at the least; an error for a period too long to count, or a
    /// script that defines no `on_think`.
    pub(crate) fn of(
        data: &AiData,
        script: ThinkScript,
        scripts: &ScriptBook,
        rate: MatchRate,
    ) -> Result<Self, AiError> {
        let thinks = scripts
            .defines(Some(script.id), ScriptRole::Ai)
            .contains(Hook::of::<OnThink>());
        let period = rate.duration(data.think_ms).ok_or(TimeTooLarge)?;
        if !thinks {
            return Err(AiError::NoThink);
        }
        Ok(Self { script, period })
    }
}

impl Ai {
    /// Adds that the AI of each unit type that stands applies, with no action, the modifiers its
    /// script applies; an error for a script its package does not hold.
    pub(crate) fn applied_ways(
        cx: &BookCx<'_>,
        appliers: &mut ModifierAppliers,
    ) -> Result<(), BookError> {
        for unit in cx.standing() {
            if let Some(orders) = unit.data.section::<AiData>() {
                let at = ScriptAt {
                    package: cx.script_package(unit.package, &orders.ai)?,
                    path: orders.ai.path(),
                };
                appliers.script(cx, at, unit.package)?;
            }
        }
        Ok(())
    }

    /// Adds the AI script of each unit type, which serves the AI and reads the mode's params; an
    /// error for a script of no rules package of the mode.
    pub(crate) fn named_scripts(
        cx: &BookCx<'_>,
        scripts: &mut NamedScripts,
    ) -> Result<(), BookError> {
        for unit in cx.types() {
            if let Some(orders) = unit.data.section::<AiData>() {
                scripts.name(NamedScript {
                    package: cx.script_package(unit.package, &orders.ai)?,
                    path: orders.ai.path().clone(),
                    by: unit.package,
                    role: ScriptRole::Ai,
                    params: ScriptParams::Mode,
                });
            }
        }
        Ok(())
    }

    /// The rule of an avatar: its type takes no `orders`, as bots play it.
    pub(crate) fn avatar_rule(cx: &BookCx<'_>) -> Result<(), BookError> {
        let ordered = cx
            .types()
            .iter()
            .find(|unit| unit.is_avatar() && unit.data.section::<AiData>().is_some());
        ordered.map_or(Ok(()), |unit| Err(unit.at().rule(AiError::AvatarOrders)))
    }

    /// The AI of each unit type that stands and takes orders, its script its package's own or a
    /// rules package's; an error for a script its package does not hold, or an AI that does not
    /// load.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let scripts = cx.book::<ScriptBook>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(orders) = unit.data.section::<AiData>() else {
                continue;
            };
            let script = ThinkScript {
                id: cx.script_of(unit.package, &orders.ai)?,
                by: unit.package,
            };
            let ai = Self::of(orders, script, scripts, cx.rate())
                .map_err(|error| unit.at().rule(error))?;
            book.set(unit.unit_type, ai);
        }
        Ok(book.build())
    }
}

impl PerId<UnitType> for Ai {
    const SCRIPTS_ONLY: bool = true;
}

/// The tick a unit that thinks is due in again, a part of each unit of a type with AI from its
/// spawn. A unit whose call found the think budget spent keeps its tick, so it stays due, and goes
/// first in the next tick, before the units due later. A think writes it anew.
pub type NextThink = NextTurn<Ai>;

impl TurnSpec for Ai {
    const NAME: &'static str = "orders.next_think";

    fn period(&self) -> Ticks {
        self.period
    }
}
