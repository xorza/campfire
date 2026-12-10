use campfire_actions::ActionKind;
use campfire_common::DeclaredName;
use campfire_production::ProductionData;

use crate::zero_hour::error::NameError;
use crate::zero_hour::format::ini::command_button_ini::CommandButton;
use crate::zero_hour::format::ini::object_ini::ini_build::{IniBuild, Prerequisite};
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::loss::button_drop_cause::ButtonDropCause;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::production_import::exit_points::ExitPoints;
use crate::zero_hour::types::import_names::{NamedObject, PlannedType};

/// A train or a build button checked whole, from reads alone: making it changed nothing of the
/// import, so a button that drops leaves no unit type, text or science behind
/// (09-zero-hour.md, Every command set's trains and builds are imported).
#[derive(Debug)]
pub(super) struct ButtonPlan<'r> {
    pub(super) making: Making,
    /// The action's name, its kind's and its type's.
    pub(super) id: DeclaredName,
    pub(super) made: PlannedType<'r>,
    /// The types of each line of objects of its object's prerequisites.
    pub(super) requires: Vec<Vec<PlannedType<'r>>>,
    /// The sciences its object's prerequisites need, and the modifiers of their perks, in their
    /// order.
    pub(super) sciences: Vec<&'r str>,
    pub(super) modifiers: Vec<DeclaredName>,
    /// Its producer's `production` section, of a train.
    pub(super) section: Option<ProductionData>,
    pub(super) windup_ms: i64,
}

/// A button's kind, of those that make a unit type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Making {
    Train,
    Build,
}

/// What a train's or a build's prerequisites require: the objects of each line of objects, any one
/// of which passes it, and the sciences of its lines of a science.
#[derive(Debug, Default)]
struct Required<'a> {
    units: Vec<Vec<&'a IniObject>>,
    sciences: Vec<&'a str>,
}

impl<'r> ButtonPlan<'r> {
    /// The plan of `button`, of the kind `making`, in the set of `producer`, whose units leave by
    /// `points`; the first cause it drops by.
    pub(super) fn of(
        rules: &'r ZeroHourRules,
        producer: &NamedObject<'r>,
        (making, button): (Making, &CommandButton),
        points: ExitPoints,
    ) -> Result<Self, ButtonDropCause> {
        let made = button
            .object
            .as_deref()
            .and_then(|object| rules.objects.named(object))
            .ok_or(ButtonDropCause::NoObject)?;
        let build = made.build();
        let Required { units, sciences } = Required::of(rules, build)?;
        let made = PlannedType::of(made, rules).map_err(|_| ButtonDropCause::NoType)?;
        let imported = made.imported();
        match making {
            // A leader walks by its spawns (04-capabilities/production.md, A unit may lead its
            // spawns).
            Making::Train if !imported.walks() && !imported.leads() => {
                return Err(ButtonDropCause::NoWalker);
            }
            Making::Build if !imported.has_body() => return Err(ButtonDropCause::NoBody),
            _ => {}
        }
        let section = match making {
            Making::Train => {
                let section = points.section(producer.object.build());
                Some(section.ok_or(ButtonDropCause::NoQueue)?)
            }
            Making::Build => None,
        };
        let windup_ms =
            game_time::of_build_seconds(build.time).map_err(|_| ButtonDropCause::BadTime)?;
        let planned = |object| PlannedType::of(object, rules).map_err(|_| ButtonDropCause::NoType);
        let requires = units
            .into_iter()
            .map(|line| line.into_iter().map(planned).collect())
            .collect::<Result<_, _>>()?;
        let id = made.name().id(making.kind().name());
        let modifiers = sciences
            .iter()
            .map(|science| ImportName::latin(science).declared())
            .collect::<Result<_, NameError>>();
        Ok(Self {
            making,
            id: id.map_err(|_| ButtonDropCause::LongName)?,
            made,
            requires,
            sciences,
            modifiers: modifiers.map_err(|_| ButtonDropCause::LongName)?,
            section,
            windup_ms: i64::try_from(windup_ms).expect("a windup of an `Int` of frames fits"),
        })
    }
}

impl Making {
    pub(super) const fn kind(self) -> ActionKind {
        match self {
            Self::Train => ActionKind::Train,
            Self::Build => ActionKind::Build,
        }
    }
}

impl<'a> Required<'a> {
    /// What `build`'s prerequisites require, each line the objects any one of which passes it, as
    /// `ProductionPrerequisite::isSatisfied` reads a line (09-zero-hour.md, A prerequisite line
    /// converts to a list); a cause for a line of an object no file defines.
    fn of(rules: &'a ZeroHourRules, build: &'a IniBuild) -> Result<Self, ButtonDropCause> {
        let mut required = Self::default();
        for line in &build.prerequisites {
            match line {
                Prerequisite::Science(science) => required.sciences.push(science),
                Prerequisite::Objects(objects) => {
                    let objects = objects.iter().map(|object| {
                        let object = rules.objects.named(object);
                        object.ok_or(ButtonDropCause::NoObject)
                    });
                    required.units.push(objects.collect::<Result<_, _>>()?);
                }
            }
        }
        Ok(required)
    }
}
