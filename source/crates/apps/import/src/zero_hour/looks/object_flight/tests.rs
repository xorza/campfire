use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::format::ini::object_ini::samples::{DEFAULT_OBJECTS, OBJECTS};
use crate::zero_hour::format::ini::weapon_ini::WeaponIni;
use crate::zero_hour::looks::object_flight::samples::shell_projectile;

#[test]
fn a_shell_flies_its_weapons_speed_on_its_curve_and_hits_what_its_mask_names() {
    let steep = "Object Steep\n  Behavior = DumbProjectileBehavior M\n    \
                     FirstPercentIndent = 150%\n  End\nEnd\n";
    let ini = ObjectIni::of(&[DEFAULT_OBJECTS, OBJECTS, steep]);
    let locomotors = LocomotorIni::default();
    let fired_by = |object: &str, lines: &str| {
        let mut weapons = WeaponIni::default();
        let text = format!("Weapon W\n  WeaponSpeed = 400\n{lines}End\n");
        weapons.read(text.as_bytes()).unwrap();
        let object = ini.named(object).unwrap();
        let flight = ObjectFlight::of(object, &locomotors).unwrap();
        let gravity = -900.0;
        flight.projectile(
            weapons.get("W").unwrap(),
            object,
            &RulesNames::default(),
            gravity,
        )
    };
    let fired = |lines: &str| fired_by("TankShell", lines);
    let hits_of = |shell: ProjectileData| shell.hits().clone();
    let collides = |mask: &str| fired(&format!("  ProjectileCollidesWith = {mask}\n")).map(hits_of);
    assert_eq!(
        fired("  ProjectileCollidesWith = STRUCTURES WALLS\n"),
        Ok(shell_projectile(400))
    );
    // The default mask, structures; an ally's, an enemy's, and one's own structures; none.
    let hits = |filters: &[&str]| {
        let filters = filters.iter().map(|text| FilterData::parse(text).unwrap());
        Ok(ProjectileHits::Units(
            AnyOf::new(filters.collect()).unwrap(),
        ))
    };
    assert_eq!(fired("").map(hits_of), hits(&["enemies:structure"]));
    assert_eq!(
        collides("ALLIES ENEMIES CONTROLLED_STRUCTURES"),
        hits(&["allies", "hostiles", "allies:structure"])
    );
    assert_eq!(collides("NONE"), Ok(ProjectileHits::Nothing));
    // Shrubbery is every unit of its tag, as a stream's mask names it.
    assert_eq!(
        collides("ENEMIES STRUCTURES WALLS SHRUBBERY"),
        hits(&["hostiles", "enemies:structure", "all:wall", "all:shrubbery"])
    );
    // Projectiles and missiles are no units; a speed of 0, and a point past the way's end, are
    // no numbers the engine takes.
    for mask in ["PROJECTILES", "SMALL_MISSILES", "BALLISTIC_MISSILES"] {
        assert_eq!(collides(mask), Err(WeaponDropCause::Collides), "{mask}");
    }
    assert_eq!(
        fired("  WeaponSpeed = 0\n"),
        Err(WeaponDropCause::BadNumber)
    );
    assert_eq!(fired_by("Steep", ""), Err(WeaponDropCause::BadNumber));
}

#[test]
fn a_neutron_missile_steers_from_rest_to_over_its_target_and_drops_onto_it() {
    // Gaining 2 a frame and losing a tenth of its velocity, it holds 2 ÷ 0.1 = 20 a frame, 600 a
    // second, and gains 2 × 30² = 1,800 a second squared from rest; it flies 300 straight, turns
    // at 7,200° a second toward 500 over its target, which it reaches within its cylinder's
    // bounding sphere, the more of its radius and half its height, 60 ÷ 2 = 30, and then falls
    // onto its target, locked within 30, at a point it tracks no unit to. Of no damping it holds
    // no speed, and drops (09-zero-hour.md, The Nuclear Missile is a cast of its missile).
    let missile = |damping: &str| {
        format!(
            "Object Nuke\n  Behavior = NeutronMissileUpdate M\n    \
             DistanceToTravelBeforeTurning = 300\n    MaxTurnRate = 7200\n    \
             {damping}    RelativeSpeed = 2.0\n    TargetFromDirectlyAbove = 500\n  End\n  \
             Geometry = CYLINDER\n  GeometryMajorRadius = 7.0\n  GeometryHeight = 60.0\nEnd\n"
        )
    };
    let fired = |damping: &str| {
        let ini = ObjectIni::of(&[&missile(damping)]);
        let mut weapons = WeaponIni::default();
        weapons
            .read(b"Weapon W\n  ProjectileObject = Nuke\nEnd\n")
            .unwrap();
        let object = ini.named("Nuke").unwrap();
        let locomotors = LocomotorIni::default();
        let flight = ObjectFlight::of(object, &locomotors).unwrap();
        let names = RulesNames::default();
        flight.projectile(weapons.get("W").unwrap(), object, &names, -900.0)
    };
    let steer = SteerData::builder(SteerTurn::Rate(Num::int(7200)))
        .launch_speed(Num::ZERO)
        .acceleration(Num::int(1800))
        .straight(Num::int(300))
        .lock(Num::int(30))
        .point_lock(Num::int(30))
        .tracks(false)
        .cruise(CruiseData::new(Num::int(500), Num::int(30)))
        .build()
        .unwrap();
    let hits = ProjectileHits::Units(AnyOf::from(FilterData::parse("enemies:structure").unwrap()));
    let expected = ProjectileData::new(
        Num::int(600),
        Num::int(14),
        hits,
        ProjectileFlightData::Steered(steer),
    );
    assert_eq!(fired("ForwardDamping = 0.1\n"), Ok(expected.unwrap()));
    assert_eq!(fired(""), Err(WeaponDropCause::BadNumber));
}
