use crate::zero_hour::error::{NameError, ZeroHourError};
use crate::zero_hour::format::ini::creation_list_ini::{Creation, CreationNugget, Disposition};
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::weapon_ini::IniWeapon;
use crate::zero_hour::loss::weapon_drop_cause::WeaponDropCause;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::combat_import::imported_weapon::{WeaponSpawn, WeaponSpawnLife};
use crate::zero_hour::types::import_names::{PlannedType, ProductionNames};
use crate::zero_hour::types::import_team::ImportTeam;

/// The objects a weapon's projectile leaves where it detonates, its `ProjectileDetonationOCL`'s,
/// or a beam pulse's shot where it strikes, its remnant, each a spawn of its attack's end on the
/// neutral team, as Zero Hour creates them where its projectile detonates or its pulse falls, and
/// those a weapon its holder fires as it dies creates at its holder's
/// place as it fires, its `FireOCL`'s, each a spawn of the death's action
/// (`Weapon::privateFireWeapon`; 04-capabilities/combat.md, A weapon's end may run a list;
/// 09-zero-hour.md, A field is no player's; 09-zero-hour.md, A death weapon is a death
/// action).
#[derive(Debug)]
pub(crate) struct WeaponEnd;

impl WeaponEnd {
    /// Plans the unit type of each object the end of a weapon of `rules` creates, of every weapon
    /// whose end converts, and of each object a weapon an object fires as it dies creates as it
    /// fires, as the crates plan theirs, so a weapon's spawn names a type whoever wields it. An
    /// error for a type's name another object took.
    pub(crate) fn plan<'r>(
        rules: &'r ZeroHourRules,
        names: &mut ProductionNames<'r>,
    ) -> Result<(), ZeroHourError> {
        let ends = rules.weapons.weapons().values();
        let ends = ends.filter(|weapon| weapon.fire_list.is_none());
        let ends = ends.filter_map(|weapon| Self::objects(weapon, rules).ok());
        let deaths = rules.objects.objects().flat_map(IniObject::fired_at_death);
        let deaths = deaths.filter_map(|weapon| rules.weapons.get(weapon));
        let fired = deaths.filter_map(|weapon| Self::fired_objects(weapon, rules).ok());
        for object in ends.chain(fired).flatten() {
            let planned =
                PlannedType::of(object, rules).expect("a spawn's object converts, as it checks");
            names.admit(planned).map_err(NameError::from)?;
        }
        Ok(())
    }

    /// The spawns of the end of `weapon`, by `rules`: none for a weapon of no projectile or of no
    /// list of its detonation; why the import drops the weapon, when its detonation's list creates
    /// what no spawn does.
    pub(super) fn spawns(
        weapon: &IniWeapon,
        rules: &ZeroHourRules,
    ) -> Result<Vec<WeaponSpawn>, WeaponDropCause> {
        Self::objects(weapon, rules)?
            .into_iter()
            .map(Self::spawn)
            .collect()
    }

    /// The spawns of the objects `weapon` creates at its holder's place as it fires, by `rules`:
    /// none for a weapon of no `FireOCL`; `FireObjects` when its list creates what no spawn
    /// does.
    pub(super) fn fired_spawns(
        weapon: &IniWeapon,
        rules: &ZeroHourRules,
    ) -> Result<Vec<WeaponSpawn>, WeaponDropCause> {
        Self::fired_objects(weapon, rules)?
            .into_iter()
            .map(Self::spawn)
            .collect()
    }

    /// The spawn of `object` on the neutral team, of its life: its `LifetimeUpdate`'s, which ends
    /// in a death for an object of life, as `LifetimeUpdate` kills its object and its death plays
    /// its die modules, or else its `DeletionUpdate`'s, which ends in none; `BadNumber` for a life
    /// of no time.
    fn spawn(object: &IniObject) -> Result<WeaponSpawn, WeaponDropCause> {
        let lifetime = object
            .lifetime_ms()
            .map(|ms| (ms, object.living_body().is_some()));
        let life = (lifetime.or_else(|| object.deletion_ms().map(|ms| (ms, false))))
            .map(|([least, most], dies)| {
                Ok::<_, WeaponDropCause>(WeaponSpawnLife {
                    ms: [
                        game_time::of_duration(least)?,
                        game_time::of_duration(most)?,
                    ],
                    dies,
                })
            })
            .transpose()?;
        let name = TypeName::of(object).expect("a spawn's object names its type");
        Ok(WeaponSpawn {
            unit_type: name.declared().clone(),
            team: ImportTeam::Neutral.name(),
            life,
        })
    }

    /// The objects the end of `weapon` creates, each of a unit type: a beam pulse's remnant; none
    /// for a weapon of no projectile, whose list Zero Hour never runs, or of no list;
    /// `DetonationObjects` for a remnant or a list no file defines, a list of a nugget past one
    /// object made on the ground beneath where it detonates or where it stands, or an object of
    /// no unit type or of an `EMPUpdate`, whose disable no spawn holds.
    fn objects<'r>(
        weapon: &IniWeapon,
        rules: &'r ZeroHourRules,
    ) -> Result<Vec<&'r IniObject>, WeaponDropCause> {
        if let Some(remnant) = &weapon.remnant {
            let object = rules.objects.named(remnant);
            let object = object.filter(|&object| PlannedType::of(object, rules).is_ok());
            return object
                .map(|object| vec![object])
                .ok_or(WeaponDropCause::DetonationObjects);
        }
        let (Some(_), Some(list)) = (&weapon.projectile, &weapon.detonation_list) else {
            return Ok(Vec::new());
        };
        Self::listed(list, rules).ok_or(WeaponDropCause::DetonationObjects)
    }

    /// The objects `weapon` creates at its holder's place as it fires, each of a unit type: none
    /// for a weapon of no `FireOCL`; `FireObjects` for a list no file defines, or of a nugget past
    /// one object made on the ground beneath its holder or where it stands, or of an object of no
    /// unit type or of an `EMPUpdate`.
    fn fired_objects<'r>(
        weapon: &IniWeapon,
        rules: &'r ZeroHourRules,
    ) -> Result<Vec<&'r IniObject>, WeaponDropCause> {
        let Some(list) = &weapon.fire_list else {
            return Ok(Vec::new());
        };
        Self::listed(list, rules).ok_or(WeaponDropCause::FireObjects)
    }

    /// The objects the creation list `list` of `rules` makes, each of a unit type, of no
    /// `EMPUpdate`, and made alone where the list runs; none when the list is of no file, or one
    /// of its nuggets makes another.
    fn listed<'r>(list: &str, rules: &'r ZeroHourRules) -> Option<Vec<&'r IniObject>> {
        let nuggets = rules.creation_lists.lists().get(list)?;
        nuggets
            .iter()
            .map(|nugget| {
                let CreationNugget::Objects(creation) = nugget else {
                    return None;
                };
                Self::placed(creation)
                    .and_then(|name| rules.objects.named(name))
                    .filter(|&object| PlannedType::of(object, rules).is_ok())
                    .filter(|object| object.emp().is_none())
            })
            .collect()
    }

    /// The name of the one object `creation` makes, where its list runs: on the ground,
    /// `ON_GROUND_ALIGNED`, or where its source stands, `LIKE_EXISTING`, of its source's velocity
    /// or not, which falls to the ground there, as `ObjectCreationList`'s `CreateObject` places it
    /// (09-zero-hour.md, A fire at a point is an attack its button orders); none for a creation of
    /// several names or objects, an offset or another disposition, or one inside its source.
    fn placed(creation: &Creation) -> Option<&str> {
        let grounded = Disposition {
            on_ground_aligned: true,
            ..Disposition::default()
        };
        let existing = Disposition {
            like_existing: true,
            ..Disposition::default()
        };
        let moving = Disposition {
            inherit_velocity: true,
            ..existing
        };
        let [name] = creation.names.as_slice() else {
            return None;
        };
        let alone = creation.count == 1 && creation.offset == [0.0; 3] && !creation.inside;
        let placed = [grounded, existing, moving].contains(&creation.disposition);
        (alone && placed).then_some(name.as_str())
    }
}
