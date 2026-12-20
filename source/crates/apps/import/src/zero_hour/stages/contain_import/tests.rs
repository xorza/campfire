use campfire_codec::Toml;

use super::*;
use crate::zero_hour::format::ini::locomotor_ini::samples::LOCOMOTORS;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::types::import_names::ImportNames;

/// Riders of each kind a container tells apart, and a container of each module and each loss.
const CONTAINERS: &str = "Object Ranger
  KindOf = INFANTRY
  Locomotor = SET_NORMAL TankTreads
  TransportSlotCount = 1
End
Object Guard
  KindOf = INFANTRY
  Locomotor = SET_NORMAL TankTreads
  TransportSlotCount = 1
End
Object Burton
  KindOf = INFANTRY NO_GARRISON
  Locomotor = SET_NORMAL TankTreads
  TransportSlotCount = 1
End
Object Hacker
  KindOf = INFANTRY MONEY_HACKER
  Locomotor = SET_NORMAL TankTreads
  TransportSlotCount = 1
End
Object Nerd
  KindOf = INFANTRY MONEY_HACKER
  Locomotor = SET_NORMAL TankTreads
  TransportSlotCount = 1
End
Object InternetCenter
  KindOf = STRUCTURE
  Behavior = InternetHackContain ModuleTag_10
    PassengersAllowedToFire = No
    Slots = 8
    DamagePercentToUnits = 50%
    AllowInsideKindOf = MONEY_HACKER
    ExitDelay = 500
  End
End
Object Crusader
  KindOf = VEHICLE
  Locomotor = SET_NORMAL TankTreads
  TransportSlotCount = 3
End
Object Overlord
  KindOf = VEHICLE HUGE_VEHICLE
  Locomotor = SET_NORMAL TankTreads
  TransportSlotCount = 3
End
Object Dozer
  KindOf = DOZER
  Locomotor = SET_NORMAL TankTreads
  TransportSlotCount = 1
End
Object Bomb
  KindOf = PROJECTILE
  TransportSlotCount = 10
End
Object Crate
  KindOf = PARACHUTABLE CRATE
End
Object Box
  KindOf = CRATE
End
Object Humvee
  KindOf = VEHICLE
  Locomotor = SET_NORMAL TankTreads
  TransportSlotCount = 3
  Behavior = TransportContain ModuleTag_05
    PassengersAllowedToFire = Yes
    Slots = 5
    DamagePercentToUnits = 100%
    AllowInsideKindOf = INFANTRY
    ExitDelay = 250
    NumberOfExitPaths = 3
  End
End
Object Crawler
  KindOf = VEHICLE
  Locomotor = SET_NORMAL TankTreads
  Behavior = TransportContain ModuleTag_05
    Slots = 8
    InitialPayload = Guard 8
    HealthRegen%PerSec = 10
    DamagePercentToUnits = 10%
    ExitDelay = 250
  End
  Behavior = AssaultTransportAIUpdate ModuleTag_NewAI
    MembersGetHealedAtLifeRatio = 0.5
  End
End
Object Overfull
  KindOf = VEHICLE
  Locomotor = SET_NORMAL TankTreads
  Behavior = TransportContain ModuleTag_05
    Slots = 8
    InitialPayload = Guard 9
  End
End
Object Chinook
  KindOf = VEHICLE AIRCRAFT
  Locomotor = SET_NORMAL TankTreads
  Behavior = TransportContain ModuleTag_06
    Slots = 8
    DamagePercentToUnits = 100%
    AllowInsideKindOf = INFANTRY VEHICLE
    ForbidInsideKindOf = AIRCRAFT HUGE_VEHICLE
    ExitDelay = 100
    NumberOfExitPaths = 2
  End
End
Object Chapel
  KindOf = STRUCTURE
  Behavior = GarrisonContain ModuleTag_03
    ContainMax = 10
  End
