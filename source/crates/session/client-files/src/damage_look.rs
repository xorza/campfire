use std::num::NonZeroU8;

use campfire_common::DeclaredName;
use campfire_math::Num;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

/// What a unit's look plays by its damage (02-engine-core.md, A look plays effects by its unit's
/// damage): the stages its life passes through, from the least hurt, each with the effects it
/// plays; and the systems it spreads over its models' nodes, each from its start, as its stage
/// changes and as the tag it tests changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DamageLook {
    stages: Vec<DamageStage>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    spreads: Vec<NodeSpread>,
}

/// A stage of a unit's life: of a life above `above` of its most, the first stage of its look's
/// whose share its life is above, none for the last, which holds the life below all of them, and
/// the effects it plays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DamageStage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub above: Option<Num>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<StageEffect>,
}

/// An effect of a stage: what it plays, where, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageEffect {
    pub play: StagePlay,
    pub at: StagePlace,
    pub when: StageWhen,
}

/// What a stage's effect plays, by its name in the effects file: a list, at its place, or a
/// system, which stands at its place on its unit until its stage ends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum StagePlay {
    List(DeclaredName),
    System(DeclaredName),
}

/// Where a stage's effect plays: at an offset in metres of its unit's drawing, on the axes of a
/// wreck's offset; at the node of a name of the models its drawing shows, the first that holds
/// one, or at its unit; or at one drawn of the nodes of the names `AnyOf` lists, each model's
/// taken in order up to the first it lacks, or at its unit for none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum StagePlace {
    Unit([Num; 3]),
    Node(String),
    AnyOf(Vec<String>),
}

/// When a stage's effect plays: as its unit's life falls into the stage from one less hurt; once
/// a delay drawn between two times in milliseconds after the stage starts; or after each such
/// delay, each drawn anew.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum StageWhen {
    Falls,
    After { delay_ms: [u32; 2] },
    Every { delay_ms: [u32; 2] },
}

/// A system a look spreads over its models' nodes: at most `most` of it, each at a node drawn
/// once of the nodes of the names `nodes` lists, each model's taken in order up to the first it
/// lacks, while its unit holds or lacks a tag, or always for none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeSpread {
    pub system: DeclaredName,
    pub nodes: Vec<String>,
    pub most: NonZeroU8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<TagWhen>,
}

/// A test of a unit's tag: that it holds the tag, or that it lacks it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum TagWhen {
    Holds(DeclaredName),
    Lacks(DeclaredName),
}

impl DamageLook {
    /// The most names a list of nodes holds, as the original takes at most 32 bones of a name
    /// (`TransitionDamageFX`'s `MAX_BONES`).
    pub const MOST_LISTED: usize = 32;

    /// The most names of nodes a look's damage names, past which a model's names would pass the
    /// 256 a look's model holds.
    pub const MOST_NODES: usize = 128;

    /// The most systems a look spreads, which a client tells apart by a bit of a word each.
    pub const MOST_SPREADS: usize = 64;

    /// The look of `stages` and `spreads`; none unless the stages are some, each but the last of
    /// a share from 0 below 1, below the one before, and the last of none; no effect of the first
    /// stage plays as a life falls into it, which none does; each delay's least is at most its
    /// most; each list of nodes holds from 1 to `MOST_LISTED` names, no name empty; the spreads
    /// are at most `MOST_SPREADS`; and the names are at most `MOST_NODES`.
    pub fn new(stages: Vec<DamageStage>, spreads: Vec<NodeSpread>) -> Option<Self> {
        let (last, ranked) = stages.split_last()?;
        let mut before = Num::ONE;
        for stage in ranked {
            let above = stage.above?;
            if above < Num::ZERO || above >= before {
                return None;
            }
            before = above;
        }
        let effects = stages.iter().flat_map(|stage| &stage.effects);
        let falls_first = stages[0]
            .effects
            .iter()
            .any(|effect| effect.when == StageWhen::Falls);
        let listed = |names: &[String]| {
            (1..=Self::MOST_LISTED).contains(&names.len())
                && names.iter().all(|name| !name.is_empty())
        };
        let placed = |effect: &StageEffect| match &effect.at {
            StagePlace::Unit(_) => true,
            StagePlace::Node(name) => !name.is_empty(),
            StagePlace::AnyOf(names) => listed(names),
        };
        let timed = |effect: &StageEffect| match effect.when {
            StageWhen::Falls => true,
            StageWhen::After { delay_ms } | StageWhen::Every { delay_ms } => {
                delay_ms[0] <= delay_ms[1]
            }
        };
        let holds = last.above.is_none()
            && !falls_first
            && effects.clone().all(placed)
            && effects.clone().all(timed)
            && spreads.len() <= Self::MOST_SPREADS
            && spreads.iter().all(|spread| listed(&spread.nodes));
        let look = holds.then_some(Self { stages, spreads })?;
        (look.nodes().len() <= Self::MOST_NODES).then_some(look)
    }

    /// Keeps the effects `effects` keeps and the spreads `spreads` keeps, which keeps it whole.
    pub fn retain(
        &mut self,
        mut effects: impl FnMut(&StageEffect) -> bool,
        spreads: impl FnMut(&NodeSpread) -> bool,
    ) {
        for stage in &mut self.stages {
            stage.effects.retain(&mut effects);
        }
        self.spreads.retain(spreads);
    }

    /// Whether it plays nothing: no effect and no spread.
    pub fn is_empty(&self) -> bool {
        self.spreads.is_empty() && self.stages.iter().all(|stage| stage.effects.is_empty())
    }

    pub fn stages(&self) -> &[DamageStage] {
        &self.stages
    }

    pub fn spreads(&self) -> &[NodeSpread] {
        &self.spreads
    }

    /// The names of the nodes it plays at, each once, in the order its stages' effects and then
    /// its spreads first name them.
    pub fn nodes(&self) -> Vec<&str> {
        let effects = self.stages.iter().flat_map(|stage| &stage.effects);
        let placed = effects.flat_map(|effect| match &effect.at {
            StagePlace::Unit(_) => &[],
            StagePlace::Node(name) => std::slice::from_ref(name),
            StagePlace::AnyOf(names) => names.as_slice(),
        });
        let spread = self.spreads.iter().flat_map(|spread| &spread.nodes);
        let mut nodes: Vec<&str> = Vec::new();
        for name in placed.chain(spread) {
            if !nodes.contains(&name.as_str()) {
                nodes.push(name);
            }
        }
        nodes
    }
}

/// A package's file is untrusted, so a look `DamageLook::new` refuses fails to read.
impl<'de> Deserialize<'de> for DamageLook {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            stages: Vec<DamageStage>,
            #[serde(default)]
            spreads: Vec<NodeSpread>,
        }
        let Fields { stages, spreads } = Fields::deserialize(deserializer)?;
        Self::new(stages, spreads).ok_or_else(|| {
            D::Error::custom(
                "a look's damage has no stage, stages of shares out of order, a fall into its \
                 first stage, a delay out of order, or a list of nodes empty or too long",
            )
        })
    }
}
