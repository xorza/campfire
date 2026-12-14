use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_math::Distance;
use campfire_script::{ApiVersion, Status};
use campfire_script::{DataSection, DataTable};
use campfire_values::{AnyOf, FilterData};
use serde::{Deserialize, Deserializer};

/// A unit type's `area` section, which makes its units areas: they reach the units any filter of
/// `affects` selects, `enemies` by default (04-capabilities/actions.md, An area may affect by any
/// of its filters), whose bodies come within `radius` meters, once `delay_ms` after they land; they
/// last `duration_ms`, and hold the modifiers `inside` names on the units inside meanwhile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AreaData {
    pub radius: Distance,
    pub delay_ms: u64,
    pub duration_ms: u64,
    pub affects: Option<AnyOf<FilterData>>,
    pub inside: AreaInsideData,
}

/// The modifiers of its package an area holds on the units inside it: on its source, on the
/// source's other allies, and on the units that may be attacked.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaInsideData {
    #[serde(rename = "self")]
    pub caster: Option<DeclaredName>,
    pub allies: Option<DeclaredName>,
    pub enemies: Option<DeclaredName>,
}

impl AreaInsideData {
    /// The ids of the modifiers it names.
    pub fn modifiers(&self) -> impl Iterator<Item = &DeclaredName> + '_ {
        [&self.caster, &self.allies, &self.enemies]
            .into_iter()
            .flatten()
    }
}

/// Data is untrusted, so a negative radius fails to read, by its type.
impl<'de> Deserialize<'de> for AreaData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            radius: Distance,
            #[serde(default)]
            delay_ms: u64,
            #[serde(default)]
            duration_ms: u64,
            affects: Option<AnyOf<FilterData>>,
            #[serde(default)]
            inside: AreaInsideData,
        }
        let fields = Fields::deserialize(deserializer)?;
        Ok(Self {
            radius: fields.radius,
            delay_ms: fields.delay_ms,
            duration_ms: fields.duration_ms,
            affects: fields.affects,
            inside: fields.inside,
        })
    }
}

impl DataSection for AreaData {
    const TABLE: DataTable = DataTable::new("A unit type's `area`");
}

impl DataSection for AreaInsideData {
    const TABLE: DataTable = DataTable::new("An area's `inside`");
}

impl Section for AreaData {
    const TABLE: SectionTable = SectionTable::DeliveryType;
    const KEY: &'static str = "area";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}

#[cfg(test)]
mod tests {
    use campfire_codec::Toml;

    use super::*;

    #[test]
    fn an_area_reads_only_with_a_radius_that_is_not_negative() {
        let read = |text: &str| Toml::parse::<AreaData>(text);
        assert_eq!(
            read("radius = 0").unwrap(),
            AreaData {
                radius: Distance::ZERO,
                delay_ms: 0,
                duration_ms: 0,
                affects: None,
                inside: AreaInsideData::default(),
            }
        );
        for refused in ["radius = -1", "radius = \"-0.5\""] {
            let message = read(refused).unwrap_err().message().to_owned();
            assert!(
                message.starts_with("a distance is a number from 0"),
                "{refused}: {message}"
            );
        }
    }
}
