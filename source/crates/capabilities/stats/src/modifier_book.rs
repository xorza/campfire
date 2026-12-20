use std::sync::Arc;

use bevy_ecs::resource::Resource;
use campfire_common::DeclaredName;
use campfire_declarations::{Book, BookAt, BookCx, BookError, BookPlace, Section};
use campfire_math::Num;
use campfire_names::TagNames;
use campfire_script::{HookSet, ParamProblem, ScriptId, ScriptRole, StateValue};
use campfire_sim::MatchRate;
use campfire_units::{ScriptBook, StatId, StatusTags, UnitTypes};
use campfire_values::{
    ActionId, ModifierId, NameId, Names, PackageIndex, Rank, Stat, TagSet, UnknownName,
};

use crate::application::{Adding, Application, ApplyAt, NewInstance};
use crate::applier_param::ApplierParam;
use crate::error::{ModifierError, SpecError, StatsRefusal};
use crate::given_params::GivenParams;
use crate::instance::{Instance, StackEnd, StatShare};
use crate::interval::Interval;
use crate::interval_revival::IntervalRevival;
use crate::lifetime::{Ends, Hold, Lifetime};
use crate::modifier_data::{ModifierData, Reapply};
use crate::modifier_spec::{ModifierSpec, ParamPlace, SpecNames, SpecNumber, SpecTime};
use crate::modifiers_data::ModifiersData;
use crate::param_book::ParamBook;
use crate::param_read::ParamRead;
use crate::stat_book::StatBook;

/// The modifiers a match loaded, of every package: the mode, package 0, and each package it
/// depends on, in the order of its manifest. Package data, not state: a restore loads it from the
/// packages, as a new match does. Ids follow the order of package, then name. A clone shares
/// the tables, as the script view reads them; `ModifierBookBuilder` loads it.
#[derive(Resource, Debug, Clone)]
#[component(immutable)]
pub struct ModifierBook(Arc<ModifierTables>);

/// What a load made of a match's modifiers, which each clone of its book shares.
#[derive(Debug)]
struct ModifierTables {
    entries: Box<[ModifierEntry]>,
    /// Each modifier's name in its package, which the match's names share.
    names: Arc<Names<ModifierId>>,
    /// The names of the params its modifiers read from the abilities that apply them.
    appliers: Names<ApplierParam>,
}

/// A `ModifierBook` as the load fills it, package by package.
#[derive(Debug, Default)]
pub(crate) struct ModifierBookBuilder {
    entries: Vec<ModifierEntry>,
    names: Names<ModifierId>,
    appliers: Names<ApplierParam>,
}

/// A loaded modifier: its package, its spec, and its compiled script with the combat events it
/// hears.
#[derive(Debug, Clone)]
pub struct ModifierEntry {
    pub package: PackageIndex,
    pub(crate) spec: ModifierSpec,
    pub script: Option<ScriptId>,
    pub hooks: HookSet,
    /// The tags it grants its carrier.
    pub tags: TagSet,
    /// Whether it names a start action, which each of its instances runs as it starts.
    pub(crate) starts: bool,
    /// Whether it names an expire action, which each of its instances runs as it runs out its
    /// time.
    pub(crate) expires: bool,
}

/// What a package's modifiers load with: the hooks each script defines, the match's tags, which
/// name the tags they grant and resolve their filters, each stat's place, and the tick rate.
#[derive(Debug)]
pub struct ModifierLoad<'a, S> {
    pub scripts: &'a ScriptBook,
    pub tags: &'a TagNames,
    pub stat: S,
    pub tick_rate: MatchRate,
}

/// A modifier of a package to load: its name, its data, and its compiled script exactly when its
/// data names one.
#[derive(Debug, Clone, Copy)]
pub struct PackageModifier<'d> {
    pub name: &'d DeclaredName,
    pub data: &'d ModifierData,
    pub script: Option<ScriptId>,
}

