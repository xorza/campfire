use campfire_codec::Toml;

use super::*;

#[test]
fn a_limit_is_a_count_above_0_or_an_option_and_never_both() {
    let read = |text: &str| Toml::parse::<ModeLimitsData>(text);
    let read = read("hero = { count = 1 }\nsuperweapon = { option = \"superweapon_limit\" }");
    let declared = |name: &str| DeclaredName::new(name).unwrap();
    let limits = BTreeMap::from([
        (declared("hero"), LimitData::Count(NonZeroU32::MIN)),
        (
            declared("superweapon"),
            LimitData::Option(declared("superweapon_limit")),
        ),
    ]);
    assert_eq!(read.unwrap(), ModeLimitsData(limits));
    for refused in [
        "hero = { count = 0 }",
        "hero = { count = 1, option = \"a\" }",
        "hero = { most = 1 }",
        "hero = 1",
    ] {
        assert!(Toml::parse::<ModeLimitsData>(refused).is_err(), "{refused}");
    }
}
