use std::slice;

use campfire_test_packages::TestMode;
use campfire_values::Scalar;

use super::*;
use crate::shell::shell_binding::samples;

#[test]
fn the_shells_campaigns_play_the_modes_maps_at_its_options_values() {
    // The skirmish mode holds the map `field`, and its option `difficulty` the values 0 to 2.
    let mode = TestMode::Skirmish.packages().read();
    let maps = mode.maps().unwrap();
    let option = |name: &str, value| OptionValue {
        name: samples::name(name),
        value: Scalar::Int(value),
    };
    let hard = option("difficulty", 2);
    let plays = slice::from_ref(&hard);
    let mut campaigns =
        ShellCampaigns::of(&samples::campaigns(), plays, &maps, mode.data()).unwrap();
    // No run before a pick; the pick's from its first mission.
    assert_eq!(campaigns.run(hard.clone()), None);
    campaigns.pick(1);
    let missions = samples::campaigns()[1].missions.clone();
    assert_eq!(
        campaigns.run(hard.clone()),
        Some(CampaignRun::new(missions, hard))
    );
    // A map the mode lacks, an option it lacks, and a value it does not offer.
    let mut lost = samples::campaigns();
    lost[0].missions.push(MapName::parse("nowhere").unwrap());
    let refused = |campaigns: &[ShellCampaign], plays: &[OptionValue]| {
        ShellCampaigns::of(campaigns, plays, &maps, mode.data()).unwrap_err()
    };
    assert!(matches!(
        refused(&lost, &[]),
        ShellLoadError::CampaignMap(map) if map.to_string() == "nowhere"
    ));
    assert!(matches!(
        refused(&samples::campaigns(), &[option("speed", 0)]),
        ShellLoadError::Campaign(SetupBindError::Option(name)) if name.as_str() == "speed"
    ));
    assert!(matches!(
        refused(&samples::campaigns(), &[option("difficulty", 99)]),
        ShellLoadError::Campaign(SetupBindError::OptionValue {
            value: Scalar::Int(99),
            ..
        })
    ));
}
