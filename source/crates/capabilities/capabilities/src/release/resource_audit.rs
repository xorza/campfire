use std::any::{TypeId, type_name};
use std::fmt::Debug;

use bevy_ecs::component::Component;
use bevy_ecs::message::Messages;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::IntoSystem;
use bevy_ecs::world::World;
use campfire_declarations::{
    Book, BuildFn, Cache, Callbacks, CapabilitySet, Declarations, EntityKind, EntityParts,
    KindSpawn, KindVisitor, OneShot, Report, Role, Scratch, SpawnParts, ignored,
};
use campfire_mode::ModeWorld;
use campfire_sim::{
    DueIndex, HostRule, OwnResources, Removed, SimComponent, SimResource, TimedProcess,
};
use campfire_states::StateTypes;
use campfire_units::EntityKinds;

use crate::release::Release;

/// A scratch resource, by its name, and whether a world holds it clear.
#[derive(Debug, Clone, Copy)]
struct ScratchCheck {
    name: &'static str,
    clear: fn(&World) -> bool,
}

/// The consumer that gathers every resource the modules declare, of every kind, and the parts of
/// each kind the installer sets up, so the resource audit finds a resource none names.
#[derive(Debug, Default)]
pub(super) struct DeclaredResources {
    ids: Vec<TypeId>,
    scratch: Vec<ScratchCheck>,
}

impl DeclaredResources {
    /// The resources of `world`, a match of `set`, that no declaration names, those of `host`
    /// aside, then, while the match runs, each scratch
    /// resource not clear, each by its name.
    pub(super) fn audit(set: CapabilitySet, world: &World, host: &[TypeId]) -> Vec<String> {
        let mut declared = Self::default();
        Release::declare(set, &mut declared);
        declared.ids.extend(host);
        // Bevy's walk of the resources leaves the non-send ones out, which its storage lists.
        let components = world.components();
        let non_sends = world
            .storages()
            .non_sends
            .iter()
            .filter(|(_, data)| data.is_present())
            .filter_map(|(id, _)| components.get_info(id));
        let mut unlisted: Vec<String> = world
            .iter_resources()
            .map(|(_, info, _)| info)
            .chain(non_sends)
            .filter(|info| info.type_id().is_none_or(|id| !declared.ids.contains(&id)))
            .map(|info| info.name().to_string())
            .collect();
        unlisted.sort_unstable();
        if world.match_end().is_some() {
            return unlisted;
        }
        unlisted.extend(
            declared
                .scratch
                .iter()
                .filter(|check| !(check.clear)(world))
                .map(|check| format!("{} is not clear", check.name)),
        );
        unlisted
    }
}

impl StateTypes for DeclaredResources {
    fn resource<R: SimResource + Default>(&mut self) {
        self.ids.push(TypeId::of::<R>());
    }

    ignored!(component, sim_component, derived, derived_sent);
}

impl KindVisitor for DeclaredResources {
    fn kind<K: EntityKind>(&mut self) {
        self.ids.push(TypeId::of::<EntityKinds>());
    }

    ignored!(state);
}

impl Declarations for DeclaredResources {
    fn book<B: Book>(&mut self, _: BuildFn<B>) {
        self.ids.push(TypeId::of::<B>());
    }

    fn scratch<R: Scratch>(&mut self) {
        self.ids.push(TypeId::of::<R>());
        self.scratch.push(ScratchCheck {
            name: type_name::<R>(),
            clear: |world| world.get_resource::<R>().is_none_or(R::is_clear),
        });
    }

    fn cache<R: Cache>(&mut self) {
        self.ids.push(TypeId::of::<R>());
    }

    fn timed<P: TimedProcess>(&mut self) {
        self.ids.push(TypeId::of::<DueIndex<P>>());
    }

    fn report<R: Report>(&mut self) {
        self.ids.push(TypeId::of::<R>());
    }

    fn calls<C: Callbacks>(&mut self) {
        self.ids.push(TypeId::of::<C>());
    }

    fn callback<C: Callbacks>(&mut self, _: C::Key, _: C::Callback) {
        self.ids.push(TypeId::of::<C>());
    }

    fn part<H: HostRule + SimComponent, C: SimComponent>(
        &mut self,
        _: fn(&KindSpawn<'_, H>) -> Option<C>,
    ) {
        self.ids.push(TypeId::of::<EntityParts<H>>());
        self.ids.push(TypeId::of::<SpawnParts>());
    }

    fn removals<C: Component>(&mut self) {
        self.ids.push(TypeId::of::<Messages<Removed<C>>>());
    }

    fn one_shot<R: OneShot, M>(&mut self, _: impl IntoSystem<R::In, R::Out, M> + 'static) {
        self.ids.push(TypeId::of::<R>());
    }

    fn non_send<R: 'static>(&mut self, _: fn(&World, &Role) -> Option<R>) {
        self.ids.push(TypeId::of::<R>());
    }

    fn loaded<R: Resource>(&mut self) {
        self.ids.push(TypeId::of::<R>());
    }

    fn package_data<R: Resource + Default>(&mut self) {
        self.ids.push(TypeId::of::<R>());
    }

    ignored!(
        module,
        require,
        host,
        check,
        fact,
        names,
        extend,
        rule,
        section,
        listed,
        sets,
        mode_events,
        column,
        call_extension,
        call_params,
        engine_tags,
        api,
        hook,
        plan_hook,
        observer,
        on_insert,
        stages_run_if,
        server_part,
        part_with,
    );
}

impl OwnResources for DeclaredResources {
    fn own<R: Resource>(&mut self) {
        self.ids.push(TypeId::of::<R>());
    }
}
