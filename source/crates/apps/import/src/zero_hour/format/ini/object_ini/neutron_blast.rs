use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::object_ini::fight_data::FightData;
use crate::zero_hour::format::ini::object_ini::ini_death::IniDeath;
use crate::zero_hour::format::ini::object_ini::ini_death_weapon::IniDeathWeapon;
use crate::zero_hour::format::ini::object_ini::ini_fire_weapon::IniFireWeapon;
use crate::zero_hour::format::ini::object_ini::ini_neutron_death::IniBlast;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::{IniFile, ObjectFiles};

/// The object the import makes of a neutron missile's slow death, `<missile>NeutronBlast`, and its
/// weapons: of the missile's kinds, geometry, body and armor, firing each blast that deals damage,
/// `<missile>NeutronBlast<n>`, at its place at its delay, and, as it dies at its death's midpoint,
/// `<missile>NeutronBlastMidpoint`, of no damage, which runs the death's one `MIDPOINT` list
/// (09-zero-hour.md, A neutron missile's death is an object of its blasts).
#[derive(Debug)]
pub(crate) struct NeutronBlast {
    /// The object, of the missile's id and of no file, which `ObjectFiles::add` gives it.
    pub(crate) object: IniObject,
    pub(crate) weapons: Vec<BlastWeapon>,
}

/// A weapon a neutron blast object fires, by its name.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BlastWeapon {
    pub(crate) name: String,
    pub(crate) shot: BlastShot,
}

/// What a weapon of a neutron blast object does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BlastShot {
    /// A blast that deals damage, whose weapon waits `wait_ms`, the whole death, so it fires once,
    /// as the unit dies before it is ready again.
    Blast { blast: IniBlast, wait_ms: f32 },
    /// The death's one `MIDPOINT` list, made as the unit dies.
    Midpoint { list: String },
}

impl NeutronBlast {
    /// The name of the blast object of the missile `missile`.
    pub(crate) fn name(missile: &str) -> String {
        format!("{missile}NeutronBlast")
    }

    /// The one slow death of `object` that applies to its normal death, when it is a neutron
    /// missile's; none for another, or for an object of several, of which the game draws one.
    pub(crate) fn death(object: &IniObject) -> Option<&IniDeath> {
        let mut applying =
            (object.deaths.iter()).filter(|death| death.applies() && death.effect.is_none());
        let death = applying.next().filter(|_| applying.next().is_none())?;
        death.neutron.as_ref().map(|_| death)
    }

    /// The blast of each object of `objects` of a neutron missile's death of a finite time.
    pub(crate) fn of_all(objects: &ObjectFiles) -> Vec<Self> {
        let deaths = objects
            .objects()
            .filter_map(|missile| Some((missile, Self::death(missile)?)))
            .filter(|(_, death)| death.delay_ms.is_finite());
        deaths
            .map(|(missile, death)| Self::of(missile, death))
            .collect()
    }

    /// The blast of `missile`, of its neutron `death`.
    fn of(missile: &IniObject, death: &IniDeath) -> Self {
        let neutron = death
            .neutron
            .as_ref()
            .expect("a neutron death has its blasts");
        let name = Self::name(&missile.name);
        let mut weapons = Vec::new();
        let mut fire_weapons = Vec::new();
        for (place, &blast) in neutron.damaging() {
            let weapon = format!("{name}{place}");
            // A blast goes off at the first frame past its delay, `⌊delay × 0.03⌋ + 1`, and a
            // `FireWeaponUpdate` at `⌈InitialDelay × 0.03⌉`: half a frame below the first gives it.
            let frames = (blast.delay_ms * game_frames::PER_MS).floor() + 1.0;
            fire_weapons.push(IniFireWeapon {
                weapon: Some(weapon.clone()),
                delay_ms: (frames - 0.5) / game_frames::PER_MS,
                exclusive_ms: 0.0,
            });
            let wait_ms = death.delay_ms;
            weapons.push(BlastWeapon {
                name: weapon,
                shot: BlastShot::Blast { blast, wait_ms },
            });
        }
        let mut death_weapons = Vec::new();
        if let [list] = death.phases[1].objects.as_slice() {
            let weapon = format!("{name}Midpoint");
            death_weapons.push(IniDeathWeapon {
                weapon: Some(weapon.clone()),
                starts_active: true,
                ..IniDeathWeapon::default()
            });
            weapons.push(BlastWeapon {
                name: weapon,
                shot: BlastShot::Midpoint { list: list.clone() },
            });
        }
        let object = IniObject {
            kinds: missile.kinds,
            geometry: missile.geometry,
            fight: FightData {
                body: missile.fight.body,
                armor_sets: missile.fight.armor_sets.clone(),
                ..FightData::default()
            },
            fire_weapons,
            death_weapons,
            ..IniObject::new(missile.id, name, IniFile(0))
        };
        Self { object, weapons }
    }
}
