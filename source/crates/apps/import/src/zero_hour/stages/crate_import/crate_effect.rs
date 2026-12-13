use campfire_common::DeclaredName;
use campfire_values::{Number, TagFilterData};
use serde::Serialize;

/// A listed effect of a crate's action as the mode's data writes it, `{ <effect>, to }`: its
/// effect, on the acting unit, `to = "source"`, the dead unit of a drop, the taker of a pickup and
/// a pilot that enters, or on the unit its list reached, the vehicle a pilot enters
/// (04-capabilities/interaction.md, The taker acts).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct CrateEffect {
    #[serde(flatten)]
    effect: CrateOutcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    to: Option<&'static str>,
}

/// An effect a crate's action lists, by its key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum CrateOutcome {
    Spawn {
        unit_type: DeclaredName,
        #[serde(skip_serializing_if = "Option::is_none")]
        team: Option<DeclaredName>,
        #[serde(skip_serializing_if = "Option::is_none")]
        duration_ms: Option<Number>,
        #[serde(skip_serializing_if = "Option::is_none")]
        duration_ms_max: Option<Number>,
    },
    Resource {
        name: DeclaredName,
        amount: Number,
        #[serde(skip_serializing_if = "Option::is_none")]
        amount_max: Option<Number>,
    },
    Xp {
        track: DeclaredName,
        levels: Number,
    },
    Modifier {
        id: DeclaredName,
    },
    Purge {
        tag: DeclaredName,
    },
    First(Vec<EffectCase>),
    #[expect(
        clippy::empty_enum_variants_with_brackets,
        reason = "serde writes a variant of braces as a table, as the effect's data reads it"
    )]
    Remove {},
}

/// A case of a `first`: the tags its unit holds, its chance, 1 when none, and its list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct EffectCase {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) when: Option<TagFilterData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) chance: Option<Number>,
    pub(super) then: Vec<CrateEffect>,
}

impl CrateOutcome {
    /// A level on `track`, as `gainExpForLevel` gives one.
    pub(super) fn level(track: &DeclaredName) -> Self {
        Self::Xp {
            track: track.clone(),
            levels: Number::from(1_i64),
        }
    }
}

impl CrateEffect {
    /// `effect` on the acting unit.
    pub(super) const fn on_source(effect: CrateOutcome) -> Self {
        Self {
            effect,
            to: Some("source"),
        }
    }

    /// `effect` on the unit its list reached.
    pub(super) const fn on_reached(effect: CrateOutcome) -> Self {
        Self { effect, to: None }
    }
}
