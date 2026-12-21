use bevy_ecs::component::Component;
use bevy_ecs::event::EventPattern;
use bevy_ecs::lifecycle::ComponentHook;
use bevy_ecs::query::ROQueryItem;
use bevy_ecs::resource::Resource;
use bevy_ecs::schedule::SystemCondition;
use bevy_ecs::system::{IntoObserverSystem, IntoSystem};
use bevy_ecs::world::World;
use campfire_script::{
    ApiBuilder, CallExtension, CallParams, EventPhase, HookDecl, ModeEvents, PlannedCapability,
    RowFill, RowReads, Status, ViewColumn,
};
use campfire_sim::{Breach, Capability, HostRule, OwnResources, SimComponent, TimedProcess};
use campfire_states::StateTypes;
use campfire_values::{EngineTag, MatchScope, NameId, Named, Names};

use crate::book::Book;
use crate::book_cx::{BuildFn, ExtendFn, NamesFn, RuleFn};
use crate::cache::Cache;
use crate::callbacks::Callbacks;
use crate::fact::Fact;
use crate::kind_spawn::KindSpawn;
use crate::kind_visitor::KindVisitor;
use crate::module_systems::ModuleSystems;
use crate::one_shot::OneShot;
use crate::report::Report;
use crate::role::Role;
use crate::scratch::Scratch;
use crate::section::{Listed, Section};

