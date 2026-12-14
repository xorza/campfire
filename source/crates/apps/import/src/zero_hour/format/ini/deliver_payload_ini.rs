use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;

/// A `DeliverPayload` nugget of a creation list, as `DeliverPayloadNugget::parse` reads it with
/// its `DeliverPayloadData`, each field its default when absent: its transport, `Transport`;
/// whether it starts at its locomotor's height, `StartAtPreferredHeight`, yes, and speed,
/// `StartAtMaxSpeed`, no; `FormationSize`, 1, `FormationSpacing`, 25, `WeaponConvergenceFactor`
/// and `WeaponErrorRadius`, 0; `DelayDeliveryMax` in milliseconds, 0; its payloads, each
/// `Payload = <object> <count>`, and the object each rides down in, `PutInContainer`; `DeliveryDistance` and `PreOpenDistance`, 0;
/// `MaxAttempts`, 1; `DropDelay` in milliseconds, 0; `DropOffset` and `DropVariance` on the game's
/// axes, `z` up, 0; whether its items take its velocity, `InheritTransportVelocity`, and its
/// parachutes aim at the target, `ParachuteDirectly`, no; its visible items,
/// `VisibleItemsDroppedPerInterval` and `VisibleNumBones`, 0, the bone they leave from,
/// `VisibleDropBoneBaseName`, `VisiblePayloadTemplateName` and `VisiblePayloadWeaponTemplate`; whether it goes at once as it ends, `SelfDestructObject`, no;
/// and its dive, `DiveStartDistance` and `DiveEndDistance`, 0, its strafe's
/// `StrafingWeaponSlot`, none, and whether it names a `StrafeWeaponFX`. The rest it skips, as
/// `StrafeLength`, which `DeliverPayloadAIUpdate` reads and uses nowhere.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniDeliverPayload {
    pub(crate) transport: Option<String>,
    pub(crate) starts_at_height: bool,
    pub(crate) starts_at_speed: bool,
    pub(crate) formation_size: u32,
    pub(crate) formation_spacing: f32,
    pub(crate) convergence: f32,
    pub(crate) error_radius: f32,
    pub(crate) delay_max_ms: f32,
    pub(crate) payloads: Vec<IniDeliveryPayload>,
    pub(crate) container: Option<String>,
    pub(crate) distance: f32,
    pub(crate) pre_open_distance: f32,
    pub(crate) max_attempts: i32,
    pub(crate) drop_delay_ms: f32,
    pub(crate) drop_offset: [f32; 3],
    pub(crate) drop_variance: [f32; 3],
    pub(crate) inherits_velocity: bool,
    pub(crate) parachute_directly: bool,
    pub(crate) visible_per_drop: i32,
    pub(crate) visible_bones: i32,
    pub(crate) visible_bone: Option<String>,
    pub(crate) visible_payload: Option<String>,
    pub(crate) visible_weapon: Option<String>,
    pub(crate) self_destructs: bool,
    pub(crate) dive: [f32; 2],
    pub(crate) strafe_slot: Option<WeaponSlot>,
    pub(crate) strafe_effect: bool,
}

/// A `Payload` line: the object it drops, and how many, 1 when it names none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IniDeliveryPayload {
    pub(crate) object: String,
    pub(crate) count: i32,
}

impl IniDeliverPayload {
    /// A nugget's fields before its block sets them, as `DeliverPayloadNugget` and
    /// `DeliverPayloadData` start them.
    pub(crate) const fn new() -> Self {
        Self {
            transport: None,
            starts_at_height: true,
            starts_at_speed: false,
            formation_size: 1,
            formation_spacing: 25.0,
            convergence: 0.0,
            error_radius: 0.0,
            delay_max_ms: 0.0,
            payloads: Vec::new(),
            container: None,
            distance: 0.0,
            pre_open_distance: 0.0,
            max_attempts: 1,
            drop_delay_ms: 0.0,
            drop_offset: [0.0; 3],
            drop_variance: [0.0; 3],
            inherits_velocity: false,
            parachute_directly: false,
            visible_per_drop: 0,
            visible_bones: 0,
            visible_bone: None,
            visible_payload: None,
            visible_weapon: None,
            self_destructs: false,
            dive: [0.0; 2],
            strafe_slot: None,
            strafe_effect: false,
        }
    }

    /// Sets the field `line` names, of those the import reads; the others it skips.
    pub(crate) fn set(&mut self, line: &IniLine<'_>) -> Result<(), IniError> {
        let name = || line.value().map(str::to_owned);
        match line.word() {
            "transport" => self.transport = Some(name()?),
            "startatpreferredheight" => self.starts_at_height = line.yes()?,
            "startatmaxspeed" => self.starts_at_speed = line.yes()?,
            "formationsize" => {
                let size = line.int()?;
                self.formation_size =
                    u32::try_from(size).map_err(|_| IniError::Range { line: line.number })?;
            }
            "formationspacing" => self.formation_spacing = line.real()?,
            "weaponconvergencefactor" => self.convergence = line.real()?,
            "weaponerrorradius" => self.error_radius = line.real()?,
            "delaydeliverymax" => self.delay_max_ms = line.real()?,
            "payload" => {
                let count = if line.tokens.len() > 2 {
                    line.int_at(2)?
                } else {
                    1
                };
                self.payloads.push(IniDeliveryPayload {
                    object: name()?,
                    count,
                });
            }
            "putincontainer" => self.container = Some(name()?),
            "deliverydistance" => self.distance = line.real()?,
            "preopendistance" => self.pre_open_distance = line.real()?,
            "maxattempts" => self.max_attempts = line.int()?,
            "dropdelay" => self.drop_delay_ms = line.real()?,
            "dropoffset" => self.drop_offset = line.coord(["X", "Y", "Z"])?,
            "dropvariance" => self.drop_variance = line.coord(["X", "Y", "Z"])?,
            "inherittransportvelocity" => self.inherits_velocity = line.yes()?,
            "parachutedirectly" => self.parachute_directly = line.yes()?,
            "visibleitemsdroppedperinterval" => self.visible_per_drop = line.int()?,
            "visiblenumbones" => self.visible_bones = line.int()?,
            "visibledropbonebasename" => self.visible_bone = Some(name()?),
            "visiblepayloadtemplatename" => self.visible_payload = Some(name()?),
            "visiblepayloadweapontemplate" => self.visible_weapon = Some(name()?),
            "selfdestructobject" => self.self_destructs = line.yes()?,
            "divestartdistance" => self.dive[0] = line.real()?,
            "diveenddistance" => self.dive[1] = line.real()?,
            "strafingweaponslot" => {
                let slot = WeaponSlot::of(line.value()?);
                self.strafe_slot = Some(slot.ok_or(IniError::WeaponSlot { line: line.number })?);
            }
            "strafeweaponfx" => self.strafe_effect = true,
            _ => {}
        }
        Ok(())
    }
}
