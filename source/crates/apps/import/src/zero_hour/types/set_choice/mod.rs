use campfire_values::{FilterTag, TagFilterData};

use crate::zero_hour::format::ini::object_ini::set_condition::{
    SetCondition, SetConditions, SetKind,
};
use crate::zero_hour::rules::rules_names::RulesNames;

/// The original's choice among an object's sets of one kind, its weapon sets or its armor sets,
/// for each set of the conditions they name that a unit may hold (weapon-sets.md, The import
/// compiles the best match into tests): the set of the most conditions it holds, then of the
/// fewest it does not, the first on a tie (`SparseMatchFinder::findBestInfoSlow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SetChoice {
    /// The conditions its sets name.
    named: SetConditions,
    /// Each set of named conditions a unit may hold, in the order of `SetConditions::subsets`,
    /// and the place of the set it chooses.
    chosen: Vec<HeldChoice>,
}

/// A set of conditions a unit may hold and the place of the set chosen for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HeldChoice {
    held: SetConditions,
    set: usize,
}

/// A conjunction of conditions, of those a unit must hold and those it must not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SetTest {
    pub(crate) held: SetConditions,
    pub(crate) lacked: SetConditions,
}

/// A test the choice's tests are taken from, and the places of the held conditions it passes.
#[derive(Debug, Clone, Copy)]
struct Cube {
    test: SetTest,
    passes: u64,
}

impl SetChoice {
    /// The most conditions an object's sets of one kind may name, so the sets of conditions a
    /// unit may hold fit the bits of a `u64`; the install's name 5 at most.
    pub(crate) const MOST_NAMED: u32 = 6;

    /// The choice among sets of `sets`' conditions, in their order; none for no set, or for
    /// sets that name more than `MOST_NAMED` conditions.
    pub(crate) fn of(sets: &[SetConditions]) -> Option<Self> {
        let named = sets
            .iter()
            .fold(SetConditions::NONE, |named, &set| named.union(set));
        if sets.is_empty() || named.count() > Self::MOST_NAMED {
            return None;
        }
        let chosen = named
            .subsets()
            .filter(|held| held.may_hold())
            .map(|held| HeldChoice {
                held,
                set: Self::best(sets, held),
            })
            .collect();
        Some(Self { named, chosen })
    }

    /// The place of the set of `sets` chosen for a unit of `held`: a later set replaces the best
    /// only when it matches more, or as many and holds fewer conditions the unit does not.
    fn best(sets: &[SetConditions], held: SetConditions) -> usize {
        let mut best = 0;
        let mut best_matched = 0;
        let mut best_extra = u32::MAX;
        for (at, &set) in sets.iter().enumerate() {
            let matched = set.intersection(held).count();
            let extra = set.without(held).count();
            if matched > best_matched || (matched >= best_matched && extra < best_extra) {
                best = at;
                best_matched = matched;
                best_extra = extra;
            }
        }
        best
    }

    /// The place of the set a unit of no condition takes.
    pub(crate) fn starting(&self) -> usize {
        self.chosen[0].set
    }

    /// Whether a unit of some conditions takes the set at `set`.
    pub(crate) fn chooses(&self, set: usize) -> bool {
        self.chosen.iter().any(|choice| choice.set == set)
    }

    /// The fewest tests whose conjunctions together pass a unit exactly where the set chosen
    /// for it is one `serves` takes, of the fewest conditions each, the first found on a tie; none
    /// when no unit is; one of no condition when every unit is.
    pub(crate) fn tests(&self, serves: impl Fn(usize) -> bool) -> Vec<SetTest> {
        let places = || self.chosen.iter().enumerate();
        let on = places()
            .filter(|(_, choice)| serves(choice.set))
            .fold(0_u64, |on, (at, _)| on | (1 << at));
        let passes = |test: SetTest| {
            places()
                .filter(|(_, choice)| {
                    choice.held.covers(test.held)
                        && choice.held.intersection(test.lacked) == SetConditions::NONE
                })
                .fold(0_u64, |passes, (at, _)| passes | (1 << at))
        };
        let valid = |test: SetTest| {
            let passes = passes(test);
            passes != 0 && passes & !on == 0
        };
        let mut primes = Vec::new();
        for held in self.named.subsets() {
            for lacked in self.named.without(held).subsets() {
                let test = SetTest { held, lacked };
                let wider = test.held.iter().map(|condition| SetTest {
                    held: test.held.without(SetConditions::of([condition])),
                    lacked: test.lacked,
                });
                let wider = wider.chain(test.lacked.iter().map(|condition| SetTest {
                    held: test.held,
                    lacked: test.lacked.without(SetConditions::of([condition])),
                }));
                if valid(test) && !wider.into_iter().any(valid) {
                    primes.push(Cube {
                        test,
                        passes: passes(test),
                    });
                }
            }
        }
        primes.sort_by_key(|cube| cube.test.held.count() + cube.test.lacked.count());
        let mut chosen = Vec::new();
        let mut best = None;
        Self::cover(&primes, on, &mut chosen, &mut best);
        let mut best = best.unwrap_or_default();
        best.sort_unstable();
        best.into_iter().map(|at| primes[at].test).collect()
    }

    /// Searches the fewest of `primes` that pass every place of `uncovered`, beside `chosen`,
    /// keeping the fewest found in `best`: each branch takes a prime of the lowest place left,
    /// so it ends within as many steps as places, and stops where it can find no fewer.
    fn cover(
        primes: &[Cube],
        uncovered: u64,
        chosen: &mut Vec<usize>,
        best: &mut Option<Vec<usize>>,
    ) {
        if uncovered == 0 {
            if best.as_ref().is_none_or(|best| chosen.len() < best.len()) {
                *best = Some(chosen.clone());
            }
            return;
        }
        if best
            .as_ref()
            .is_some_and(|best| chosen.len() + 1 >= best.len())
        {
            return;
        }
        let lowest = uncovered.isolate_lowest_one();
        for (at, cube) in primes.iter().enumerate() {
            if cube.passes & lowest != 0 {
                chosen.push(at);
                Self::cover(primes, uncovered & !cube.passes, chosen, best);
                chosen.pop();
            }
        }
    }
}

impl SetTest {
    /// Whether it tests nothing.
    pub(crate) fn always(self) -> bool {
        self.held.union(self.lacked) == SetConditions::NONE
    }

    /// The test of a unit's tags it is, of a set of `kind`, by `names`' tag of each condition; none
    /// when it tests nothing.
    pub(crate) fn when(self, kind: SetKind, names: &RulesNames) -> Option<TagFilterData> {
        let held = self.held.iter().map(|condition| (condition, false));
        let lacked = self.lacked.iter().map(|condition| (condition, true));
        let mut terms: Vec<(SetCondition, bool)> = held.chain(lacked).collect();
        terms.sort_unstable();
        let tags = terms.into_iter().map(|(condition, negated)| FilterTag {
            name: names.set_condition(kind, condition).clone(),
            negated,
        });
        (!self.always()).then(|| TagFilterData::new(tags))
    }

    /// What an action or a name of it takes after its own: `if` and a code of each condition, in
    /// their order, `n` before one it must not hold, as `if_nu_c1` for no upgrade and the first
    /// crate level; none when it tests nothing.
    pub(crate) fn suffix(self) -> Option<String> {
        let mut suffix = "if".to_owned();
        for condition in self.held.union(self.lacked).iter() {
            suffix.push('_');
            if self.lacked.holds(condition) {
                suffix.push('n');
            }
            suffix.push_str(condition.code());
        }
        (!self.always()).then_some(suffix)
    }
}

#[cfg(test)]
mod tests;
