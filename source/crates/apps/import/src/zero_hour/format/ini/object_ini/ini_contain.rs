use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::ini_status_test::ObjectStatus;
use crate::zero_hour::format::ini::object_ini::object_kinds::{KindMask, ObjectKind, ObjectKinds};
use crate::zero_hour::format::ini::object_ini::set_condition::{SetCondition, SetKind};

/// An object's contain module, as `OpenContainModuleData` and the module's own data read it: its
/// class; its `Slots` of a transport, its `ContainMax` of another; the kinds it takes,
/// `AllowInsideKindOf`, infantry by default for a transport and a garrison, every kind for
/// another, and those it refuses, `ForbidInsideKindOf`; whether it takes its allies, its enemies
/// and the neutral, each `Yes` by default; whether its passengers fire, `PassengersAllowedToFire`;
/// the share of each rider's most health its death deals it, `DamagePercentToUnits`; a transport's
/// milliseconds between two exits, `ExitDelay`, the riders it is made with, `InitialPayload`, and
/// the share of its riders' most health it heals each second, `HealthRegen%PerSec`; whether a
/// garrison encloses its riders, `IsEnclosingContainer`, yes by default, and whether a missile's
/// garrison kill spares its riders, `ImmuneToClearBuildingAttacks`; the milliseconds a heal
/// container takes to heal a rider whole, `TimeForFullHeal`, 0 by default; the objects an
/// Overlord's is made with, `PayloadTemplateName`, each line one more; and a rider change's
/// riders, `Rider1` to `Rider8`, and the milliseconds after its rider got off that it falls,
/// `ScuttleDelay`, 0 by default; how many exit paths of its model's bones its riders leave by,
/// `NumberOfExitPaths`, 1 by default; and how far a parachute falls before it opens,
/// `ParachuteOpenDist`, 0 by default.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniContain {
    pub(crate) class: ContainClass,
    pub(crate) capacity: i32,
    pub(crate) allow: KindMask,
    pub(crate) forbid: KindMask,
    pub(crate) allies: bool,
    pub(crate) enemies: bool,
    pub(crate) neutral: bool,
    pub(crate) fire: bool,
    pub(crate) damage: f32,
    pub(crate) exit_ms: i32,
    pub(crate) payload: Option<IniPayload>,
    pub(crate) heal: f32,
    pub(crate) enclosing: bool,
    pub(crate) clear_immune: bool,
    pub(crate) full_heal_ms: f32,
    pub(crate) payload_templates: Vec<String>,
    pub(crate) changes: Vec<IniRiderChange>,
    pub(crate) scuttle_ms: f32,
    pub(crate) exit_paths: i32,
    pub(crate) open_dist: f32,
}

/// A rider a rider change takes, as `parseRiderInfo` reads it: its object, the model condition,
/// the weapon set condition and the object status its container takes while it rides, none for a
/// name of no weapon set's flag or of no status; its command set and locomotor set go unread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IniRiderChange {
    pub(crate) object: String,
    pub(crate) model: String,
    pub(crate) weapon: Option<SetCondition>,
    pub(crate) status: Option<ObjectStatus>,
}

/// The class of a contain module, as `ModuleFactory` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ContainClass {
    Transport,
    Garrison,
    Open,
    Cave,
    Heal,
    InternetHack,
    RailedTransport,
    RiderChange,
    MobNexus,
    Tunnel,
    Overlord,
    Helix,
    Parachute,
}

/// The riders a transport is made with: `count` of the object `name`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IniPayload {
    pub(crate) name: String,
    pub(crate) count: i32,
}