End
Object Boxcar
  KindOf = TRANSPORT
  Geometry = BOX
  GeometryMajorRadius = 40.0
  GeometryMinorRadius = 4.0
  Behavior = RailroadBehavior ModuleTag_02
  End
  Behavior = GarrisonContain ModuleTag_03
    ContainMax = 8
  End
End
Object Bunker
  KindOf = STRUCTURE FS_BASE_DEFENSE GARRISONABLE_UNTIL_DESTROYED
  Behavior = GarrisonContain ModuleTag_03
    ContainMax = 5
    AllowAlliesInside = Yes
    AllowEnemiesInside = No
    AllowNeutralInside = No
  End
End
Object Firebase
  KindOf = STRUCTURE FS_BASE_DEFENSE
  Behavior = GarrisonContain ModuleTag_03
    ContainMax = 4
    IsEnclosingContainer = No
  End
End
Object Hospital
  KindOf = STRUCTURE
  Behavior = HealContain ModuleTag_05
    ContainMax = 10
    AllowInsideKindOf = INFANTRY
    TimeForFullHeal = 2000
  End
End
Object Bike
  KindOf = VEHICLE
  Locomotor = SET_NORMAL TankTreads
  Behavior = RiderChangeContain ModuleTag_16
    Rider1 = Ranger RIDER1 WEAPON_RIDER1 STATUS_RIDER1 BikeCommandSet SET_NORMAL
    Rider2 = Guard RIDER3 WEAPON_RIDER2 STATUS_RIDER2 BikeCommandSet SET_NORMAL
    Rider3 = Chinook RIDER3 WEAPON_RIDER3 STATUS_RIDER3 BikeCommandSet SET_NORMAL
    Rider4 = Burton RIDER4 WEAPON_RIDER4 STATUS_RIDER4 BikeCommandSet SET_SLUGGISH
    ScuttleDelay = 1500
    Slots = 1
    InitialPayload = Ranger 1
    AllowInsideKindOf = INFANTRY
    ExitDelay = 250
  End
End
Object Tunnel
  KindOf = STRUCTURE
  Behavior = TunnelContain ModuleTag_05
    TimeForFullHeal = 5000
  End
End
Object Clinic
  KindOf = STRUCTURE
  Behavior = HealContain ModuleTag_05
    ContainMax = 10
    AllowInsideKindOf = INFANTRY
  End
End
Object Parachute
  KindOf = PARACHUTE UNATTACKABLE
  Locomotor = SET_NORMAL ChuteCanopy
  Behavior = ParachuteContain ModuleTag_05
    ParachuteOpenDist = 25.0
    AllowInsideKindOf = INFANTRY PARACHUTABLE
    ContainMax = 5
    NumberOfExitPaths = 2
  End
End
Object Bomber
  Behavior = TransportContain ModuleTag_06
    Slots = 10
    AllowInsideKindOf = PROJECTILE
  End
End
Object Loader
  Behavior = TransportContain ModuleTag_06
    Slots = 2
    AllowInsideKindOf = INFANTRY DOZER
  End
End
Object Locked
  Behavior = TransportContain ModuleTag_06
    Slots = 2
    AllowAlliesInside = No
  End
End
Object Empty
  Behavior = TransportContain ModuleTag_06
  End
End
Object Wreck
  KindOf = HULK
  Locomotor = SET_NORMAL TankTreads
  TransportSlotCount = 1
End
Object Odd
  Behavior = TransportContain ModuleTag_06
    Slots = 2
    AllowInsideKindOf = INFANTRY HULK
  End
End
Object Fortress
  KindOf = VEHICLE
  Locomotor = SET_NORMAL TankTreads
  Behavior = OverlordContain ModuleTag_06
    Slots = 1
    PassengersAllowedToFire = Yes
  End
  Behavior = ObjectCreationUpgrade ModuleTag_09
    UpgradeObject = OCL_FortressBunker
    TriggeredBy = Upgrade_FortressBunker
  End
