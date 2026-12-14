use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::death_type::DeathType;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `ParticleUplinkCannonUpdate`, as its lines write it, each as
/// `ParticleUplinkCannonUpdateModuleData` starts it: its power, `SpecialPowerTemplate`; the
/// milliseconds its antenna rises over, `RaiseAntennaTime`, up to `ReadyDelayTime` before its
/// power is ready, each 0; its beam's
/// times in milliseconds, `BeamTravelTime` from the fire to the beam's birth, `TotalFiringTime`
/// from its birth to its decay and `WidthGrowTime` over which it widens and narrows, each 0; its
/// `TotalDamagePulses`, 0, each of `DamagePerSecond` × its firing's seconds over their count, 0, of
/// `DamageType`, `LASER`, and `DeathType`, `LASERED`, within its beam's radius times
/// `DamageRadiusScalar`, 1; its beam's object, `ParticleBeamLaserName`, and the object each pulse
/// leaves, `DamagePulseRemnantObjectName`, each none when it names none; and its drive's speeds a
/// second, `ManualDrivingSpeed` and `ManualFastDrivingSpeed`, 0, and `DoubleClickToFastDriveDelay`,
/// 500 ms (09-zero-hour.md, The Particle Cannon's beam is a unit its building drives).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniUplinkCannon {
    pub(crate) power: Option<String>,
    pub(crate) raise_ms: f32,
    pub(crate) ready_delay_ms: f32,
    pub(crate) travel_ms: f32,
    pub(crate) firing_ms: f32,
    pub(crate) grow_ms: f32,
    pub(crate) pulses: u32,
    pub(crate) damage_per_second: f32,
    pub(crate) damage_type: DamageType,
    pub(crate) death_type: DeathType,
    pub(crate) radius_scalar: f32,
    pub(crate) laser: Option<String>,
    pub(crate) remnant: Option<String>,
    pub(crate) speed: f32,
    pub(crate) fast_speed: f32,
    pub(crate) double_click_ms: f32,
}

impl Default for IniUplinkCannon {
    fn default() -> Self {
        Self {
            power: None,
            raise_ms: 0.0,
            ready_delay_ms: 0.0,
            travel_ms: 0.0,
            firing_ms: 0.0,
            grow_ms: 0.0,
            pulses: 0,
            damage_per_second: 0.0,
            damage_type: DamageType::Laser,
            death_type: DeathType::Lasered,
            radius_scalar: 1.0,
            laser: None,
            remnant: None,
            speed: 0.0,
            fast_speed: 0.0,
            double_click_ms: 500.0,
        }
    }
}

impl IniUplinkCannon {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        let named = || Ok::<_, IniError>(at.named()?.map(str::to_owned));
        match word {
            "specialpowertemplate" => self.power = named()?,
            "raiseantennatime" => self.raise_ms = at.real()?,
            "readydelaytime" => self.ready_delay_ms = at.real()?,
            "beamtraveltime" => self.travel_ms = at.real()?,
            "totalfiringtime" => self.firing_ms = at.real()?,
            "widthgrowtime" => self.grow_ms = at.real()?,
            "totaldamagepulses" => {
                self.pulses =
                    u32::try_from(at.int()?).map_err(|_| IniError::Range { line: at.number })?;
            }
            "damagepersecond" => self.damage_per_second = at.real()?,
            "damagetype" => {
                self.damage_type =
                    DamageType::of(at.value()?).ok_or(IniError::NotListed { line: at.number })?;
            }
            "deathtype" => self.death_type = DeathType::read(at)?,
            "damageradiusscalar" => self.radius_scalar = at.real()?,
            "particlebeamlasername" => self.laser = named()?,
            "damagepulseremnantobjectname" => self.remnant = named()?,
            "manualdrivingspeed" => self.speed = at.real()?,
            "manualfastdrivingspeed" => self.fast_speed = at.real()?,
            "doubleclicktofastdrivedelay" => self.double_click_ms = at.real()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