impl IniContain {
    /// The module a `Behavior` line of the class `class` opens, as the game makes it.
    pub(crate) fn new(class: ContainClass) -> Self {
        let allow = match class {
            ContainClass::Transport | ContainClass::Garrison => {
                KindMask::of(ObjectKinds::of(&[ObjectKind::Infantry]))
            }
            // A tunnel takes every unit but an aircraft (`TunnelContain::isValidContainerFor`).
            ContainClass::Tunnel => KindMask::of(ObjectKinds::EVERY),
            _ => KindMask {
                kinds: ObjectKinds::default(),
                unread: true,
            },
        };
        let forbid = match class {
            ContainClass::Tunnel => KindMask::of(ObjectKinds::of(&[ObjectKind::Aircraft])),
            _ => KindMask::default(),
        };
        Self {
            class,
            capacity: 0,
            allow,
            forbid,
            allies: true,
            enemies: true,
            neutral: true,
            fire: false,
            damage: 0.0,
            exit_ms: 0,
            payload: None,
            heal: 0.0,
            enclosing: true,
            clear_immune: false,
            full_heal_ms: 0.0,
            payload_templates: Vec::new(),
            changes: Vec::new(),
            scuttle_ms: 0.0,
            exit_paths: 1,
            open_dist: 0.0,
        }
    }

    /// Takes the module's line of `word`, a field it reads or another.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        // A Helix's, an Overlord's, a rider change's and an Internet Center's contain are
        // transports of their own (`HelixContain`, `OverlordContain`, `RiderChangeContain` and
        // `InternetHackContain` derive from `TransportContain`).
        let transport = matches!(
            self.class,
            ContainClass::Transport
                | ContainClass::Helix
                | ContainClass::Overlord
                | ContainClass::RiderChange
                | ContainClass::InternetHack
        );
        match word {
            "slots" if transport => self.capacity = at.int()?,
            "containmax" if !transport => self.capacity = at.int()?,
            "allowinsidekindof" => self.allow.set_by(at)?,
            "forbidinsidekindof" => self.forbid.set_by(at)?,
            "allowalliesinside" => self.allies = at.yes()?,
            "allowenemiesinside" => self.enemies = at.yes()?,
            "allowneutralinside" => self.neutral = at.yes()?,
            "passengersallowedtofire" => self.fire = at.yes()?,
            "damagepercenttounits" => self.damage = at.real()? / 100.0,
            "exitdelay" if transport => self.exit_ms = at.int()?,
            "healthregen%persec" if transport => self.heal = at.real()?,
            "initialpayload" if transport => {
                self.payload = Some(IniPayload {
                    name: at.value()?.to_owned(),
                    count: if at.tokens.len() > 2 {
                        at.int_at(2)?
                    } else {
                        1
                    },
                });
            }
            "isenclosingcontainer" if self.class == ContainClass::Garrison => {
                self.enclosing = at.yes()?;
            }
            "immunetoclearbuildingattacks" if self.class == ContainClass::Garrison => {
                self.clear_immune = at.yes()?;
            }
            "payloadtemplatename" if self.class == ContainClass::Overlord => {
                self.payload_templates.push(at.value()?.to_owned());
            }
            "rider1" | "rider2" | "rider3" | "rider4" | "rider5" | "rider6" | "rider7"
            | "rider8"
                if self.class == ContainClass::RiderChange =>
            {
                let token = |place: usize| {
                    let token = at.tokens.get(place).copied();
                    token.ok_or(IniError::NoValue { line: at.number })
                };
                self.changes.push(IniRiderChange {
                    object: token(1)?.to_owned(),
                    model: token(2)?.to_owned(),
                    weapon: SetCondition::named(SetKind::Weapon, token(3)?),
                    status: (at.tokens.get(4)).and_then(|name| ObjectStatus::named(name)),
                });
            }
            "scuttledelay" if self.class == ContainClass::RiderChange => {
                self.scuttle_ms = at.real()?;
            }
            "timeforfullheal"
                if matches!(self.class, ContainClass::Heal | ContainClass::Tunnel) =>
            {
                self.full_heal_ms = at.real()?;
            }
            "numberofexitpaths" => self.exit_paths = at.int()?,
            "parachuteopendist" if self.class == ContainClass::Parachute => {
                self.open_dist = at.real()?;
            }
            _ => {}
        }
        Ok(())
    }
}
