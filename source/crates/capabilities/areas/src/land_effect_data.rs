use campfire_actions::{
    ActionTarget, EffectData, EffectError, EffectResolveCx, EffectRuleCx, EffectTo, LaunchId,
    LaunchLists, ListedAt, ListedEffect, ListedEffects, ListedSpec,
};
use campfire_codec::{TomlError, TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_declarations::{BookError, Listed, ReadValue, SectionReaders};
use campfire_deliveries::Delivering;
use campfire_geometry::Metric;
use campfire_script::{ApiBuilder, CallError, Frame, View};
use campfire_script::{ApiVersion, Status};
use campfire_sim::Capability;
use campfire_values::{Named, Number, TypeScope, UnitType};
use serde::Deserialize;

use crate::area_data::AreaData;
use crate::areas_effect::AreasEffect;
use crate::error::AreaDeliveryError;

/// `land = { area, on_hit, on_end }`: an area of the type `area` of the action's package, a
/// type of the area section, which runs its own lists: `on_hit` on each unit it hits, which it
/// reaches, and `on_end` as it ends, which reaches none.
#[derive(Debug)]
pub struct LandEffectData {
    pub area: DeclaredName,
    pub lists: LaunchLists,
}

/// A listed landing: its area type, and the lists it runs, as the book of lists holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LandEffectSpec {
    area: UnitType,
    launch: LaunchId,
}

/// The fields of a landing's table beside its lists.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LandFields {
    area: DeclaredName,
}

/// Its lists read with the release's readers, which read their effects.
impl ReadValue for LandEffectData {
    fn read_value(value: TomlValue, readers: &SectionReaders) -> Result<Self, TomlError> {
        let mut table = value.read::<TomlTable>()?;
        let lists = LaunchLists::take(&mut table, readers)?;
        let LandFields { area } = table.read()?;
        Ok(Self { area, lists })
    }

    /// None: a landing is a member of an action's list, which no mode's default gives.
    fn fields() -> &'static [&'static str] {
        &[]
    }
}

impl Listed for LandEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "land";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for LandEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Areas)
    }

    fn numbers(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn durations(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn counts(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn modifier(&self) -> Option<&DeclaredName> {
        None
    }

    fn held(&self) -> Vec<&EffectData> {
        self.lists.effects().collect()
    }

    fn takes_point(&self) -> bool {
        true
    }

    fn rule(&self, cx: &dyn EffectRuleCx) -> Result<(), BookError> {
        let Some(area) = cx.package_type(&self.area) else {
            return Err(cx.unknown(UnitType::NAMES, &self.area));
        };
        if area.section::<AreaData>().is_none() {
            return Err(cx.at().rule(AreaDeliveryError::NotArea(self.area.clone())));
        }
        cx.lists(&self.lists)
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Box<dyn ListedSpec>, EffectError> {
        let scope = TypeScope::of_package(cx.names().package());
        let area = cx
            .names()
            .try_named::<UnitType>((scope, self.area.as_str()))?;
        Ok(Box::new(LandEffectSpec {
            area,
            launch: cx.launch(&self.lists)?,
        }))
    }
}

impl ListedSpec for LandEffectSpec {
    /// Queues an area of its type, of the call's action at its rank from its acting unit, which
    /// runs the launch's lists, at the point its list reached, or where the unit it applies to
    /// stands as `view` reads it, on the ground under it on a planar map, whose area reaches by the
    /// ground alone; none when that unit is gone (04-capabilities/actions.md, A landing may land at
    /// a point).
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        let (Some(source), Some(action)) = (frame.running().acting(), frame.running().action())
        else {
            unreachable!("a list runs for its action's acting unit")
        };
        // A unit gone, as a source despawned while its delivery flew, has no place: its area
        // lands nothing, as one whose source is gone does.
        let position = match (at.to, at.reached) {
            (EffectTo::Reached, ActionTarget::Point(point)) => point,
            _ => match view.row(at.unit()) {
                Some(row) => row.position,
                None => return Ok(()),
            },
        };
        let by = Delivering {
            source,
            action,
            rank: frame.running().rank(),
            start: frame.running().start(),
            launch: Some(self.launch),
        };
        let position = match view.metric() {
            Metric::Planar => position.ground(),
            Metric::Spatial => position,
        };
        frame.queue(AreasEffect {
            id: None,
            by,
            unit_type: self.area,
            position,
        });
        Ok(())
    }
}
