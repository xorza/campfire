use std::any::Any;

use campfire_actions::{
    ActionData, ActionKind, ActionsData, SlotClaim, SlotClaims, SpawnEffectData, Targeting,
    TypeSlotsData,
};
use campfire_declarations::{BookCx, BookError, BookPlace, Section, SourceKind};
use campfire_math::Vec3;
use campfire_sim::Capability;
use campfire_values::{PackageIndex, TypeScope};

use crate::Interaction;
use crate::enter_data::{EnterData, FireData};
use crate::error::{EnterError, InsideError, PickupError, UseError};
use crate::pickup_data::PickupData;
use crate::rides_data::RidesData;
use crate::use_data::TypeUsesData;
use crate::uses_data::UsesData;

impl Interaction {
    /// Claims the use slot of each unit type that holds uses, of its slot kind, as its objects'
    /// uses and its containers' entries fill it.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "a book's builder and an extension take the build's signature"
    )]
    pub(crate) fn claim_slots(cx: &BookCx<'_>, claims: &mut SlotClaims) -> Result<(), BookError> {
        for unit in cx.types() {
            if let Some(uses) = unit.data.section::<UsesData>() {
                claims.0.push(SlotClaim {
                    unit_type: unit.unit_type,
                    kind: uses.kind.clone(),
                    slots: 1,
                    by: Capability::Interaction,
                });
            }
        }
        Ok(())
    }

    /// The rule of the uses and the entries: each use of a `use` section names an action of its
    /// package of the `use` kind, and each `enter` section one of the `enter` kind, of a capacity,
    /// whose payload rides in it, whose fire points and exit paths lie within a place's bound, 256
    /// paths at most, and whose work aims at nothing and runs no script; a type that rides uses;
    /// no unit type's slots and no loadout name a use or an entry, as each runs only from its
    /// object; and each aims at a unit its filter selects. A name the package does not have is the
    /// books' problem.
    pub(crate) fn rule(cx: &BookCx<'_>) -> Result<(), BookError> {
        let kind = |package, id| {
            let actions = cx.package(package).content.get::<ActionsData>();
            let action = actions.and_then(|actions| actions.0.get(id));
            action.map(ActionData::kind)
        };
        for unit in cx.types() {
            let at = || BookPlace::UnitType(unit.place());
            let uses = unit.data.section::<TypeUsesData>().into_iter();
            for usable in uses.flat_map(|uses| &uses.0) {
                let used = kind(unit.package, &usable.action);
                if used.is_some_and(|used| used != ActionKind::Use) {
                    let problem = UseError::NotUse(usable.action.clone());
                    return Err(BookError::rule(unit.package, at(), problem));
                }
            }
            if let Some(enter) = unit.data.section::<EnterData>() {
                let entered = kind(unit.package, &enter.action);
                if entered.is_some_and(|entered| entered != ActionKind::Enter) {
                    let problem = EnterError::NotEnter(enter.action.clone());
                    return Err(BookError::rule(unit.package, at(), problem));
                }
                Self::enter_rule(cx, unit.package, enter)
                    .map_err(|problem| BookError::rule(unit.package, at(), problem))?;
            }
            if unit.data.section::<RidesData>().is_some()
                && unit.data.section::<UsesData>().is_none()
            {
                let problem = EnterError::RidesWithoutUses;
                return Err(BookError::rule(unit.package, at(), problem));
            }
            let slots = unit.data.section::<TypeSlotsData>().into_iter();
            for id in slots.flat_map(|slots| slots.0.values()).flatten() {
                match kind(unit.package, id) {
                    Some(ActionKind::Use) => {
                        let problem = UseError::Named(id.clone());
                        return Err(BookError::rule(unit.package, at(), problem));
                    }
                    Some(ActionKind::Enter) => {
                        let problem = EnterError::Named(id.clone());
                        return Err(BookError::rule(unit.package, at(), problem));
                    }
                    _ => {}
                }
            }
        }
        // An entry and a use aim at a unit, and no loadout declares one, as a loadout's actions
        // are a hero's.
        for (package, source) in cx.packages() {
            let actions = source.content.get::<ActionsData>().into_iter();
            let objects = actions
                .flat_map(|actions| &actions.0)
                .filter(|(_, action)| matches!(action.kind(), ActionKind::Use | ActionKind::Enter));
            for (id, action) in objects {
                let aims = matches!(action.keys.targeting, Targeting::Unit(_));
                let loadout = matches!(source.kind, SourceKind::Loadout);
                let at = BookPlace::Entry {
                    table: ActionsData::KEY,
                    name: id.clone(),
                };
                let error = match (action.kind(), aims, loadout) {
                    (_, true, false) => continue,
                    (ActionKind::Use, false, _) => BookError::rule(package, at, UseError::Aims),
                    (ActionKind::Use, true, true) => {
                        BookError::rule(package, at, UseError::Named(id.clone()))
                    }
                    (_, false, _) => BookError::rule(package, at, EnterError::Aims),
                    (_, true, true) => BookError::rule(package, at, EnterError::Named(id.clone())),
                };
                return Err(error);
            }
        }
        Ok(())
    }

    /// The rule of the pickups: each `pickup` section names an action of its package of the
    /// `pickup` kind, which the actions' rule keeps out of slots and loadouts. A name the package
    /// does not have is the books' problem (04-capabilities/interaction.md, The taker
    /// acts).
    pub(crate) fn pickups_rule(cx: &BookCx<'_>) -> Result<(), BookError> {
        let kind = |package, id| {
            let actions = cx.package(package).content.get::<ActionsData>();
            let action = actions.and_then(|actions| actions.0.get(id));
            action.map(ActionData::kind)
        };
        for unit in cx.types() {
            let at = || BookPlace::UnitType(unit.place());
            if let Some(pickup) = unit.data.section::<PickupData>() {
                let kind = kind(unit.package, &pickup.action);
                if kind.is_some_and(|kind| kind != ActionKind::Pickup) {
                    let problem = PickupError::NotPickup(pickup.action.clone());
                    return Err(BookError::rule(unit.package, at(), problem));
                }
            }
        }
        Ok(())
    }

    /// The rule of every spawn's `inside`: a unit type of its package with an `enter` section,
    /// whose room holds the spawn's unit, which rides, beside its payload
    /// (strikes-from-the-air.md, A parachute is a flying container).
    pub(crate) fn insides_rule(cx: &BookCx<'_>) -> Result<(), BookError> {
        for (package, source) in cx.packages() {
            let Some(actions) = source.content.get::<ActionsData>() else {
                continue;
            };
            for (id, action) in &actions.0 {
                for effect in action.effects() {
                    let spawn = (&*effect.does as &dyn Any).downcast_ref::<SpawnEffectData>();
                    let Some((spawn, inside)) =
                        spawn.and_then(|spawn| Some((spawn, spawn.inside.as_ref()?)))
                    else {
                        continue;
                    };
                    let at = || BookPlace::Entry {
                        table: ActionsData::KEY,
                        name: id.clone(),
                    };
                    let container = source.units.get(&inside.unit_type);
                    let Some(enter) = container.and_then(|unit| unit.section::<EnterData>()) else {
                        let problem = InsideError::NotContainer(inside.unit_type.clone());
                        return Err(BookError::rule(package, at(), problem));
                    };
                    let scope = TypeScope::of_package(package);
                    let riders = enter
                        .payload
                        .iter()
                        .map(|each| (each.unit.as_str(), each.count))
                        .chain([(spawn.unit_type.as_str(), 1)]);
                    if Self::room(cx, scope, enter, riders).is_none() {
                        let problem = InsideError::NoRoom(inside.unit_type.clone());
                        return Err(BookError::rule(package, at(), problem));
                    }
                }
            }
        }
        Ok(())
    }

    /// The rule of an `enter` section of `package`: a capacity, fire points within a place's
    /// bound and no more than a rider's point holds, and a payload of types that ride, which its
    /// room holds.
    fn enter_rule(
        cx: &BookCx<'_>,
        package: PackageIndex,
        enter: &EnterData,
    ) -> Result<(), EnterError> {
        if enter.capacity == 0 {
            return Err(EnterError::NoCapacity);
        }
        // A rider out of the world is no unit the scripts see, so its work aims at none of them
        // and runs no script (04-capabilities/interaction.md, A rider may work inside).
        let actions = cx.package(package).content.get::<ActionsData>();
        for work in &enter.work {
            let action = actions.and_then(|actions| actions.0.get(&work.action));
            let scripted = action.is_some_and(|action| {
                action.keys.script.is_some() || !matches!(action.keys.targeting, Targeting::None)
            });
            if scripted {
                return Err(EnterError::Work(work.action.clone()));
            }
        }
        let bound = Vec3::BOUND.to_bits().unsigned_abs();
        if let FireData::Points(points) = &enter.fire
            && (points.len() > usize::from(u8::MAX) + 1
                || points
                    .iter()
                    .flatten()
                    .any(|at| at.to_bits().unsigned_abs() > bound))
        {
            return Err(EnterError::FirePoint);
        }
        let paths = &enter.exit_paths;
        if paths.len() > usize::from(u8::MAX) + 1
            || paths
                .iter()
                .flat_map(|path| [path.start, path.end])
                .flatten()
                .any(|at| at.to_bits().unsigned_abs() > bound)
        {
            return Err(EnterError::ExitPath);
        }
        let scope = TypeScope::of_package(package);
        let payload = enter
            .payload
            .iter()
            .map(|each| (each.unit.as_str(), each.count));
        Self::room(cx, scope, enter, payload).ok_or(EnterError::Payload)?;
        Ok(())
    }

    /// The room `riders`, each a type of `scope` by its name and a count, take in a container of
    /// `enter`; none when one does not ride or they pass its capacity. A type the match lacks takes
    /// none, as the load names it apart.
    fn room<'n>(
        cx: &BookCx<'_>,
        scope: TypeScope,
        enter: &EnterData,
        riders: impl IntoIterator<Item = (&'n str, u32)>,
    ) -> Option<u64> {
        let mut room = 0_u64;
        for (name, count) in riders {
            let Some(unit_type) = cx.type_named(scope, name) else {
                continue;
            };
            let rides = cx.type_of(unit_type).data.section::<RidesData>()?;
            let each = enter.counts.room_of(rides.size.get());
            room = room
                .checked_add(u64::from(each) * u64::from(count))
                .filter(|&room| room <= u64::from(enter.capacity))?;
        }
        Some(room)
    }
}