/// How a column `C` of the script view fills from the parts `D` of each unit.
pub type ColumnFill<D, C> = for<'w, 's> fn(ROQueryItem<'w, 's, D>, &mut RowFill<'_, C>);

/// What reads the modules' declarations. Each module, the core's and each capability's, declares
/// through `Module::declare` all it adds to a match but its systems, the core its kinds of entity
/// among them, and every consumer reads the same list: the install, the script API's binding,
/// the network layer's lists of state types, and the declaration audit. No method has a default,
/// so a new category stops every consumer until it says what it does with it.
pub trait Declarations: StateTypes + KindVisitor + OwnResources {
    /// Starts the declarations of the module of `capability`: the core's, `None`, or a
    /// capability's, the mode's among them.
    fn module(&mut self, capability: Option<Capability>);

    /// Every entity that holds `H` holds `C`, a declared state type, as a restore checks.
    fn require<H: SimComponent, C: SimComponent>(&mut self);

    /// `C`, a declared state type of a crate that knows no kinds, sits on the entities of `H`
    /// alone, as a restore checks.
    fn host<C: SimComponent, H: HostRule>(&mut self);

    /// `check`, a rule of `C`, a declared state type, that a module other than its own knows,
    /// which a restore runs.
    fn check<C: SimComponent>(&mut self, check: fn(&World) -> Result<(), Breach>);

    /// `B`, a book the module reads, which `build` makes from the match's packages before the
    /// install.
    fn book<B: Book>(&mut self, build: BuildFn<B>);

    /// `F`, a fact a module's books build on, which `build` makes from the match's packages.
    fn fact<F: Fact>(&mut self, build: BuildFn<F>);

    /// The names of the module's ids of type `I`, which `build` makes from the match's packages:
    /// what the load resolves the packages' names of `I` by.
    fn names<I: NameId + Named + 'static>(&mut self, build: NamesFn<I>)
    where
        Names<I>: Send + Sync,
        I::Scope: MatchScope;

    /// `extend`, which adds the module's part to `B`, a book or a fact of a module it builds on,
    /// as soon as `B` is built.
    fn extend<B: Send + Sync + 'static>(&mut self, extend: ExtendFn<B>);

    /// `rule`, a rule of the match's packages' data that the module reads, which the build of the
    /// books checks before it builds them, and whose error is the module's own.
    fn rule(&mut self, rule: RuleFn);

    /// `S`, a section of a data table that the module reads, by its key.
    fn section<S: Section>(&mut self);

    /// `L`, a member of an open set that the module reads, by its key.
    fn listed<L: Listed>(&mut self);

    /// `S`, the module's system sets, each with its place and its order.
    fn sets<S: ModuleSystems>(&mut self);

    /// `R`, a resource a tick fills and empties.
    fn scratch<R: Scratch>(&mut self);

    /// `R`, a resource built again from the match's state, its map or its install.
    fn cache<R: Cache>(&mut self);

    /// `P`, a timed process, whose `DueIndex` follows its units' times as the state is written.
    fn timed<P: TimedProcess>(&mut self);

    /// `R`, a tick's record for the host.
    fn report<R: Report>(&mut self);

    /// `Q`, a queue of the module's events that the mode's scripts answer by its hooks, in
    /// `phase`, after the queues of that phase the modules before it declare.
    fn mode_events<Q: ModeEvents>(&mut self, phase: EventPhase);

    /// `C`, a registry of callbacks the module calls.
    fn calls<C: Callbacks>(&mut self);

    /// `callback`, under `key`, in the registry of callbacks `C`.
    fn callback<C: Callbacks>(&mut self, key: C::Key, callback: C::Callback);

    /// `C`, a column of the script view, which `fill` fills from each unit's parts `D`.
    fn column<C: ViewColumn + Default, D: RowReads>(&mut self, fill: ColumnFill<D, C>);

    /// `P`, a part of every script call.
    fn call_extension<P: CallExtension + Default>(&mut self);

    /// `P`, a part of every script call that holds the params of its scope's calls.
    fn call_params<P: CallParams + Default>(&mut self);

    /// `C`, a part of each entity of the host `H`, a kind or every unit, which `start` makes as
    /// the entity spawns, when it gives one; a restore checks that each entity of the host holds
    /// each part its spawn would give it.
    fn part<H: HostRule + SimComponent, C: SimComponent>(
        &mut self,
        start: fn(&KindSpawn<'_, H>) -> Option<C>,
    );

    /// `tags`, the module's engine tags, which the tag book places after those declared before
    /// them: each at its number, as the module list gives the numbers.
    fn engine_tags(&mut self, tags: &'static [EngineTag]);

    /// The module's script API, which `register` binds and records.
    fn api(&mut self, register: fn(&mut ApiBuilder<'_>));

    /// The hook `H`, which a system of the module calls, of `status` (06-script-api.md, A hook is
    /// its caller's type).
    fn hook<H: HookDecl>(&mut self, status: Status);

    /// The hook `H`, planned with `planned`, a capability the release does not build.
    fn plan_hook<H: HookDecl>(&mut self, planned: PlannedCapability);

    /// `observer`, which runs as each event `E` of `B` reaches it.
    fn observer<E: EventPattern, M>(&mut self, observer: impl IntoObserverSystem<E, M>);

    /// The removals of `C`, which a system of the module reads through `Removals<C>`, recorded as
    /// each happens and aged by the tick, alike on every host.
    fn removals<C: Component>(&mut self);

    /// `system`, which the module runs out of the schedule, by the id `R` keeps.
    fn one_shot<R: OneShot, M>(&mut self, system: impl IntoSystem<R::In, R::Out, M> + 'static);

    /// `hook`, which runs as each `C` is inserted, as Bevy's component hook.
    fn on_insert<C: Component>(&mut self, hook: ComponentHook);

    /// The non-send resource `R`, which `build` makes of the world, as the install of the
    /// match's role finds it; none for a role that holds none, as a client holds no script host.
    fn non_send<R: 'static>(&mut self, build: fn(&World, &Role) -> Option<R>);

    /// The resource `R`, which the build or the module's load puts in from the books, not its
    /// install, as the build puts in the match's names and the mode's load the mode it runs.
    fn loaded<R: Resource>(&mut self);

    /// `condition`, on which every stage of the tick and its start run: once it turns false, each
    /// stage from the next on runs no system, as the match's end stops them.
    fn stages_run_if<M>(&mut self, condition: impl SystemCondition<M> + Clone);

    /// `step`, which the build runs once every system is installed, in a match that loads its
    /// map: one that starts its mode or predicts, not a test's match of rules alone.
    fn built(&mut self, step: fn(&mut World));

    /// `C`, a part the server alone computes, which every entity that holds `H` spawns with on a
    /// server's match, by Bevy's required component, its default; a client receives it from the
    /// server, or, of state only the server holds, never holds it, as it does not compute it.
    fn server_part<H: Component, C: Component + Default>(&mut self);

    /// `C`, a part every entity that holds `H` holds on every role, its default, by Bevy's
    /// required component: one that gains `H` after its spawn, as a unit gains slots, gains `C`
    /// with it.
    fn part_with<H: Component, C: Component + Default>(&mut self);
}

/// The empty bodies of the declarations a consumer does not read, each named by its method, in
/// the impl block of the trait that holds it: a consumer writes the methods it reads and one
/// list of the rest, so a new method still stops it until it reads or names it
/// (02-engine-core.md, A consumer names the declarations it ignores).
#[macro_export]
macro_rules! ignored {
    ($($method:ident),+ $(,)?) => {
        $($crate::ignored_method!($method);)+
    };
}

/// The empty body of one method of `Declarations` or of a trait above it, by its name: each
/// signature as its trait gives it, its types by their whole paths, as a macro's are read where
/// it is called.
#[doc(hidden)]
#[macro_export]
macro_rules! ignored_method {
    (component) => {
        fn component<C: ::campfire_states::Replication>(&mut self) {}
    };
    (sim_component) => {
        fn sim_component<C: ::campfire_states::Replication>(&mut self) {}
    };
    (derived) => {
        fn derived<C: ::bevy_ecs::component::Component>(&mut self) {}
    };
    (derived_sent) => {
        fn derived_sent<
            C: ::campfire_states::Replication
                + ::bevy_ecs::component::Component<Mutability = ::bevy_ecs::component::Mutable>,
        >(
            &mut self,
        ) {
        }
    };
    (resource) => {
        fn resource<R: ::campfire_sim::SimResource + Default>(&mut self) {}
    };
    (kind) => {
        fn kind<K: $crate::EntityKind>(&mut self) {}
    };
    (state) => {
        fn state<K: $crate::EntityKind, S: ::bevy_ecs::component::Component>(&mut self) {}
    };
    (own) => {
        fn own<R: ::bevy_ecs::resource::Resource>(&mut self) {}
    };
    (module) => {
        fn module(&mut self, _: Option<::campfire_sim::Capability>) {}
    };
    (require) => {
        fn require<H: ::campfire_sim::SimComponent, C: ::campfire_sim::SimComponent>(&mut self) {}
    };
    (host) => {
        fn host<C: ::campfire_sim::SimComponent, H: ::campfire_sim::HostRule>(&mut self) {}
    };
    (check) => {
        fn check<C: ::campfire_sim::SimComponent>(
            &mut self,
            _: fn(&::bevy_ecs::world::World) -> Result<(), ::campfire_sim::Breach>,
        ) {
        }
    };
    (book) => {
        fn book<B: $crate::Book>(&mut self, _: $crate::BuildFn<B>) {}
    };
    (fact) => {
        fn fact<F: $crate::Fact>(&mut self, _: $crate::BuildFn<F>) {}
    };
    (names) => {
        fn names<I: ::campfire_values::NameId + ::campfire_values::Named + 'static>(
            &mut self,
            _: $crate::NamesFn<I>,
        ) where
            ::campfire_values::Names<I>: Send + Sync,
            I::Scope: ::campfire_values::MatchScope,
        {
        }
    };
    (extend) => {
        fn extend<B: Send + Sync + 'static>(&mut self, _: $crate::ExtendFn<B>) {}
    };
    (rule) => {
        fn rule(&mut self, _: $crate::RuleFn) {}
    };
    (section) => {
        fn section<S: $crate::Section>(&mut self) {}
    };
    (listed) => {
        fn listed<L: $crate::Listed>(&mut self) {}
    };
    (sets) => {
        fn sets<S: $crate::ModuleSystems>(&mut self) {}
    };
    (scratch) => {
        fn scratch<R: $crate::Scratch>(&mut self) {}
    };
    (cache) => {
        fn cache<R: $crate::Cache>(&mut self) {}
    };
    (timed) => {
        fn timed<P: ::campfire_sim::TimedProcess>(&mut self) {}
    };
    (report) => {
        fn report<R: $crate::Report>(&mut self) {}
    };
    (mode_events) => {
        fn mode_events<Q: ::campfire_script::ModeEvents>(
            &mut self,
            _: ::campfire_script::EventPhase,
        ) {
        }
    };
    (calls) => {
        fn calls<C: $crate::Callbacks>(&mut self) {}
    };
    (callback) => {
        fn callback<C: $crate::Callbacks>(&mut self, _: C::Key, _: C::Callback) {}
    };
    (column) => {
        fn column<C: ::campfire_script::ViewColumn + Default, D: ::campfire_script::RowReads>(
            &mut self,
            _: $crate::ColumnFill<D, C>,
        ) {
        }
    };
    (call_extension) => {
        fn call_extension<P: ::campfire_script::CallExtension + Default>(&mut self) {}
    };
    (call_params) => {
        fn call_params<P: ::campfire_script::CallParams + Default>(&mut self) {}
    };
    (part) => {
        fn part<
            H: ::campfire_sim::HostRule + ::campfire_sim::SimComponent,
            C: ::campfire_sim::SimComponent,
        >(
            &mut self,
            _: fn(&$crate::KindSpawn<'_, H>) -> Option<C>,
        ) {
        }
    };
    (engine_tags) => {
        fn engine_tags(&mut self, _: &'static [::campfire_values::EngineTag]) {}
    };
    (api) => {
        fn api(&mut self, _: fn(&mut ::campfire_script::ApiBuilder<'_>)) {}
    };
    (hook) => {
        fn hook<H: ::campfire_script::HookDecl>(&mut self, _: ::campfire_script::Status) {}
    };
    (plan_hook) => {
        fn plan_hook<H: ::campfire_script::HookDecl>(
            &mut self,
            _: ::campfire_script::PlannedCapability,
        ) {
        }
    };
    (observer) => {
        fn observer<E: ::bevy_ecs::event::EventPattern, M>(
            &mut self,
            _: impl ::bevy_ecs::system::IntoObserverSystem<E, M>,
        ) {
        }
    };
    (removals) => {
        fn removals<C: ::bevy_ecs::component::Component>(&mut self) {}
    };
    (one_shot) => {
        fn one_shot<R: $crate::OneShot, M>(
            &mut self,
            _: impl ::bevy_ecs::system::IntoSystem<R::In, R::Out, M> + 'static,
        ) {
        }
    };
    (on_insert) => {
        fn on_insert<C: ::bevy_ecs::component::Component>(
            &mut self,
            _: ::bevy_ecs::lifecycle::ComponentHook,
        ) {
        }
    };
    (non_send) => {
        fn non_send<R: 'static>(
            &mut self,
            _: fn(&::bevy_ecs::world::World, &$crate::Role) -> Option<R>,
        ) {
        }
    };
    (loaded) => {
        fn loaded<R: ::bevy_ecs::resource::Resource>(&mut self) {}
    };
    (stages_run_if) => {
        fn stages_run_if<M>(&mut self, _: impl ::bevy_ecs::schedule::SystemCondition<M> + Clone) {}
    };
    (built) => {
        fn built(&mut self, _: fn(&mut ::bevy_ecs::world::World)) {}
    };
    (server_part) => {
        fn server_part<
            H: ::bevy_ecs::component::Component,
            C: ::bevy_ecs::component::Component + Default,
        >(
            &mut self,
        ) {
        }
    };
    (part_with) => {
        fn part_with<
            H: ::bevy_ecs::component::Component,
            C: ::bevy_ecs::component::Component + Default,
        >(
            &mut self,
        ) {
        }
    };
}

#[cfg(test)]
mod tests {
    use campfire_sim::OwnResources;
    use campfire_states::StateTypes;

    use crate::declarations::Declarations;
    use crate::kind_visitor::KindVisitor;

    /// A consumer that reads nothing: it names every method of the four traits, so a method with
    /// no arm of `ignored_method!`, or an arm whose signature is not its trait's, fails the build.
    #[derive(Debug)]
    struct ReadsNothing;

    impl StateTypes for ReadsNothing {
        ignored!(component, sim_component, derived, derived_sent, resource);
    }

    impl KindVisitor for ReadsNothing {
        ignored!(kind, state);
    }

    impl OwnResources for ReadsNothing {
        ignored!(own);
    }

    impl Declarations for ReadsNothing {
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
            section,
            listed,
            sets,
            scratch,
            cache,
            timed,
            report,
            mode_events,
            calls,
            callback,
            column,
            call_extension,
            call_params,
            part,
            engine_tags,
            api,
            hook,
            plan_hook,
            observer,
            removals,
            one_shot,
            on_insert,
            non_send,
            loaded,
            stages_run_if,
            built,
            server_part,
            part_with,
        );
    }

    #[test]
    fn a_consumer_that_reads_nothing_names_every_declaration() {
        // The type builds, which is the check: each of the 44 methods has its arm.
        fn reads<D: Declarations>(_: &D) {}
        reads(&ReadsNothing);
    }
}
