use std::any::TypeId;
use std::ops::Range;
use std::sync::LazyLock;

#[cfg(feature = "internals")]
use bevy_ecs::schedule::{InternedSystemSet, SystemSet};
use campfire_declarations::{
    Callbacks, CapabilitySet, Declarations, KindVisitor, Listed, Module, ModuleSystems,
    ModuleVisitor, Section, SectionReaders, ignored,
};
use campfire_script::{Hook, HookDecl, PlannedCapability, Status};
use campfire_sim::{Capability, OwnResources};
use campfire_states::StateTypes;
use campfire_values::{EngineTag, NameId};

use crate::release::Release;
use crate::release::declaring::ScriptedPart;

static CATALOG: LazyLock<ReleaseCatalog> = LazyLock::new(ReleaseCatalog::walk);

/// What the release's modules declare that holds whatever a match's capabilities, gathered by one
/// walk of the module list: each module, and the hooks, engine tags, sections, registries of
/// callbacks and system sets they declare, in the order they declare them.
#[derive(Debug, Default)]
pub(super) struct ReleaseCatalog {
    modules: Vec<CatalogModule>,
    hooks: Vec<Hook>,
    engine_tags: Vec<EngineTag>,
    sections: SectionReaders,
    called: Vec<TypeId>,
    #[cfg(feature = "internals")]
    sets: Vec<InternedSystemSet>,
}

/// A module of the list: its capability, none for the core's, what it builds on, whether it is
/// the mode's scripted part, and its runs of the catalog's registries and sets.
#[derive(Debug, Clone)]
struct CatalogModule {
    capability: Option<Capability>,
    needs: &'static [Capability],
    scripted: bool,
    called: Range<usize>,
    #[cfg(feature = "internals")]
    sets: Range<usize>,
}

impl ReleaseCatalog {
    /// The catalog of the release, walked once.
    pub(super) fn get() -> &'static Self {
        &CATALOG
    }

    fn walk() -> Self {
        let mut catalog = Self::default();
        Release::modules(&mut catalog);
        for (at, tag) in catalog.engine_tags.iter().enumerate() {
            assert_eq!(
                tag.tag().index(),
                at,
                "{} takes its place among the engine tags",
                tag.name()
            );
        }
        catalog
    }

    /// Every capability of the list, the core's with them.
    pub(super) fn capabilities(&self) -> CapabilitySet {
        self.rows()
            .fold(CapabilitySet::CORE, |set, (capability, _)| {
                set.with(capability)
            })
    }

    /// What `capability` builds on; none for the mode, which every match has.
    pub(super) fn needs(&self, capability: Capability) -> Option<&'static [Capability]> {
        self.rows()
            .find(|&(row, _)| row == capability)
            .map(|(_, needs)| needs)
    }

    /// Each capability of the list but the mode, which a mode does not declare, with what it
    /// builds on.
    pub(super) fn rows(&self) -> impl Iterator<Item = (Capability, &'static [Capability])> {
        self.modules
            .iter()
            .filter(|module| !module.scripted)
            .filter_map(|module| Some((module.capability?, module.needs)))
            .filter(|&(capability, _)| capability != Capability::Mode)
    }

    pub(super) fn hooks(&self) -> &[Hook] {
        &self.hooks
    }

    /// In the order of their numbers, which `walk` asserts.
    pub(super) fn engine_tags(&self) -> &[EngineTag] {
        &self.engine_tags
    }

    pub(super) const fn sections(&self) -> &SectionReaders {
        &self.sections
    }

    /// The modules a match of `set` runs, the mode's scripted part as `scripts` says.
    fn running(
        &self,
        set: CapabilitySet,
        scripts: ScriptedPart,
    ) -> impl Iterator<Item = &CatalogModule> {
        self.modules.iter().filter(move |module| {
            if module.scripted {
                scripts == ScriptedPart::Visited
            } else {
                set.runs(module.capability)
            }
        })
    }

    /// The registries of callbacks the modules of a match of `set` call or declare callbacks in.
    pub(super) fn called(&self, set: CapabilitySet, scripts: ScriptedPart) -> Vec<TypeId> {
        self.running(set, scripts)
            .flat_map(|module| &self.called[module.called.clone()])
            .copied()
            .collect()
    }

    /// The system sets the modules of a match of `set` declare, its mode's scripted part's among
    /// them.
    #[cfg(feature = "internals")]
    pub(super) fn sets(&self, set: CapabilitySet) -> Vec<InternedSystemSet> {
        self.running(set, ScriptedPart::Visited)
            .flat_map(|module| &self.sets[module.sets.clone()])
            .copied()
            .collect()
    }

    fn visit<M: Module>(&mut self, scripted: bool) {
        self.modules.push(CatalogModule {
            capability: M::CAPABILITY,
            needs: M::NEEDS,
            scripted,
            called: self.called.len()..self.called.len(),
            #[cfg(feature = "internals")]
            sets: self.sets.len()..self.sets.len(),
        });
        self.sets::<M::Systems>();
        M::declare(self);
        let module = self.modules.last_mut().unwrap();
        module.called.end = self.called.len();
        #[cfg(feature = "internals")]
        {
            module.sets.end = self.sets.len();
        }
    }
}

impl ModuleVisitor for ReleaseCatalog {
    fn module<M: Module>(&mut self) {
        self.visit::<M>(false);
    }

    fn scripted<M: Module>(&mut self) {
        self.visit::<M>(true);
    }
}

impl StateTypes for ReleaseCatalog {
    ignored!(component, sim_component, derived, derived_sent, resource);
}

impl KindVisitor for ReleaseCatalog {
    ignored!(kind, state);
}

impl Declarations for ReleaseCatalog {
    fn section<S: Section>(&mut self) {
        let module = self.modules.last().expect("a section is a module's");
        self.sections.add::<S>(module.capability);
    }

    fn listed<L: Listed>(&mut self) {
        self.sections.add_listed::<L>();
    }

    fn sets<S: ModuleSystems>(&mut self) {
        #[cfg(feature = "internals")]
        self.sets.extend(S::ALL.iter().map(SystemSet::intern));
    }

    fn calls<C: Callbacks>(&mut self) {
        self.called.push(TypeId::of::<C>());
    }

    fn callback<C: Callbacks>(&mut self, _: C::Key, _: C::Callback) {
        self.called.push(TypeId::of::<C>());
    }

    fn engine_tags(&mut self, tags: &'static [EngineTag]) {
        self.engine_tags.extend_from_slice(tags);
    }

    fn hook<H: HookDecl>(&mut self, _: Status) {
        self.hooks.push(Hook::of::<H>());
    }

    fn plan_hook<H: HookDecl>(&mut self, _: PlannedCapability) {
        self.hooks.push(Hook::of::<H>());
    }

    ignored!(
        module,
        require,
        host,
        check,
        book,
        fact,
        names,
        extend,
        rule,
        scratch,
        cache,
        timed,
        report,
        mode_events,
        column,
        call_extension,
        call_params,
        part,
        api,
        observer,
        removals,
        one_shot,
        on_insert,
        non_send,
        loaded,
        package_data,
        stages_run_if,
        server_part,
        part_with,
    );
}

impl OwnResources for ReleaseCatalog {
    ignored!(own);
}
