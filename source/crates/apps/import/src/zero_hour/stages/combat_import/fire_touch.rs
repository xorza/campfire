use std::num::NonZeroU32;

use campfire_actions::{ActionKeys, ListHook, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_combat::ClipRefill;
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_stats::{IntervalActionData, UpgradeData};
use campfire_values::{FilterData, FilterTag, Number, TagFilterData};
use serde::Serialize;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::geometry::{Geometry, GeometryShape};
use crate::zero_hour::format::ini::object_ini::ini_fire_collide::IniFireCollide;
use crate::zero_hour::format::ini::object_ini::ini_status_test::ObjectStatus;
use crate::zero_hour::loss::weapon_drop_cause::WeaponDropCause;
use crate::zero_hour::modifiers::imported_modifier::{ImportedAura, ImportedModifier};
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::combat_import::converted_weapon::ConvertedWeapon;
use crate::zero_hour::stages::combat_import::weapon_key::{WeaponForm, WeaponKey};

/// How a burning object fires its weapon at what touches it, as its `FireWeaponCollide` of
/// `RequiredStatus = AFLAME` fires it each frame at each object whose geometry meets its own: while
/// it burns it holds an aura of the radius of its body, sparing itself, whose modifier sets off
/// the weapon's detonation about each unit it reaches each frame, from the burning object
/// (09-zero-hour.md, A burning object burns what touches it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FireTouch {
    weapon: DeclaredName,
    radius: Num,
    touch: DeclaredName,
    scorched: DeclaredName,
    scorch: DeclaredName,
}

/// The converted attack a burning object fires at what touches it, and the touch that fires it.
#[derive(Debug)]
pub(super) struct TouchShot<'r> {
    pub(super) converted: ConvertedWeapon<'r>,
    pub(super) touch: FireTouch,
}

/// `detonate = { weapon }`, as data writes it.
#[derive(Debug, Serialize)]
struct DetonateEffect<'a> {
    detonate: Detonate<'a>,
}

#[derive(Debug, Serialize)]
struct Detonate<'a> {
    weapon: &'a DeclaredName,
}

impl FireTouch {
    /// The radius at which `module`, of an object of `geometry` that burns or not, reaches what
    /// touches it; why the import drops its weapon when it fires under a test other than burning
    /// alone, once ever, or of an object that never burns, or the object is a box.
    pub(crate) fn radius(
        module: &IniFireCollide,
        burns: bool,
        geometry: Geometry,
    ) -> Result<Num, WeaponDropCause> {
        let aflame = module.required == [ObjectStatus::Aflame];
        if !aflame || !module.forbidden.is_empty() || module.once || !burns {
            return Err(WeaponDropCause::TouchStatus);
        }
        if geometry.shape == GeometryShape::Box {
            return Err(WeaponDropCause::TouchShape);
        }
        game_float::to_num(geometry.major).map_err(|_| WeaponDropCause::BadNumber)
    }

    /// The touch of the converted attack `weapon` at `radius`: its aura's modifier
    /// `<weapon>_<radius>`, its point a `p`, the modifier it gives, `<weapon>_scorched`, and that
    /// modifier's action, `<weapon>_scorch`; `LongName` for a name past a declared name's length.
    fn of(weapon: &DeclaredName, radius: Num) -> Result<Self, WeaponDropCause> {
        let radius_name = radius.to_string().replace('.', "p");
        let name = |suffix: &str| {
            DeclaredName::new(&format!("{weapon}_{suffix}")).ok_or(WeaponDropCause::LongName)
        };
        Ok(Self {
            weapon: weapon.clone(),
            radius,
            touch: name(&radius_name)?,
            scorched: name("scorched")?,
            scorch: name("scorch")?,
        })
    }

    /// The entry of its object's type that holds its aura while its unit holds the tag `aflame`,
    /// as `shouldFireWeapon` fires only while the object is `AFLAME`.
    pub(crate) fn entry(&self, aflame: &DeclaredName) -> UpgradeData {
        let aflame = FilterTag {
            name: aflame.clone(),
            negated: false,
        };
        UpgradeData {
            triggers: Vec::new(),
            all: false,
            sources: NonZeroU32::MIN,
            conflicts: Vec::new(),
            when: Some(TagFilterData::new([aflame])),
            below: None,
            stays: false,
            modifier: self.touch.clone(),
        }
    }

    /// Its two modifiers, of `names`: its aura's, of its radius from the burning object's center,
    /// which a body touching a circle of that radius comes within, of every unit not in the air,
    /// which flies over what it would touch, sparing the object itself, as `RadiusDamageAffects`
    /// holds no `SELF`; and the one the aura gives, whose interval of a frame casts its scorch,
    /// as `onCollide` fires each frame a body touches.
    pub(crate) fn modifiers(&self, names: &RulesNames) -> [(DeclaredName, ImportedModifier); 2] {
        let frame_ms = i64::try_from(game_time::frames_ms(1)).expect("a frame's milliseconds");
        let aura = ImportedModifier {
            aura: Some(ImportedAura {
                radius: Number::from(self.radius),
                affects: names.grounded.clone(),
                spares_source: true,
                modifier: self.scorched.clone(),
            }),
            ..ImportedModifier::default()
        };
        let scorched = ImportedModifier {
            interval_ms: Some(Number::from(frame_ms)),
            interval_action: Some(self.scorch.clone()),
            ..ImportedModifier::default()
        };
        [
            (self.touch.clone(), aura),
            (self.scorched.clone(), scorched),
        ]
    }

    /// Its scorch, of the `interval` kind, and its table: the weapon's detonation about the unit
    /// it reaches, from the burning object, as `fireWeapon` fires at the object it touches.
    pub(crate) fn action(&self) -> (DeclaredName, TomlTable) {
        let keys = ActionKeys::new(Targeting::Unit(vec![FilterData::all()]));
        let mut table = keys.table(&IntervalActionData {});
        let effect = DetonateEffect {
            detonate: Detonate {
                weapon: &self.weapon,
            },
        };
        ListHook::OnResolve.insert(&mut table, TomlValue::of(&[effect]));
        (self.scorch.clone(), table)
    }
}

impl<'r> TouchShot<'r> {
    /// The shot of the game's `weapon`, of `rules`, at what touches its holder within `radius`,
    /// set off about the unit touched as `fireWeapon` fires a weapon of no projectile at its
    /// victim; `TouchStrike` for a weapon of no splash, of a projectile, of its own place, of a
    /// clip that refills at home, or of an upgrade's bonus, none of which a detonation holds.
    pub(super) fn of(
        weapon: &str,
        radius: Num,
        rules: &'r ZeroHourRules,
    ) -> Result<Self, WeaponDropCause> {
        let ini = rules.weapons.get(weapon).ok_or(WeaponDropCause::NoWeapon)?;
        let key = WeaponKey::new(weapon, WeaponForm::Touch, None);
        let converted = ConvertedWeapon::of(&key, ini, rules)?;
        let attack = &converted.weapon.attack;
        let home = (attack.clip.as_ref()).is_some_and(|clip| clip.refill == ClipRefill::Home);
        let detonates = attack.splash.is_some()
            && converted.fired.is_none()
            && converted.bonus.is_none()
            && !ini.at_self
            && !home;
        if !detonates {
            return Err(WeaponDropCause::TouchStrike);
        }
        let touch = FireTouch::of(&converted.id, radius)?;
        Ok(Self { converted, touch })
    }
}
