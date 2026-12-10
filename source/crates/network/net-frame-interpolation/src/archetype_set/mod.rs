use bevy_ecs::archetype::{Archetype, ArchetypeGeneration, ArchetypeId, Archetypes};
use bevy_ecs::component::Components;
use bevy_ecs::query::ArchetypeFilter;
use bevy_ecs::world::World;

/// A set of archetypes, one bit for each archetype index, which a system tests for each entity.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ArchetypeSet {
    words: Vec<u64>,
}

impl ArchetypeSet {
    /// The set of no archetype, which a rule that works nowhere yet reads.
    pub const EMPTY: &'static Self = &Self::new();

    pub const fn new() -> Self {
        Self { words: Vec::new() }
    }

    pub fn insert(&mut self, archetype: ArchetypeId) {
        let index = archetype.index();
        let word = index / 64;
        if word >= self.words.len() {
            self.words.resize(word + 1, 0);
        }
        self.words[word] |= 1 << (index % 64);
    }

    pub fn contains(&self, archetype: ArchetypeId) -> bool {
        let index = archetype.index();
        self.words
            .get(index / 64)
            .is_some_and(|word| word & (1 << (index % 64)) != 0)
    }
}

/// Whether a rule's filter matches an archetype: the filter's type, kept as its fn.
#[derive(Debug, Clone, Copy)]
pub struct RuleFilter(fn(&Components, &Archetype) -> bool);

impl RuleFilter {
    /// The filter `F`, whose state it registers in `world`, so `matches` never meets a filter
    /// whose components the world does not know.
    pub fn of<F: ArchetypeFilter + 'static>(world: &mut World) -> Self {
        F::init_state(world);
        Self(Self::matches_filter::<F>)
    }

    pub fn matches(self, components: &Components, archetype: &Archetype) -> bool {
        (self.0)(components, archetype)
    }

    fn matches_filter<F: ArchetypeFilter>(components: &Components, archetype: &Archetype) -> bool {
        let state = F::get_state(components).expect("a rule's filter is registered as it is made");
        F::matches_component_set(&state, &|id| archetype.contains(id))
    }
}

/// The archetypes each rule of a registry works on, by the rule's index.
#[derive(Debug, Default)]
pub struct RuleSets(Vec<ArchetypeSet>);

impl RuleSets {
    /// Puts `archetype` among those the rule at `rule_index` works on.
    pub fn insert(&mut self, rule_index: usize, archetype: ArchetypeId) {
        if self.0.len() <= rule_index {
            self.0.resize(rule_index + 1, ArchetypeSet::new());
        }
        self.0[rule_index].insert(archetype);
    }

    /// The archetypes the rule at `rule_index` works on: none for a rule no archetype took.
    pub fn of(&self, rule_index: usize) -> &ArchetypeSet {
        self.0.get(rule_index).unwrap_or(ArchetypeSet::EMPTY)
    }
}

/// The archetypes a world made since a registry's rules last resolved them.
#[derive(Debug)]
pub struct NewArchetypes(ArchetypeGeneration);

impl Default for NewArchetypes {
    fn default() -> Self {
        Self(ArchetypeGeneration::initial())
    }
}

impl NewArchetypes {
    /// The archetypes made since the last take, each of which is given once.
    pub fn take<'a>(&mut self, archetypes: &'a Archetypes) -> &'a [Archetype] {
        let old = core::mem::replace(&mut self.0, archetypes.generation());
        &archetypes[old..]
    }
}

#[cfg(test)]
mod tests;