impl ModifierBookBuilder {
    /// Loads `modifiers`, sorted by name, as those of `package`, after every modifier of an
    /// earlier package or name, their names resolved through `load`; an aura names a modifier
    /// of its own package. A modifier that does not load fails them all.
    pub(crate) fn load<S: Fn(&Stat) -> Result<StatId, UnknownName>>(
        &mut self,
        load: ModifierLoad<'_, S>,
        package: PackageIndex,
        modifiers: &[PackageModifier<'_>],
    ) -> Result<(), ModifierError> {
        let ModifierLoad {
            scripts,
            tags,
            stat,
            tick_rate: rate,
        } = load;
        let start = self.entries.len();
        assert!(
            modifiers.is_sorted_by(|a, b| a.name < b.name),
            "a package's modifiers load by name"
        );
        let last = start.checked_sub(1).map(ModifierId::at);
        if let (Some(last), Some(first)) = (last, modifiers.first()) {
            let held = (self.names.scope(last), self.names.name(last));
            assert!(
                held < (package, Some(first.name.as_str())),
                "modifiers load by package, then name"
            );
        }
        let granted: Vec<TagSet> = modifiers
            .iter()
            .map(|modifier| {
                let declared = |name: &DeclaredName| {
                    let tag = tags.named(name.as_str());
                    tag.expect("a match declares each tag its packages name before their modifiers")
                };
                modifier.data.tags.iter().map(declared).collect()
            })
            .collect();
        let names = SpecNames {
            stat,
            tags,
            tick_rate: rate,
            modifier: |name: &str| {
                let at = modifiers.binary_search_by(|modifier| modifier.name.as_str().cmp(name));
                match at {
                    Ok(at) => Ok(ModifierId::at(start + at)),
                    Err(_) => self.names.try_named((package, name)),
                }
            },
        };
        let appliers = &mut self.appliers;
        let specs = modifiers
            .iter()
            .map(|modifier| {
                ModifierSpec::of(modifier.data, &names, appliers).map_err(|error| ModifierError {
                    modifier: modifier.name.clone(),
                    error,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let entries = modifiers.iter().zip(specs).zip(granted);
        for ((modifier, spec), tags) in entries {
            self.names.add((package, modifier.name.as_str()));
            self.entries.push(ModifierEntry {
                package,
                spec,
                script: modifier.script,
                hooks: scripts.defines(modifier.script, ScriptRole::Modifier),
                tags,
                starts: modifier.data.start_action.is_some(),
                expires: modifier.data.expire_action.is_some(),
            });
        }
        Ok(())
    }

    /// The book of the modifiers loaded.
    pub(crate) fn build(self) -> ModifierBook {
        ModifierBook(Arc::new(ModifierTables {
            entries: self.entries.into_boxed_slice(),
            names: Arc::new(self.names),
            appliers: self.appliers,
        }))
    }
}

impl Default for ModifierBook {
    fn default() -> Self {
        ModifierBookBuilder::default().build()
    }
}

impl ModifierBook {
    /// Whether `other` is this book as one load made it, not a book of another load.
    pub(crate) fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Each modifier's name in its package.
    pub fn names(&self) -> &Arc<Names<ModifierId>> {
        &self.0.names
    }

    /// The names of the params its modifiers read from the abilities that apply them.
    pub fn appliers(&self) -> &Names<ApplierParam> {
        &self.0.appliers
    }

    /// The modifier `id`, when the book holds it.
    pub(crate) fn entry(&self, id: ModifierId) -> Option<&ModifierEntry> {
        self.0.entries.get(id.index())
    }

    /// The tags modifier `id` grants its carrier.
    pub fn tags(&self, id: ModifierId) -> TagSet {
        self.get(id).tags
    }

    /// Whether any of its modifiers names a start action.
    pub(crate) fn has_starts(&self) -> bool {
        self.0.entries.iter().any(|entry| entry.starts)
    }

    /// Whether any of its modifiers names an expire action.
    pub(crate) fn has_expiries(&self) -> bool {
        self.0.entries.iter().any(|entry| entry.expires)
    }

    /// Whether a modifier has an interval.
    pub(crate) fn has_intervals(&self) -> bool {
        self.0
            .entries
            .iter()
            .any(|entry| entry.spec.interval.is_some())
    }

    /// What the interval of `id` does as its carrier comes back to life.
    pub(crate) fn revival(&self, id: ModifierId) -> IntervalRevival {
        self.get(id).spec.revival
    }

    /// The tag sets a unit's tags derive from beside its type's: those of each modifier of
    /// `stacked`, the modifiers of its instances with a stack, then `status`, which a capability
    /// gives it.
    pub fn granted<'a>(
        &'a self,
        stacked: impl Iterator<Item = ModifierId> + Clone + 'a,
        status: Option<StatusTags>,
    ) -> impl Iterator<Item = TagSet> + Clone + 'a {
        stacked
            .map(|id| self.tags(id))
            .chain(status.map(StatusTags::get))
    }

    pub fn get(&self, id: ModifierId) -> &ModifierEntry {
        &self.0.entries[id.index()]
    }

    /// Whether `action` at `rank`, or no ability at rank 1, applies `id` with every param its
    /// numbers read: each of its own params has a value at `rank`, and `action` gives each it
    /// does not declare, as a time in ticks at `rate` where a time reads it. The load checks the
    /// ways its packages name; a call checks the way of a name it computes.
    pub fn check_way(
        &self,
        id: ModifierId,
        action: Option<ActionId>,
        rank: Rank,
        params: &ParamBook,
        rate: MatchRate,
    ) -> Result<(), ParamProblem> {
        if !params.modifiers().holds_rank(id.index(), rank) {
            return Err(ParamProblem::Short);
        }
        let spec = &self.get(id).spec;
        for param in spec.number_params().filter_map(ParamPlace::applier) {
            params.gives(action, rank, param, None)?;
        }
        for param in spec.time_params().filter_map(ParamPlace::applier) {
            params.gives(action, rank, param, Some(rate))?;
        }
        Ok(())
    }

    /// Whether `id` and `action`, when one, are a modifier and an action the books hold, and
    /// `action` at `rank`, or no ability, applies `id` as `check_way` asks at `rate`.
    pub(crate) fn has_way(
        &self,
        id: ModifierId,
        action: Option<ActionId>,
        rank: Rank,
        params: &ParamBook,
        rate: MatchRate,
    ) -> bool {
        self.entry(id).is_some()
            && action.is_none_or(|action| params.has_action(action))
            && self.check_way(id, action, rank, params, rate).is_ok()
    }

    /// The params a call that applies `id` gives it, of `given`'s names and values; an error for
    /// a name it does not take from its call, or one it takes that `given` lacks
    /// (04-capabilities/stats.md, A call may give a modifier's params).
    pub(crate) fn given<'a>(
        &self,
        id: ModifierId,
        given: impl IntoIterator<Item = (&'a str, Num)>,
    ) -> Result<GivenParams, StatsRefusal> {
        let names = &self.get(id).spec.given;
        let mut params = GivenParams::NONE;
        for (name, value) in given {
            let at = names.iter().position(|taken| taken.as_str() == name);
            params.set(at.ok_or(StatsRefusal::GivenUnread)?, value);
        }
        if !params.gives(names.len()) {
            return Err(StatsRefusal::GivenMissing);
        }
        Ok(params)
    }

    /// `adding` as applied `at`, by its applier's ability at its rank or by none, a way
    /// checked: its numbers resolved from its own params or its call's, then the ability's, of
    /// its source as it is now, its times in ticks at `at`'s rate; a stat change that reads a
    /// scaling table keeps reading it, live. Its duration is the one a call names, when it names
    /// one. A passive or an aura holds while its ability or carrier keeps it, so it has no
    /// duration, and a passive applied again at another rank refreshes; a passive whose stacks
    /// end one by one counts them from none.
    pub(crate) fn application<'a>(
        &'a self,
        at: ApplyAt<'a>,
        adding: Adding<'a>,
    ) -> Application<
        impl ExactSizeIterator<Item = StatShare> + 'a,
        impl ExactSizeIterator<Item = StateValue> + 'a,
    > {
        let Adding {
            id,
            applier: from,
            source,
            duration,
            given,
        } = adding;
        let ApplyAt {
            now,
            tick_rate: rate,
            params,
        } = at;
        let param = move |place: ParamPlace| match place {
            ParamPlace::Given(at) => ParamRead {
                value: given.get(at),
                live: None,
            },
            _ => params.modifier_param(id, from.action, from.rank, place, source),
        };
        let entry = self.get(id);
        let spec = &entry.spec;
        let read = move |number: &SpecNumber| match number {
            SpecNumber::Value(value) => ParamRead {
                value: *value,
                live: None,
            },
            SpecNumber::Param(place) => param(*place),
        };
        // The load refuses a negative value and rank; a scaling param can still give one.
        let not_negative =
            |number: Option<&SpecNumber>| number.map(|number| read(number).value.max(Num::ZERO));
        let ticks =
            |time: Option<&SpecTime>| time.map(|time| time.ticks(rate, |place| param(place).value));
        let duration = match duration {
            _ if from.hold.is_some() => None,
            Some(duration) => Some(duration),
            None => ticks(spec.duration.as_ref()),
        };
        let stack_life = ticks(spec.stacks_expire.as_ref());
        let interval = ticks(spec.interval.as_ref()).map(|every| Interval {
            every,
            next: now.after(every),
        });
        let shares = spec.stats.iter().map(move |change| {
            let read = read(&change.value);
            StatShare {
                value: read.value,
                live: read.live,
            }
        });
        let passive = from.hold.is_some_and(Hold::is_passive);
        let counts = passive && stack_life.is_some();
        let first = stack_life.filter(|_| !counts).map(|ticks| StackEnd {
            until: Instance::end(now, ticks),
            count: 1,
        });
        let instance = NewInstance {
            id,
            source: from.source,
            action: from.action,
            rank: from.rank,
            lifetime: match from.hold {
                Some(hold) => Lifetime::held(hold),
                None => Lifetime::applied(
                    duration.map_or(Ends::Never, |ticks| Ends::At(Instance::end(now, ticks))),
                ),
            },
            aura_radius: not_negative(spec.aura.as_ref().map(|aura| &aura.radius)),
            stacks: u32::from(!counts),
            stack_life,
            stack_end: first,
            side: from.side,
            interval,
            shield: not_negative(spec.shield.as_ref()),
            stats: shares,
            state: spec.state.initial().cloned(),
        };
        Application {
            instance,
            reapply: if passive {
                Reapply::Refresh
            } else {
                spec.reapply
            },
            max_stacks: spec.max_stacks,
            starts: entry.starts,
        }
    }
}

impl ModifierBook {
    /// Every package's modifiers, package by package, each by name, with its script; an error for
    /// a name the mode does not declare or a modifier that breaks a rule.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let scripts = cx.book::<ScriptBook>()?;
        let tags = cx.fact::<UnitTypes>()?.tags();
        let stats = cx.book::<StatBook>()?;
        let mut book = ModifierBookBuilder::default();
        for (index, package) in cx.packages() {
            let Some(modifiers) = package.content.get::<ModifiersData>() else {
                continue;
            };
            let modifiers = modifiers.0.iter().map(|(name, data)| {
                let script = data.script.as_ref().map(|path| cx.script(index, path));
                Ok(PackageModifier {
                    name,
                    data,
                    script: script.transpose()?,
                })
            });
            let modifiers = modifiers.collect::<Result<Vec<_>, BookError>>()?;
            let load = ModifierLoad {
                scripts,
                tags,
                stat: |stat: &Stat| stats.try_named(stat),
                tick_rate: cx.rate(),
            };
            book.load(load, index, &modifiers)
                .map_err(|ModifierError { modifier, error }| {
                    let at = BookPlace::Entry {
                        table: ModifiersData::KEY,
                        name: modifier,
                    };
                    match error {
                        SpecError::Problem(problem) => BookAt {
                            package: index,
                            place: at,
                        }
                        .rule(problem),
                        SpecError::Unknown(name) => BookAt {
                            package: index,
                            place: at,
                        }
                        .unknown(name),
                    }
                })?;
        }
        Ok(book.build())
    }
}

impl ModifierBook {
    /// The names of its modifiers, which the load resolves them by.
    pub(crate) fn name_table(cx: &BookCx<'_>) -> Result<Arc<Names<ModifierId>>, BookError> {
        Ok(Arc::clone(cx.book::<Self>()?.names()))
    }
}

impl Book for ModifierBook {
    const SCRIPTS_ONLY: bool = false;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_math::Num;
    use campfire_script::{HookSet, StateSchema};
    use campfire_units::StatId;
    use campfire_values::{ModifierId, NameId, PackageIndex, Stat, TagSet, UnknownName};

