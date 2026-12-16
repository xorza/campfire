use std::collections::BTreeMap;

use campfire_common::DeclaredName;
use campfire_production::RebuildData;

use crate::zero_hour::error::NameClash;
use crate::zero_hour::format::ini::object_ini::ini_hole_expose::IniHoleExpose;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::hole_drop_cause::HoleDropCause;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::production_cx::ProductionCx;
use crate::zero_hour::stages::production_import::{ImportedAction, MadeSection};
use crate::zero_hour::types::additions::{Additions, TypeAdditions};
use crate::zero_hour::types::import_names::{NamedObject, PlannedType};
use crate::zero_hour::types::stores::Stores;

/// A hole the import makes of a building's `RebuildHoleExposeDie`, and the building it rebuilds
/// (04-capabilities/production.md, A hole rebuilds its building).
#[derive(Debug, Clone)]
pub(super) struct HoleRebuild<'r> {
    hole: NamedObject<'r>,
    building: NamedObject<'r>,
}

impl<'r> HoleRebuild<'r> {
    /// The hole `building` leaves, admitted to `cx`'s names, so production visits it as it
    /// visits a type a button makes; none for a building of no `RebuildHoleExposeDie`, or whose
    /// hole the objects lack or gives no unit type, which combat drops as it converts the death
    /// that leaves it. An error for a hole's name another object took.
    pub(super) fn admit(
        cx: &mut ProductionCx<'r, '_>,
        building: &NamedObject<'r>,
    ) -> Result<Option<Self>, NameClash> {
        if building.object.hole_expose().is_none() {
            return Ok(None);
        }
        let name = IniHoleExpose::hole_of(&building.object.name);
        let planned =
            (cx.rules.objects.named(&name)).and_then(|hole| PlannedType::of(hole, cx.rules).ok());
        let Some(planned) = planned else {
            return Ok(None);
        };
        let hole = cx.names.admit(planned)?;
        let hole = NamedObject {
            name: hole.name.clone(),
            object: hole.object,
        };
        Ok(Some(Self {
            hole,
            building: building.clone(),
        }))
    }

    /// Gives its hole the `rebuild` of its building, in the additions of `stores`, or what drops
    /// it to their losses, under the building's object's name. `actions` are production's, which
    /// the additions' commands name.
    pub(super) fn convert(
        &self,
        actions: &BTreeMap<DeclaredName, ImportedAction>,
        rules: &ZeroHourRules,
        stores: &mut Stores,
    ) {
        match self.rebuild(actions, rules, &stores.additions) {
            Ok(rebuild) => stores.additions.type_mut(&self.hole.name).rebuild = Some(rebuild),
            Err(cause) => (stores.losses).drop(Dropped::of(&self.building.object.name, cause)),
        }
    }

    /// Its rebuild: by its hole's `RebuildHoleBehavior`'s worker, when its command set builds the
    /// building, or else by the one type that constructs and whose set does, as `construct`
    /// builds a rebuild of no button, its delay the frames the behavior counts down
    /// (09-zero-hour.md, A hole's builder builds its building); or why it drops.
    fn rebuild(
        &self,
        actions: &BTreeMap<DeclaredName, ImportedAction>,
        rules: &ZeroHourRules,
        additions: &Additions,
    ) -> Result<RebuildData, HoleDropCause> {
        let behavior = (self.hole.object.rebuild_hole()).ok_or(HoleDropCause::NoWorker)?;
        let delay_ms = game_time::of_count(behavior.worker_delay_ms)
            .ok()
            .filter(|&ms| ms > 0)
            .and_then(|ms| u32::try_from(ms).ok())
            .ok_or(HoleDropCause::NoWorker)?;
        let worker = (behavior.worker.as_deref())
            .and_then(|worker| rules.objects.named(worker))
            .and_then(|worker| TypeName::of(worker).ok())
            .ok_or(HoleDropCause::NoWorker)?;
        let building = self.building.name.declared();
        let builds = |added: &TypeAdditions| {
            added.commands.iter().any(|command| {
                actions
                    .get(command)
                    .is_some_and(|action| match &action.made {
                        MadeSection::Build(build) => build.unit_type == *building,
                        _ => false,
                    })
            })
        };
        let builders: Vec<TypeName> = (rules.objects.objects())
            .filter(|object| object.constructs())
            .filter_map(|object| TypeName::of(object).ok())
            .filter(|name| additions.get(name).is_some_and(builds))
            .collect();
        let builder = if builders.contains(&worker) {
            &worker
        } else if let [only] = builders.as_slice() {
            only
        } else {
            return Err(HoleDropCause::NoBuilder);
        };
        Ok(RebuildData {
            unit_type: building.clone(),
            builder: builder.declared().clone(),
            delay_ms,
        })
    }
}
