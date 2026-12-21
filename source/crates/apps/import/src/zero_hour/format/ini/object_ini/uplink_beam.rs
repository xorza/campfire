use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::death_type::DeathType;
use crate::zero_hour::format::ini::object_ini::ObjectFiles;
use crate::zero_hour::format::ini::object_ini::ini_fire_weapon::IniFireWeapon;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_uplink_cannon::IniUplinkCannon;

/// The object the import makes of a cannon's beam, `<cannon>Beam`, and its weapon,
/// `<cannon>BeamPulse` (09-zero-hour.md, The Particle Cannon's beam is a unit its building
/// drives): its laser's object, of its draws, kinds and sight, which fires the weapon at its place
/// from the beam's travel on, and is the beam of its cannon; and its weapon, each damage pulse of
/// the cannon, as `ParticleUplinkCannonUpdate::update` deals them, which its pulse spreads over
/// the beam's firing and shrink (04-capabilities/combat.md, A pulse may spread its shots), and
/// the object each pulse leaves where it strikes, the cannon's `DamagePulseRemnantObjectName`.
#[derive(Debug)]
pub(crate) struct UplinkBeam {
    pub(crate) object: IniObject,
    pub(crate) weapon: String,
    pub(crate) pulse: BeamPulse,
    pub(crate) remnant: Option<String>,
}

/// A beam's damage pulse: its damage, its radius, its kinds of damage and death, and the
/// milliseconds of its beam's firing and shrink, which its weapon waits, as its spread times its
/// shots instead.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BeamPulse {
    pub(crate) damage: f32,
    pub(crate) radius: f32,
    pub(crate) damage_type: DamageType,
    pub(crate) death_type: DeathType,
    pub(crate) wait_ms: f32,
}

impl UplinkBeam {
    /// The name of the beam object of the cannon object `cannon`.
    pub(crate) fn name(cannon: &str) -> String {
        format!("{cannon}Beam")
    }

    /// The beam of each object of `objects` of a cannon whose beam is made.
    pub(crate) fn of_all(objects: &ObjectFiles) -> Vec<Self> {
        let cannons = objects
            .objects()
            .filter_map(|object| Some((object, object.uplink_cannon()?)));
        cannons
            .filter_map(|(object, cannon)| Self::of(object, cannon, objects))
            .collect()
    }

    /// The beam of `object`, of its `cannon`, of `objects`; none for a cannon of no laser's object
    /// of a laser's draw, of no pulse or of more than a spread counts, or of a firing and a growth
    /// of no finite time.
    fn of(object: &IniObject, cannon: &IniUplinkCannon, objects: &ObjectFiles) -> Option<Self> {
        let laser = objects.named(cannon.laser.as_deref()?)?;
        let draw = laser.draws().iter().find_map(|draw| draw.laser.as_ref())?;
        if cannon.pulses == 0 || u16::try_from(cannon.pulses).is_err() {
            return None;
        }
        let wait_ms = cannon.firing_ms + cannon.grow_ms;
        if !wait_ms.is_finite() {
            return None;
        }
        // Each pulse deals the firing's seconds, of its frames, of its damage a second over their
        // count, within the beam's radius, half its laser's outer width, times its scalar, as
        // `ParticleUplinkCannonUpdate::update` reads its radius of its `LaserUpdate`.
        let seconds = (cannon.firing_ms * game_frames::PER_MS).ceil() / game_frames::PER_SECOND;
        let pulse = BeamPulse {
            damage: seconds * cannon.damage_per_second / cannon.pulses as f32,
            radius: draw.outer_width * 0.5 * cannon.radius_scalar,
            damage_type: cannon.damage_type,
            death_type: cannon.death_type,
            wait_ms,
        };
        let name = Self::name(&object.name);
        let weapon = format!("{name}Pulse");
        let object = IniObject {
            name,
            fire_weapons: vec![IniFireWeapon {
                weapon: Some(weapon.clone()),
                delay_ms: cannon.travel_ms,
                exclusive_ms: 0.0,
            }],
            beam_of: Some(cannon.clone()),
            ..laser.clone()
        };
        Some(Self {
            object,
            weapon,
            pulse,
            remnant: cannon.remnant.clone(),
        })
    }
}