    use crate::interval_revival::IntervalRevival;
    use crate::modifier_book::{
        ModifierBook, ModifierBookBuilder, ModifierEntry, ModifierError, ModifierLoad,
        PackageModifier,
    };
    use crate::modifier_data::{HeldSources, Reapply};
    use crate::modifier_spec::{ModifierSpec, SpecChange, SpecNumber};
    use crate::stat_op::StatOp;

    impl ModifierBook {
        /// The book's modifiers again as a load fills them, as a test adds a modifier after the
        /// book is built: a clone keeps the modifiers it shared.
        fn reopen(&self) -> ModifierBookBuilder {
            ModifierBookBuilder {
                entries: self.0.entries.to_vec(),
                names: (*self.0.names).clone(),
                appliers: self.0.appliers.clone(),
            }
        }

        /// Loads `modifiers` of `package` into a built book, as `ModifierBookBuilder::load` does.
        pub fn load<S: Fn(&Stat) -> Result<StatId, UnknownName>>(
            &mut self,
            load: ModifierLoad<'_, S>,
            package: PackageIndex,
            modifiers: &[PackageModifier<'_>],
        ) -> Result<(), ModifierError> {
            let mut book = self.reopen();
            book.load(load, package, modifiers)?;
            *self = book.build();
            Ok(())
        }

        /// Adds a modifier of no package that makes `changes`, each by a value of zero, and
        /// grants `tags`; its id. Its name is its place in the book.
        pub(crate) fn push_changes(
            &mut self,
            changes: &[(StatId, StatOp)],
            tags: TagSet,
        ) -> ModifierId {
            let mut book = self.reopen();
            let at = book.entries.len();
            let name = format!("{at:05}");
            let none = PackageIndex::new(u16::MAX);
            let id = book.names.add((none, name.as_str()));
            let stats = changes.iter().map(|&(stat, op)| SpecChange {
                stat,
                op,
                value: SpecNumber::Value(Num::ZERO),
            });
            book.entries.push(ModifierEntry {
                package: none,
                spec: ModifierSpec {
                    duration: None,
                    interval: None,
                    revival: IntervalRevival::Continue,
                    stacks_expire: None,
                    reapply: Reapply::Refresh,
                    held_sources: HeldSources::Each,
                    max_stacks: None,
                    stats: stats.collect(),
                    shield: None,
                    aura: None,
                    affects: None,
                    player: None,
                    state: StateSchema::default(),
                    given: Box::new([]),
                },
                script: None,
                hooks: HookSet::default(),
                tags,
                starts: false,
                expires: false,
            });
            *self = book.build();
            id
        }

        /// Makes modifier `id` grant `tags`, as a test's data would.
        pub fn grant_tags(&mut self, id: ModifierId, tags: TagSet) {
            let mut book = self.reopen();
            book.entries[id.index()].tags = tags;
            *self = book.build();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_book_is_the_same_as_its_clone_and_as_no_other_load() {
        let book = ModifierBook::default();
        assert!(book.same(&book));
        assert!(book.same(&book.clone()));
        // Another load of the same modifiers, none, is another book, and so is one that grew.
        assert!(!book.same(&ModifierBook::default()));
        let mut grown = book.clone();
        grown.push_changes(&[], TagSet::default());
        assert!(!book.same(&grown));
        assert!(grown.entry(ModifierId::new(0)).is_some());
        assert!(book.entry(ModifierId::new(0)).is_none());
    }
}
