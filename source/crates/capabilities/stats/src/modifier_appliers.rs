use campfire_actions::ActionsData;
use campfire_common::DeclaredName;
use campfire_declarations::{BookCx, BookError, Fact, ScriptAt};
use campfire_script::{AppliedModifier, Applies, ScriptUses};
use campfire_values::{PackageIndex, PackagePath};

use crate::error::Way;
use crate::modifiers_data::ModifiersData;
use crate::passive_data::PassiveData;
use crate::upgrades_data::UpgradesData;

/// What applies each package's modifiers, as data and scripts name them, before the ways pass on:
/// a fact the modules whose data applies a modifier extend. A script applies the modifiers of
/// the literal names it gives the calls the registry marks as applying; `has_modifier` only names
/// a modifier.
#[derive(Debug, Default)]
pub struct ModifierAppliers {
    pub(crate) applied: Vec<ApplyWay>,
    /// The modifiers that pass each of their ways on to another of their package's: an aura's,
    /// and those a modifier's script applies with its action.
    pub(crate) passes: Vec<Pass>,
}

/// A way that applies a modifier of a package, and what applies it by the way.
#[derive(Debug)]
pub(crate) struct ApplyWay {
    pub(crate) package: PackageIndex,
    pub(crate) modifier: String,
    pub(crate) way: Way,
    pub(crate) by: AppliedBy,
}

/// That modifier `to` of a package is applied in each way `from` is, and what applies it.
#[derive(Debug)]
pub(crate) struct Pass {
    pub(crate) package: PackageIndex,
    pub(crate) from: DeclaredName,
    pub(crate) to: String,
    pub(crate) by: AppliedBy,
}

/// What applies a modifier: data, which gives it no params, or a script's call, which may
/// (04-capabilities/stats.md, A call may give a modifier's params).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AppliedBy {
    Data,
    Call,
}

impl Fact for ModifierAppliers {}

impl ModifierAppliers {
    /// What the actions and the modifiers of every package apply: an action's `hold`,
    /// `passive` and effect lists, and its script, with that action; a type that stands
    /// its `passive` and its `upgrades`, the mode's script and a modifier's player modifier, with
    /// none; an aura's modifier, and a modifier's script, each way of that modifier.
    pub(crate) fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let mut appliers = Self::default();
        for (package, source) in cx.packages() {
            let actions = source.content.get::<ActionsData>();
            for (id, action) in actions.into_iter().flat_map(|actions| &actions.0) {
                let way = Way::Action(id.clone());
                for modifier in action.modifiers() {
                    appliers.apply(package, modifier.as_str(), way.clone());
                }
                if let Some(script) = &action.keys.script {
                    for applied in Self::applied(cx, package, script)? {
                        let way = match applied.applies {
                            Applies::WithAction => way.clone(),
                            Applies::WithoutAction => Way::NoAction,
                        };
                        appliers.call(package, &applied.name, way);
                    }
                }
            }
            let modifiers = source.content.get::<ModifiersData>();
            for (id, modifier) in modifiers.into_iter().flat_map(|modifiers| &modifiers.0) {
                if let Some(aura) = &modifier.aura {
                    appliers.pass(package, id, aura.modifier.as_str(), AppliedBy::Data);
                }
                if let Some(player) = &modifier.player {
                    appliers.apply(package, player.as_str(), Way::NoAction);
                }
                let Some(script) = &modifier.script else {
                    continue;
                };
                for applied in Self::applied(cx, package, script)? {
                    match applied.applies {
                        Applies::WithAction => {
                            appliers.pass(package, id, &applied.name, AppliedBy::Call);
                        }
                        Applies::WithoutAction => {
                            appliers.call(package, &applied.name, Way::NoAction);
                        }
                    }
                }
            }
        }
        for unit in cx.standing() {
            if let Some(passive) = unit.data.section::<PassiveData>() {
                appliers.apply(unit.package, passive.0.as_str(), Way::NoAction);
            }
            let upgrades = unit.data.section::<UpgradesData>().into_iter();
            for upgrade in upgrades.flat_map(|upgrades| &upgrades.0) {
                appliers.apply(unit.package, upgrade.modifier.as_str(), Way::NoAction);
            }
        }
        for &listed in &cx.source().mode_scripts {
            appliers.script(cx, listed, PackageIndex::MODE)?;
        }
        Ok(appliers)
    }

    /// Adds that data applies `modifier`, of the package at `package`, by `way`.
    pub fn apply(&mut self, package: PackageIndex, modifier: &str, way: Way) {
        self.add(package, modifier, way, AppliedBy::Data);
    }

    /// Adds that a script's call applies `modifier`, of the package at `package`, by `way`.
    fn call(&mut self, package: PackageIndex, modifier: &str, way: Way) {
        self.add(package, modifier, way, AppliedBy::Call);
    }

    fn add(&mut self, package: PackageIndex, modifier: &str, way: Way, by: AppliedBy) {
        self.applied.push(ApplyWay {
            package,
            modifier: modifier.to_owned(),
            way,
            by,
        });
    }

    /// Adds that the script `at`, which data of the package at `by` names to serve no action,
    /// applies `by`'s modifiers of the names it gives (06-script-api.md, A script means the names
    /// of the package that names it); an error for a script its package does not hold.
    pub fn script(
        &mut self,
        cx: &BookCx<'_>,
        at: ScriptAt<'_>,
        by: PackageIndex,
    ) -> Result<(), BookError> {
        for applied in Self::applied(cx, at.package, at.path)? {
            self.call(by, &applied.name, Way::NoAction);
        }
        Ok(())
    }

    fn pass(&mut self, package: PackageIndex, from: &DeclaredName, to: &str, by: AppliedBy) {
        self.passes.push(Pass {
            package,
            from: from.clone(),
            to: to.to_owned(),
            by,
        });
    }

    /// What the script at `path` of the package at `package` applies, as the load parsed it.
    fn applied<'c>(
        cx: &BookCx<'c>,
        package: PackageIndex,
        path: &PackagePath,
    ) -> Result<&'c [AppliedModifier], BookError> {
        let script = cx.script(package, path)?;
        let uses = cx.given::<ScriptUses>();
        let uses = uses.expect("the load gives the scripts' uses");
        Ok(&uses.of(script).applied)
    }
}
