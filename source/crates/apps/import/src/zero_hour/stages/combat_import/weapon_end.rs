use crate::zero_hour::error::{NameError, ZeroHourError};
use crate::zero_hour::format::ini::creation_list_ini::{Creation, CreationNugget, Disposition};
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::weapon_ini::IniWeapon;
use crate::zero_hour::loss::weapon_drop_cause::WeaponDropCause;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::combat_import::imported_weapon::WeaponSpawn;
use crate::zero_hour::types::import_names::{PlannedType, ProductionNames};
use crate::zero_hour::types::import_team::ImportTeam;

/// The objects a weapon's projectile leaves where it detonates, its `ProjectileDetonationOCL`'s,
/// each a spawn of its attack's end on the neutral team, as Zero Hour creates them where its
/// projectile detonates (`Weapon::privateFireWeapon`; streams-fire-and-poison.md, A weapon's end
/// may run a list; streams-fire-and-poison.md, A field is no player's).
#[derive(Debug)]
pub(crate) struct WeaponEnd;

impl WeaponEnd {
    /// Plans the unit type of each object the end of a weapon of `rules` creates, of every weapon
    /// whose end converts, as the crates plan theirs, so a weapon's spawn names a type whoever
    /// wields it. An error for a type's name another object took.
    pub(crate) fn plan<'r>(
        rules: &'r ZeroHourRules,
        names: &mut ProductionNames<'r>,
    ) -> Result<(), ZeroHourError> {
        for weapon in rules.weapons.weapons().values() {
            let Ok(objects) = Self::objects(weapon, rules) else {
                continue;
            };
            for object in objects {
                let planned = PlannedType::of(object, rules)
                    .expect("an end's object converts, as `objects` checks");
                names.admit(planned).map_err(NameError::from)?;
            }
        }
        Ok(())
    }

    /// The spawns of the end of `weapon`, by `rules`: none for a weapon of no projectile or of no
    /// list of its detonation; why the import drops the weapon, when it creates objects as it
    /// fires, or its detonation's list creates what no spawn does.
    pub(super) fn spawns(
        weapon: &IniWeapon,
        rules: &ZeroHourRules,
    ) -> Result<Vec<WeaponSpawn>, WeaponDropCause> {
        let objects = Self::objects(weapon, rules)?;
        objects
            .into_iter()
            .map(|object| {
                let life_ms = object
                    .lifetime_ms()
                    .map(|[least, most]| {
                        Ok::<_, WeaponDropCause>([
                            game_time::of_duration(least)?,
                            game_time::of_duration(most)?,
                        ])
                    })
                    .transpose()?;
                let name = TypeName::of(object).expect("an end's object names its type");
                Ok(WeaponSpawn {
                    unit_type: name.declared().clone(),
                    team: ImportTeam::Neutral.name(),
                    life_ms,
                })
            })
            .collect()
    }

    /// The objects the end of `weapon` creates, each of a unit type: none for a weapon of no
    /// projectile, whose list Zero Hour never runs, or of no list; `FireObjects` for a weapon of a
    /// `FireOCL`, which creates its objects at its attacker as it fires, and `DetonationObjects`
    /// for a list no file defines, or of a nugget past one object made on the ground beneath where
    /// it detonates, or of an object of no unit type.
    fn objects<'r>(
        weapon: &IniWeapon,
        rules: &'r ZeroHourRules,
    ) -> Result<Vec<&'r IniObject>, WeaponDropCause> {
        if weapon.fire_list.is_some() {
            return Err(WeaponDropCause::FireObjects);
        }
        let (Some(_), Some(list)) = (&weapon.projectile, &weapon.detonation_list) else {
            return Ok(Vec::new());
        };
        let nuggets = rules.creation_lists.lists().get(list);
        let nuggets = nuggets.ok_or(WeaponDropCause::DetonationObjects)?;
        nuggets
            .iter()
            .map(|nugget| {
                let CreationNugget::Objects(creation) = nugget else {
                    return Err(WeaponDropCause::DetonationObjects);
                };
                let object = Self::placed(creation)
                    .and_then(|name| rules.objects.named(name))
                    .filter(|&object| PlannedType::of(object, rules).is_ok());
                object.ok_or(WeaponDropCause::DetonationObjects)
            })
            .collect()
    }

    /// The name of the one object `creation` makes, where its list runs, on the ground: none for a
    /// creation of several names or objects, an offset or a disposition but `ON_GROUND_ALIGNED`,
    /// or one inside its source.
    fn placed(creation: &Creation) -> Option<&str> {
        let grounded = Disposition {
            on_ground_aligned: true,
            ..Disposition::default()
        };
        let [name] = creation.names.as_slice() else {
            return None;
        };
        let alone = creation.count == 1 && creation.offset == [0.0; 3] && !creation.inside;
        (alone && creation.disposition == grounded).then_some(name.as_str())
    }
}
