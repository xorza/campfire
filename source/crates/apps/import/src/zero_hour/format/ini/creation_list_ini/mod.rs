use std::collections::BTreeMap;

use crate::zero_hour::format::ini::deliver_payload_ini::IniDeliverPayload;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_decal::IniDecal;
use crate::zero_hour::format::ini::ini_text::{FlagSet, IniBlock, IniLine, IniList, IniText};
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;

/// The object creation lists of Zero Hour's `ObjectCreationList.ini`, as
/// `ObjectCreationListStore` reads them: a name read again replaces the list read before.
#[derive(Debug, Default)]
pub(crate) struct CreationListIni {
    lists: BTreeMap<String, Vec<CreationNugget>>,
}

/// A nugget of a list: what it creates, of objects by name or of debris models, a delivery, an
/// attack its list's object is ordered, a weapon it fires at its list's point from its list's
/// place, `FireWeapon`'s `Weapon`, none for none named (`FireWeaponNugget::create`), or a nugget
/// of another kind, which the import does not read past its kind.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum CreationNugget {
    Objects(Creation),
    Debris(Creation),
    Deliver(IniDeliverPayload),
    Attack(IniAttack),
    FireWeapon(Option<String>),
    Other(CreationKind),
}

/// A kind of nugget past a creation's, a delivery's, an attack's and a fired weapon's
/// (`TheObjectCreationListFieldParse`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum CreationKind {
    ApplyRandomForce,
}

/// An `Attack`, as `AttackNugget` reads it: the slot its list's object attacks the list's point
/// with, `WeaponSlot`, `PRIMARY` by default, locked while it attacks, the shots it fires,
/// `NumberOfShots`, 1 by default, and the decal its object's `RadiusDecalUpdate` shows about the
/// point while it attacks, `DeliveryDecal`, of the radius `DeliveryDecalRadius`, 0 by default.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniAttack {
    pub(crate) slot: WeaponSlot,
    pub(crate) shots: i32,
    pub(crate) decal: IniDecal,
    pub(crate) decal_radius: f32,
}

/// A `CreateObject` or a `CreateDebris`, each field as `GenericObjectCreationNugget` reads it: its
/// names, objects' or models', `Offset` in world units on the game's axes, `z` up, `Count`, `Mass`
/// and its dispositions with their intensity, its random force's magnitudes and pitches, the
/// pitches in degrees, `SpinRate` in degrees a second, none for the game's −1, whether it
/// makes its objects inside the object it is made for, `ContainInsideSourceObject`, its spread,
/// whether its objects fade in, `FadeIn`, and whether one placed on water or a cliff dies,
/// `DiesOnBadLand`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Creation {
    pub(crate) names: Vec<String>,
    pub(crate) offset: [f32; 3],
    pub(crate) count: i32,
    pub(crate) mass: f32,
    pub(crate) disposition: Disposition,
    pub(crate) intensity: f32,
    pub(crate) force: [f32; 2],
    pub(crate) pitch: [f32; 2],
    pub(crate) spin: Option<f32>,
    pub(crate) inside: bool,
    pub(crate) spread: IniSpread,
    pub(crate) fade_in: bool,
    pub(crate) dies_on_bad_land: bool,
}

/// A creation's spread, as its lines write it: whether it spreads its objects, `SpreadFormation`,
/// each at the free spot `findPositionAround` finds from a radius drawn between
/// `MinDistanceAFormation` and `MinDistanceBFormation` out to `MaxDistanceFormation`; all 0 by
/// default.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct IniSpread {
    pub(crate) spreads: bool,
    pub(crate) near: [f32; 2],
    pub(crate) far: f32,
}

/// The dispositions of a creation, `DispositionNames` by their flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Disposition {
    pub(crate) like_existing: bool,
    pub(crate) on_ground_aligned: bool,
    pub(crate) send_it_flying: bool,
    pub(crate) send_it_up: bool,
    pub(crate) send_it_out: bool,
    pub(crate) random_force: bool,
    pub(crate) floating: bool,
    pub(crate) inherit_velocity: bool,
    pub(crate) whirling: bool,
}

impl CreationListIni {
    /// Reads one INI file of `ObjectCreationList` blocks, each of nuggets, each a block of its own
    /// up to its `End`; a payload's `DeliveryDecal` is the one kind of block within a nugget.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        let text = IniText::of(bytes);
        let lines = text.lines();
        let decal = |line: &IniLine<'_>| line.word() == "deliverydecal" && line.tokens.len() == 1;
        for list in lines.lists("objectcreationlist", decal) {
            let IniList { name, nuggets } = list?;
            let nuggets = nuggets.iter().map(CreationNugget::of);
            self.lists
                .insert(name.to_owned(), nuggets.collect::<Result<_, _>>()?);
        }
        Ok(())
    }

    /// Its lists' nuggets, by the lists' names.
    pub(crate) const fn lists(&self) -> &BTreeMap<String, Vec<CreationNugget>> {
        &self.lists
    }
}

