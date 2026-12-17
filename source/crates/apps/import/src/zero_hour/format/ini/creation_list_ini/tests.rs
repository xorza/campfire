use super::*;
use crate::zero_hour::format::ini::deliver_payload_ini::IniDeliveryPayload;

/// A tank's death of its hulk and a debris piece, a turret's of a random force, and a payload.
const LISTS: &str = "ObjectCreationList OCL_TankDeath
  CreateObject
    ObjectNames = DeadTankHulk
    Disposition = SEND_IT_FLYING
    DispositionIntensity = 0.1
  End
  CreateDebris
    ModelNames = GXDebris_D01 GXDebris_D02
    Offset = X:17.5 Y:2.0 Z:10.0
    Mass = 5.0
    Count = 2
    Disposition = SEND_IT_FLYING
    DispositionIntensity = 2.5
    BounceSound = VehicleDebris
  End
End
ObjectCreationList OCL_TankTurret
  CreateDebris
    ModelNames        = AVTurret
    Mass              = 50.0
    Disposition       = RANDOM_FORCE INHERIT_VELOCITY
    MinForceMagnitude = 100
    MaxForceMagnitude = 150
    MinForcePitch     = 85
    MaxForcePitch     = 90
    SpinRate          = 300
  End
  DeliverPayload
    Transport = Plane
    StartAtPreferredHeight = No
    StartAtMaxSpeed = Yes
    Payload = Bomb 3
    Payload = Shell
    DropOffset = X:0 Y:0 Z:-2
    VisibleItemsDroppedPerInterval = 2
    VisibleNumBones = 6
    VisibleDropBoneBaseName = Wing
    DiveStartDistance = 500
    DiveEndDistance = 300
    StrafingWeaponSlot = SECONDARY
    StrafeLength = 450
    StrafeWeaponFX = FX_Hit
    DeliveryDecal
      Texture = Scorch
    End
  End
End
ObjectCreationList OCL_Storm
  Attack
    WeaponSlot = SECONDARY
    NumberOfShots = 9
    DeliveryDecalRadius = 200
    DeliveryDecal
      Texture = Storm
    End
  End
  Attack
  End
End
ObjectCreationList OCL_Ambush
  CreateObject
    ObjectNames = Rebel
    Count = 4
    SpreadFormation = Yes
    MinDistanceAFormation = 20.0
    MinDistanceBFormation = 30.0
    MaxDistanceFormation = 400.0
    FadeIn = Yes
    FadeTime = 3000
    DiesOnBadLand = Yes
  End
End
";

#[test]
fn a_list_reads_its_creations_and_counts_the_rest_by_kind() {
    let mut ini = CreationListIni::default();
    ini.read(LISTS.as_bytes()).unwrap();
    let death = &ini.lists()["OCL_TankDeath"];
    let flying = Disposition {
        send_it_flying: true,
        ..Disposition::NONE
    };
    assert_eq!(
        death[0],
        CreationNugget::Objects(Creation {
            names: vec!["DeadTankHulk".to_owned()],
            disposition: flying,
            intensity: 0.1,
            ..Creation::new()
        })
    );
    assert_eq!(
        death[1],
        CreationNugget::Debris(Creation {
            names: vec!["GXDebris_D01".to_owned(), "GXDebris_D02".to_owned()],
            offset: [17.5, 2.0, 10.0],
            count: 2,
            mass: 5.0,
            disposition: flying,
            intensity: 2.5,
            ..Creation::new()
        })
    );
    let turret = &ini.lists()["OCL_TankTurret"];
    assert_eq!(
        turret[0],
        CreationNugget::Debris(Creation {
            names: vec!["AVTurret".to_owned()],
            mass: 50.0,
            disposition: Disposition {
                random_force: true,
                inherit_velocity: true,
                ..Disposition::NONE
            },
            force: [100.0, 150.0],
            pitch: [85.0, 90.0],
            spin: Some(300.0),
            ..Creation::new()
        })
    );
    // A delivery reads its transport, each payload of its count or of 1, its drop's offset, its
    // visible items, its dive, its strafe's slot and whether it names an effect, but not its
    // strafe's length, which the game uses nowhere; the rest stays as the nugget starts it.
    let payload = |object: &str, count| IniDeliveryPayload {
        object: object.to_owned(),
        count,
    };
    assert_eq!(
        turret[1],
        CreationNugget::Deliver(IniDeliverPayload {
            transport: Some("Plane".to_owned()),
            starts_at_height: false,
            starts_at_speed: true,
            payloads: vec![payload("Bomb", 3), payload("Shell", 1)],
            drop_offset: [0.0, 0.0, -2.0],
            visible_per_drop: 2,
            visible_bones: 6,
            visible_bone: Some("Wing".to_owned()),
            dive: [500.0, 300.0],
            strafe_slot: Some(WeaponSlot::Secondary),
            strafe_effect: true,
            ..IniDeliverPayload::new()
        })
    );
    // An ambush reads its spread, its fade and its death on bad land, but not its fade's time.
    assert_eq!(
        ini.lists()["OCL_Ambush"],
        [CreationNugget::Objects(Creation {
            names: vec!["Rebel".to_owned()],
            count: 4,
            spread: IniSpread {
                spreads: true,
                near: [20.0, 30.0],
                far: 400.0,
            },
            fade_in: true,
            dies_on_bad_land: true,
            ..Creation::new()
        })]
    );
    // An attack reads its slot, its shots and its decal of its radius, of `PRIMARY`, 1 and none
    // of 0 by default.
    assert_eq!(
        ini.lists()["OCL_Storm"],
        [
            CreationNugget::Attack(IniAttack {
                slot: WeaponSlot::Secondary,
                shots: 9,
                decal: IniDecal {
                    texture: "Storm".to_owned(),
                    ..IniDecal::new()
                },
                decal_radius: 200.0,
            }),
            CreationNugget::Attack(IniAttack {
                slot: WeaponSlot::Primary,
                shots: 1,
                decal: IniDecal::new(),
                decal_radius: 0.0,
            }),
        ]
    );
    // A disposition of no name the game lists, a nugget of none, a formation of fewer than no
    // aircraft, and a strafe or an attack of no weapon slot are refused.
    let refused = |from: &str, to: &str| {
        CreationListIni::default()
            .read(LISTS.replacen(from, to, 1).as_bytes())
            .unwrap_err()
    };
    assert_eq!(
        refused("SEND_IT_FLYING", "SEND_IT_AWAY"),
        IniError::NotListed { line: 4 }
    );
    assert_eq!(
        refused("  DeliverPayload", "  DeliverPizza"),
        IniError::NotBlock { line: 28 }
    );
    assert_eq!(
        refused("Transport = Plane", "FormationSize = -1"),
        IniError::Range { line: 29 }
    );
    assert_eq!(
        refused("Transport = Plane", "StrafingWeaponSlot = FOURTH"),
        IniError::WeaponSlot { line: 29 }
    );
    assert_eq!(
        refused("  WeaponSlot = SECONDARY", "  WeaponSlot = FOURTH"),
        IniError::WeaponSlot { line: 50 }
    );
}