End
Object FortressBunker
  KindOf = PORTABLE_STRUCTURE
  Behavior = TransportContain ModuleTag_03
    Slots = 5
    PassengersAllowedToFire = Yes
    AllowInsideKindOf = INFANTRY
  End
End
Object Tower
  KindOf = VEHICLE
  Locomotor = SET_NORMAL TankTreads
  Behavior = OverlordContain ModuleTag_06
    Slots = 1
  End
End
Object Avenger
  KindOf = VEHICLE
  Locomotor = SET_NORMAL TankTreads
  Behavior = OverlordContain ModuleTag_06
    Slots = 1
    AllowInsideKindOf = PORTABLE_STRUCTURE
    PayloadTemplateName = AvengerTurret
  End
End
Object AvengerTurret
  KindOf = PORTABLE_STRUCTURE
End
Object Pod
  KindOf = VEHICLE
  Locomotor = SET_NORMAL TankTreads
  Behavior = OverlordContain ModuleTag_06
    Slots = 1
    PayloadTemplateName = Ranger
  End
End
Object Helix
  KindOf = VEHICLE AIRCRAFT
  Locomotor = SET_NORMAL TankTreads
  Behavior = HelixContain ModuleTag_29
    Slots = 5
    DamagePercentToUnits = 100%
    AllowInsideKindOf = INFANTRY VEHICLE PORTABLE_STRUCTURE
    ForbidInsideKindOf = AIRCRAFT
    ExitDelay = 100
    PassengersAllowedToFire = No
  End
  Behavior = PassengersFireUpgrade ModuleTag_34
    TriggeredBy = Upgrade_HelixBunker
  End
End
";

/// The list a fortress's upgrade runs: its bunker, made inside it.
const LISTS: &str = "ObjectCreationList OCL_FortressBunker
  CreateObject
    ObjectNames = FortressBunker
    ContainInsideSourceObject = Yes
  End
End
";

