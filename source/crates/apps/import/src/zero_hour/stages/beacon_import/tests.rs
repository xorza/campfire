use super::*;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::object_ini::ObjectFiles;
use crate::zero_hour::format::ini::object_ini::ObjectIni;

/// A beacon of no collision, of no health, that pulses each 1000 ms for 500; a second one,
/// each 1001 ms for the default's 15 frames; and a third, of no pulse.
const OBJECTS: &str = "Object MultiplayerBeacon
  KindOf = UNATTACKABLE SELECTABLE NO_COLLIDE ALWAYS_VISIBLE ALWAYS_SELECTABLE
  Body = InactiveBody ModuleTag_01
  End
  ClientUpdate = BeaconClientUpdate ModuleTag_02
RadarPulseFrequency = 1000
RadarPulseDuration = 500
  End
End
Object OtherBeacon
  ClientUpdate = BeaconClientUpdate ModuleTag_01
RadarPulseFrequency = 1001
  End
End
Object QuietBeacon
End
";

/// America and China, playable, each naming its beacon when given one, and the observer,
/// whose beacon no player places.
fn templates(america: Option<&str>, china: Option<&str>) -> String {
    let beacon = |name: Option<&str>| {
        name.map_or_else(String::new, |name| format!("  BeaconName = {name}\n"))
    };
    format!(
        "PlayerTemplate FactionObserver\n  BeaconName = Nothing\nEnd\n\
         PlayerTemplate FactionAmerica\n  PlayableSide = Yes\n{}End\n\
         PlayerTemplate FactionChina\n  PlayableSide = Yes\n{}End\n",
        beacon(america),
        beacon(china)
    )
}

/// What the import makes of templates and settings: the mode's beacons, the types it made,
/// by name, and its losses.
#[derive(Debug)]
struct Imported {
    beacons: Option<BeaconImport>,
    typed: Vec<String>,
    losses: Vec<ImportLoss>,
}

/// What the import makes of `templates` and of the settings `settings`.
fn beacons(templates: &str, settings: &str) -> Result<Imported, ZeroHourError> {
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.templates.read(templates.as_bytes()).unwrap();
    rules.multiplayer.read(settings.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    let mut losses = LossLog::default();
    let beacons = BeaconImport::of(&rules, &mut names, &mut losses)?;
    let names = names.into_production().into_projectiles();
    let typed = (names.types())
        .map(|named| named.name.declared().to_string())
        .collect();
    Ok(Imported {
        beacons,
        typed,
        losses: losses.losses().to_vec(),
    })
}

#[test]
fn the_mode_places_the_first_playable_templates_beacon_up_to_the_installs_most() {
    let declared = |name: &str| campfire_common::DeclaredName::new(name).unwrap();
    // The install's settings of none: three, of America's beacon, China's other one a loss.
    let both = templates(Some("MultiplayerBeacon"), Some("OtherBeacon"));
    // Its pulse each 30 frames + 1, 1033 ms, of 15 frames, 500 ms.
    let Imported {
        beacons: imported,
        typed,
        losses,
    } = beacons(&both, "").unwrap();
    let imported = imported.unwrap();
    assert_eq!(
        imported.patch,
        ModeBeaconPatch {
            unit: Some(declared("multiplayerbeacon")),
            most: NonZeroU8::new(3),
        }
    );
    let pulse = imported.pulse.unwrap();
    assert_eq!(
        pulse,
        IniBeaconPulse {
            between_frames: 30,
            life_frames: 15,
        }
    );
    assert_eq!([pulse.every_ms(), pulse.life_ms()], [1033, 500]);
    assert_eq!(typed, ["multiplayerbeacon"]);
    assert_eq!(
        losses,
        [ImportLoss::Beacon {
            template: "FactionChina".to_owned(),
            beacon: "OtherBeacon".to_owned(),
        }]
    );
    // A most of 5; China naming none, or America's own, is no loss.
    let settings = "MultiplayerSettings\n  MaxBeaconsPerPlayer = 5\nEnd\n";
    for china in [None, Some("MultiplayerBeacon")] {
        let one = templates(Some("MultiplayerBeacon"), china);
        let Imported {
            beacons, losses, ..
        } = beacons(&one, settings).unwrap();
        assert_eq!(beacons.unwrap().patch.most, NonZeroU8::new(5));
        assert_eq!(losses, []);
    }
    // China's alone when America names none: 1001 ms are 30.03 frames, rounded up to 31, a
    // pulse each 32, 1066.7 ms, rounded to 1067. A beacon of no pulse has none.
    let other = beacons(&templates(None, Some("OtherBeacon")), "").unwrap();
    let other = other.beacons.unwrap();
    assert_eq!(other.patch.unit, Some(declared("otherbeacon")));
    let pulse = other.pulse.unwrap();
    assert_eq!(pulse.between_frames, 31);
    assert_eq!([pulse.every_ms(), pulse.life_ms()], [1067, 500]);
    let quiet = beacons(&templates(Some("QuietBeacon"), None), "").unwrap();
    assert_eq!(quiet.beacons.unwrap().pulse, None);
    // None at a most of 0 or when no playable template names one, the observer's not
    // placed.
    let zero = "MultiplayerSettings\n  MaxBeaconsPerPlayer = 0\nEnd\n";
    let none = beacons(&both, zero).unwrap();
    assert!(none.beacons.is_none());
    assert_eq!(none.typed, Vec::<String>::new());
    assert!(
        beacons(&templates(None, None), "")
            .unwrap()
            .beacons
            .is_none()
    );
    // A beacon that is no object is an error.
    let missing = beacons(&templates(Some("Nowhere"), None), "");
    assert!(matches!(missing, Err(ZeroHourError::NoBeaconObject(name)) if name == "Nowhere"));
    // A pulse of a negative time fails to read.
    let negative = "Object A\n ClientUpdate = BeaconClientUpdate M\n  RadarPulseDuration = -1\n \
                    End\nEnd\n";
    let read = ObjectFiles::default().read(negative.as_bytes());
    assert_eq!(read.unwrap_err(), IniError::Range { line: 3 });
}