impl CreationNugget {
    /// The nugget of `block`, by its head word: a creation's, of objects or of debris, or a
    /// delivery's, each of its fields set, or one of another kind, whose fields the import skips.
    /// A head of no kind of nugget is an error.
    fn of(block: &IniBlock<'_>) -> Result<Self, IniError> {
        let creation = || {
            let mut creation = Creation::new();
            for line in &block.fields {
                creation.set(line)?;
            }
            Ok::<_, IniError>(creation)
        };
        Ok(match block.head.word() {
            "createobject" => Self::Objects(creation()?),
            "createdebris" => Self::Debris(creation()?),
            "deliverpayload" => {
                let mut deliver = IniDeliverPayload::new();
                for line in &block.fields {
                    deliver.set(line)?;
                }
                Self::Deliver(deliver)
            }
            "applyrandomforce" => Self::Other(CreationKind::ApplyRandomForce),
            "fireweapon" => {
                let mut weapon = None;
                for line in &block.fields {
                    if line.word() == "weapon" {
                        weapon = line.named()?.map(str::to_owned);
                    }
                }
                Self::FireWeapon(weapon)
            }
            "attack" => {
                let mut attack = IniAttack {
                    slot: WeaponSlot::Primary,
                    shots: 1,
                    decal: IniDecal::new(),
                    decal_radius: 0.0,
                };
                for line in &block.fields {
                    if attack.decal.set(line)? {
                        continue;
                    }
                    match line.word() {
                        "weaponslot" => {
                            let slot = WeaponSlot::of(line.value()?);
                            attack.slot = slot.ok_or(IniError::WeaponSlot { line: line.number })?;
                        }
                        "numberofshots" => attack.shots = line.int()?,
                        "deliverydecalradius" => attack.decal_radius = line.real()?,
                        _ => {}
                    }
                }
                Self::Attack(attack)
            }
            _ => {
                let line = block.head.number;
                return Err(IniError::NotBlock { line });
            }
        })
    }
}

impl Creation {
    /// A creation's fields before its block sets them (`GenericObjectCreationNugget`'s
    /// constructor): one, aligned on the ground, of no spin rate of its own, the rest 0.
    const fn new() -> Self {
        Self {
            names: Vec::new(),
            offset: [0.0; 3],
            count: 1,
            mass: 0.0,
            disposition: Disposition {
                on_ground_aligned: true,
                ..Disposition::NONE
            },
            intensity: 0.0,
            force: [0.0; 2],
            pitch: [0.0; 2],
            spin: None,
            inside: false,
            spread: IniSpread {
                spreads: false,
                near: [0.0; 2],
                far: 0.0,
            },
            fade_in: false,
            dies_on_bad_land: false,
        }
    }

    /// Sets the field `line` names, of those the import reads; the others it skips.
    fn set(&mut self, line: &IniLine<'_>) -> Result<(), IniError> {
        match line.word() {
            "objectnames" | "modelnames" => self
                .names
                .extend(line.tokens[1..].iter().map(|name| (*name).to_owned())),
            "offset" => self.offset = line.coord(["X", "Y", "Z"])?,
            "count" => self.count = line.int()?,
            "mass" => self.mass = line.real()?,
            "disposition" => line.set_flags(&mut self.disposition)?,
            "dispositionintensity" => self.intensity = line.real()?,
            "minforcemagnitude" => self.force[0] = line.real()?,
            "maxforcemagnitude" => self.force[1] = line.real()?,
            "minforcepitch" => self.pitch[0] = line.real()?,
            "maxforcepitch" => self.pitch[1] = line.real()?,
            "spinrate" => self.spin = Some(line.real()?),
            "containinsidesourceobject" => self.inside = line.yes()?,
            "spreadformation" => self.spread.spreads = line.yes()?,
            "mindistanceaformation" => self.spread.near[0] = line.real()?,
            "mindistancebformation" => self.spread.near[1] = line.real()?,
            "maxdistanceformation" => self.spread.far = line.real()?,
            "fadein" => self.fade_in = line.yes()?,
            "diesonbadland" => self.dies_on_bad_land = line.yes()?,
            _ => {}
        }
        Ok(())
    }
}

impl Disposition {
    const NONE: Self = Self {
        like_existing: false,
        on_ground_aligned: false,
        send_it_flying: false,
        send_it_up: false,
        send_it_out: false,
        random_force: false,
        floating: false,
        inherit_velocity: false,
        whirling: false,
    };
}

impl FlagSet for Disposition {
    fn clear(&mut self) {
        *self = Self::NONE;
    }

    fn set(&mut self, name: &str, on: bool) -> bool {
        let flag = match name.to_ascii_lowercase().as_str() {
            "like_existing" => &mut self.like_existing,
            "on_ground_aligned" => &mut self.on_ground_aligned,
            "send_it_flying" => &mut self.send_it_flying,
            "send_it_up" => &mut self.send_it_up,
            "send_it_out" => &mut self.send_it_out,
            "random_force" => &mut self.random_force,
            "floating" => &mut self.floating,
            "inherit_velocity" => &mut self.inherit_velocity,
            "whirling" => &mut self.whirling,
            _ => return false,
        };
        *flag = on;
        true
    }
}

#[cfg(test)]
mod tests;