#[test]
fn transports_and_garrisons_convert_to_their_entries_and_riders_to_their_sizes() {
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[CONTAINERS]))
    };
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    rules.creation_lists.read(LISTS.as_bytes()).unwrap();
    rules
        .game_data
        .read(
            b"GameData\n UnitReallyDamagedThreshold = 0.35\n MaxTunnelCapacity = 10\n \
              WeaponBonus = GARRISONED RANGE 133%\n \
              WeaponBonus = GARRISONED DAMAGE 125%\nEnd\n",
        )
        .unwrap();
    let mut names = ImportNames::default();
    for object in rules.objects.objects() {
        names.unit_type(object, &rules).unwrap();
    }
    let names = names.into_production().into_projectiles();
    let type_name = |name: &str| TypeName::named(name);
    // The chapel's model gives two fire points, the game's `(10, 5)` and `(−10, 5)`.
    let mut stores = Stores::default();
    stores.additions.type_mut(&type_name("chapel")).fire_points = vec![[10.0, 5.0], [-10.0, 5.0]];
    // The Humvee's and the chapel's models name exit paths, the `n`th from the game's `(n, 1)` to
    // `(n, −2)`, besides a single one from `(0, 1)` to `(0, −2)`: the Humvee's riders leave by its
    // first three, its count, and the chapel's, a garrison's, as they do.
    let path = |x: f32| [[x, 1.0], [x, -2.0]];
    for container in ["humvee", "chapel"] {
        stores.additions.type_mut(&type_name(container)).exit_bones = ExitBones {
            single: Some(path(0.0)),
            numbered: vec![path(1.0), path(2.0), path(3.0), path(4.0)],
        };
    }
    // The hacker's hack converted; the nerd's did not.
    let hackers = BTreeMap::from([(
        type_name("hacker").declared().clone(),
        DeclaredName::new("hacker_hack").unwrap(),
    )]);
    let sources = ContainSources {
        rules: &rules,
        names: &names,
        hackers: &hackers,
    };
    ContainImport::of(sources, &mut stores).unwrap();
    let Stores {
        additions,
        modifiers,
        losses,
    } = stores;
    // Each type that walks and takes room of a transport rides, of that room: not the bomb,
    // which does not walk, nor the Chinook, of none. The crate, which a parachute takes, rides
    // though it does not walk, of a room; the box, which none takes, does not.
    let size = |size| RidesData {
        size: NonZeroU32::new(size).unwrap(),
    };
    let rides = [
        ("burton", 1),
        ("crate", 1),
        ("crusader", 3),
        ("dozer", 1),
        ("guard", 1),
        ("hacker", 1),
        ("humvee", 3),
        ("nerd", 1),
        ("overlord", 3),
        ("ranger", 1),
        ("wreck", 1),
    ]
    .map(|(name, room)| (type_name(name), size(room)));
    let riders: Vec<(TypeName, RidesData)> = additions
        .iter()
        .filter_map(|(name, added)| Some((name.clone(), added.rides?)))
        .collect();
    assert_eq!(riders, rides);
    let filters = |filters: &[&str]| -> Vec<FilterData> {
        filters
            .iter()
            .map(|filter| FilterData::parse(filter).unwrap())
            .collect()
    };
    let share = |billionths| Share::billionths(billionths).unwrap();
    let enter = |name: &str| {
        let added = additions.get(&type_name(name)).unwrap();
        added.enter.clone().unwrap()
    };
    // The Humvee takes 5 of its own player's infantry by their room, lets one out each 250 ms,
    // ⌈250 × 0.03⌉ = 8 frames, written back as ⌊8 × 100 / 3⌋ = 266 ms, kills each as it dies,
    // and lets its infantry fire from its place.
    let humvee = EnterData {
        action: DeclaredName::new("enter").unwrap(),
        capacity: 5,
        counts: RiderCount::Size,
        riders: filters(&["all:infantry"]),
        exit_ms: 266,
        damage: Share::ALL,
        full: Share::NONE,
        capture: false,
        payload: Vec::new(),
        fire: FireData::Center(TagFilterData::new([FilterTag {
            name: rules.names.infantry.clone(),
            negated: false,
        }])),
        fire_when: None,
        sight: false,
        modifier: None,
        open: None,
        assault: None,
        heals: false,
        network: false,
        changes: Vec::new(),
        scuttle_ms: None,
        work: Vec::new(),
        exit_paths: Vec::new(),
        lands: false,
    };
    // Its exit paths are on the engine's axes, `(x, −y)`.
    let paths = (1..=3)
        .map(|x| ExitPathData {
            start: [Num::int(x), Num::int(-1)],
            end: [Num::int(x), Num::int(2)],
            when: None,
        })
        .collect();
    assert_eq!(
        enter("humvee"),
        EnterData {
            exit_paths: paths,
            ..humvee.clone()
        }
    );
    // The loader takes 2 of infantry or of dozers, each a tag of the mode, lets them out at once,
    // keeps them as it dies, as its module gives no exit delay and no damage, and lets none fire.
    let loader = EnterData {
        capacity: 2,
        riders: filters(&["all:infantry", "all:dozer"]),
        exit_ms: 0,
        damage: Share::NONE,
        fire: FireData::None,
        ..humvee.clone()
    };
    assert_eq!(enter("loader"), loader);
    // The crawler comes with its 8 Guards, deals each 10 % of its life, the game's `f32` of
    // 0.100000001490116… to the nearest billionth, lets none fire, and lets out to fight those
    // above half their life as it is ordered to attack, and holds its heal on its riders. The one
    // of 9 Guards, past its room and of no assault, comes empty, and heals none.
    let crawler = EnterData {
        capacity: 8,
        damage: share(100_000_001),
        payload: vec![PayloadData {
            unit: type_name("guard").declared().clone(),
            count: 8,
        }],
        fire: FireData::None,
        assault: Some(share(500_000_000)),
        modifier: Some(DeclaredName::new("crawler_riders_heal").unwrap()),
        ..humvee.clone()
    };
    assert_eq!(enter("crawler"), crawler);
    assert_eq!(
        enter("overfull"),
        EnterData {
            damage: Share::NONE,
            exit_ms: 0,
            payload: Vec::new(),
            assault: None,
            modifier: None,
            ..crawler
        }
    );
    // The Chinook takes infantry or a vehicle, but an aircraft or a huge vehicle, each 100 ms,
    // ⌈100 × 0.03⌉ = 3 frames, apart.
    assert_eq!(
        enter("chinook"),
        EnterData {
            capacity: 8,
            riders: filters(&[
                "all:infantry:!aircraft:!huge_vehicle",
                "all:vehicle:!aircraft:!huge_vehicle"
            ]),
            exit_ms: 100,
            fire: FireData::None,
            ..humvee.clone()
        }
    );
    // The fortress takes its bunker's 5 infantry, which fire, once it holds its bunker's upgrade's
    // tag, the upgrade's name suffixed `created`; the Helix 5 infantry or vehicles but an aircraft,
    // each 100 ms apart, its infantry firing once it holds its passengers' upgrade's tag, the
    // upgrade's name suffixed `fire` (04-capabilities/interaction.md, A bunker is an entry a tag
    // opens; 04-capabilities/interaction.md, A rider's fire follows its container's tags). The
    // tower of no bunker's upgrade goes, as does the pod, whose payload is no portable structure,
    // and the Avenger takes no rider, its payload's turret folded into it (09-zero-hour.md, A
    // payload's portable structure is a part of its carrier).
    let opened = FilterTag {
        name: DeclaredName::new("upgrade_fortressbunker_created").unwrap(),
        negated: false,
    };
    assert_eq!(
        enter("fortress"),
        EnterData {
            damage: Share::NONE,
            exit_ms: 0,
            open: Some(TagFilterData::new([opened])),
            ..humvee.clone()
        }
    );
    assert_eq!(
        enter("helix"),
        EnterData {
            riders: filters(&["all:infantry:!aircraft", "all:vehicle:!aircraft"]),
            exit_ms: 100,
            fire_when: Some(TagFilterData::new([FilterTag {
                name: DeclaredName::new("upgrade_helixbunker_fire").unwrap(),
                negated: false,
            }])),
            ..humvee.clone()
        }
    );
    // The hospital takes 10 infantry, one each, of its own player, lets them out at once, and heals
    // each whole in 2,000 ms, 60 frames, a whole life ÷ 2 s = 0.5 of it a second, by its riders'
    // heal (04-capabilities/interaction.md, A container may heal its riders whole).
    assert_eq!(
        enter("hospital"),
        EnterData {
            capacity: 10,
            counts: RiderCount::One,
            riders: filters(&["all:infantry"]),
            exit_ms: 0,
            damage: Share::NONE,
            fire: FireData::None,
            modifier: Some(DeclaredName::new("hospital_riders_heal").unwrap()),
            heals: true,
            ..humvee.clone()
        }
    );
    assert_eq!(
        Toml::write(modifiers.of("hospital_riders_heal")),
        "[stats]\nlife_regen_share = \"0.5\"\n"
    );
    // The tunnel takes any unit of its own player but an aircraft, one each, into its player's
    // network of the game's 10, lets them out at once, and heals each whole in 5,000 ms, 150
    // frames, a whole life ÷ 5 s = 0.2 of it a second, 3,355,443 ÷ 2²⁴ the nearest a number
    // holds, with no exit (04-capabilities/interaction.md, A
    // container may share its riders with its player's others; 09-zero-hour.md, A tunnel
    // heals by its riders' modifier).
    assert_eq!(
        enter("tunnel"),
        EnterData {
            capacity: 10,
            counts: RiderCount::One,
            riders: filters(&["all:!aircraft"]),
            exit_ms: 0,
            damage: Share::NONE,
            fire: FireData::None,
            modifier: Some(DeclaredName::new("tunnel_riders_heal").unwrap()),
            network: true,
            ..humvee.clone()
        }
    );
    // The bike takes one infantry, of the Rangers it comes with and the Burtons, each its own
    // weapon set's tag, the tag a modifier of its name gives, and falls 1,500 ms, 45 frames,
    // after its rider got off (04-capabilities/interaction.md, A rider may change its container;
    // 04-capabilities/interaction.md, An empty container may fall). The Guard, of a model condition
    // of another rider, and the Chinook, which does not ride, go, a loss of the bike's once.
    let change = |unit: &str, tag: &str| ChangeData {
        unit: type_name(unit).declared().clone(),
        modifier: DeclaredName::new(tag).unwrap(),
    };
    assert_eq!(
        enter("bike"),
        EnterData {
            capacity: 1,
            damage: Share::NONE,
            fire: FireData::None,
            payload: vec![PayloadData {
                unit: type_name("ranger").declared().clone(),
                count: 1,
            }],
            changes: vec![
                change("ranger", "set_rider_1"),
                change("burton", "set_rider_4")
            ],
            scuttle_ms: Some(1500),
            ..humvee.clone()
        }
    );
    // The Internet Center takes 8 money hackers by their room, each 500 ms, 15 frames, apart,
    // deals each half its life as it dies, lets none fire, and has the hacker hack inside, by its
    // hack, where the nerd, of no hack, only rides (04-capabilities/interaction.md, A rider may
    // work inside).
    assert_eq!(
        enter("internetcenter"),
        EnterData {
            capacity: 8,
            riders: filters(&["all:money_hacker"]),
            exit_ms: 500,
            damage: share(500_000_000),
            fire: FireData::None,
            work: vec![WorkData {
                unit: type_name("hacker").declared().clone(),
                action: DeclaredName::new("hacker_hack").unwrap(),
            }],
            ..humvee.clone()
        }
    );
    assert_eq!(
        Toml::write(modifiers.of("set_rider_1")),
        "tags = [\"set_rider_1\"]\n"
    );
    assert_eq!(
        Toml::write(modifiers.of("tunnel_riders_heal")),
        "[stats]\nlife_regen_share = \"0.199999988079071044921875\"\n"
    );
    // The parachute holds one infantry or one unit of its kind `PARACHUTABLE`, past its
    // `ContainMax`, lets it out at once by no exit path, as it lands, and goes once empty.
    assert_eq!(
        enter("parachute"),
        EnterData {
            capacity: 1,
            counts: RiderCount::One,
            riders: filters(&["all:infantry", "all:parachutable"]),
            exit_ms: 0,
            damage: Share::NONE,
            fire: FireData::None,
            scuttle_ms: Some(0),
            lands: true,
            ..humvee.clone()
        }
    );
    // The chapel takes 10 infantry of anyone but those of `NO_GARRISON`, one each, all at once,
    // and none at the game's 0.35 of its life, 0.349999994… to the nearest billionth, or below;
    // it takes its first rider's side, holds the garrison's modifier on its riders, lets them see
    // from it, and lets them fire from its points, `(x, −y)` on the engine's ground.
    let point = |x: i64, z: i64| [Num::int(x), Num::int(z)];
    let chapel = EnterData {
        action: humvee.action,
        capacity: 10,
        counts: RiderCount::One,
        riders: filters(&["all:infantry:!no_garrison"]),
        exit_ms: 0,
        damage: Share::NONE,
        full: share(349_999_994),
        capture: true,
        payload: Vec::new(),
        fire: FireData::Points(vec![point(10, -5), point(-10, -5)]),
        fire_when: None,
        sight: true,
        modifier: Some(DeclaredName::new("garrisoned").unwrap()),
        open: None,
        assault: None,
        heals: false,
        network: false,
        changes: Vec::new(),
        scuttle_ms: None,
        work: Vec::new(),
        exit_paths: Vec::new(),
        lands: false,
    };
    assert_eq!(enter("chapel"), chapel);
    // The bunker, a faction's, takes its allies alone, lasts until it dies, and lets its riders
    // fire from its place, of no fire point; the fire base's riders fire from it too, of its
    // station points.
    let bunker = EnterData {
        capacity: 5,
        riders: filters(&["allies:infantry:!no_garrison"]),
        full: Share::NONE,
        capture: false,
        fire: FireData::Center(TagFilterData::new([])),
        ..chapel
    };
    assert_eq!(enter("bunker"), bunker);
    assert_eq!(
        enter("firebase"),
        EnterData {
            capacity: 4,
            riders: filters(&["all:infantry:!no_garrison"]),
            full: share(349_999_994),
            ..bunker
        }
    );
    // A train's car of 80 by 8 lets its riders out by four paths on each side, while it holds the
    // side's tag: at 30 and 10 either way along it, from 5 beside its middle, 1 off it, to 40. Its
    // left is the game's north, the engine's −z.
    let path = |x: i64, side: i64, tag: &str| ExitPathData {
        start: point(x, 5 * side),
        end: point(x, 40 * side),
        when: Some(TagFilterData::new([FilterTag {
            name: DeclaredName::new(tag).unwrap(),
            negated: false,
        }])),
    };
    let sides = [("evac_left", -1), ("evac_right", 1)];
    let paths = sides.map(|(tag, side)| [-30, 10, -10, 30].map(|x| path(x, side, tag)));
    assert_eq!(enter("boxcar").exit_paths, paths.concat());
    // Each other module, and each container no tag of the mode can say who rides, goes: the clinic,
    // which heals in no time; the bomber, which takes no unit that rides; the locked, which takes
    // no ally; the empty, of no room; the odd, of a rider kind no tag says, the wreck's. The fire
    // base's station points, the overfull's payload and the Chinook's two exit paths are lost.
    let dropped = losses.dropped(|loss| match loss {
        ImportLoss::Contain(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(dropped.len(), losses.losses().len());
    assert_eq!(
        dropped,
        [
            ("Bike", ContainDropCause::RiderChange),
            ("Bomber", ContainDropCause::NoRider),
            ("Chinook", ContainDropCause::ExitPaths),
            ("Clinic", ContainDropCause::BadNumber),
            ("Empty", ContainDropCause::NoRoom),
            ("Firebase", ContainDropCause::StationPoints),
            ("Locked", ContainDropCause::Relations),
            ("Odd", ContainDropCause::Kinds),
            ("Overfull", ContainDropCause::Payload),
            ("Pod", ContainDropCause::Overlord),
            ("Tower", ContainDropCause::Overlord),
        ]
    );
    let converted: Vec<&str> = additions
        .iter()
        .filter(|(_, added)| added.enter.is_some())
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(
        converted,
        [
            "bike",
            "boxcar",
            "bunker",
            "chapel",
            "chinook",
            "crawler",
            "firebase",
            "fortress",
            "fortressbunker",
            "helix",
            "hospital",
            "humvee",
            "internetcenter",
            "loader",
            "overfull",
            "parachute",
            "tunnel"
        ]
    );
    // The garrison's modifier adds the game's 1.33 less 1 to the range and 0.25 to the damage.
    let range = game_float::to_num(1.33_f32 - 1.0).unwrap();
    assert_eq!(
        Toml::write(modifiers.of(rules.names.garrisoned.as_str())),
        format!("[stats]\ngarrison_damage = \"0.25\"\ngarrison_range = \"{range}\"\n")
    );
    // The crawler's riders regain 10 % of their most life a second, the game's `f32` of 10 ÷ 100
    // (04-capabilities/stats.md, A rider regenerates).
    let heal = game_float::to_num(10.0_f32 / 100.0).unwrap();
    assert_eq!(
        Toml::write(modifiers.of("crawler_riders_heal")),
        format!("[stats]\nlife_regen_share = \"{heal}\"\n")
    );
}
