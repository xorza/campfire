use campfire_codec::{Toml, TomlTable};

use super::*;

#[test]
fn the_lan_build_alias_builds_the_check_and_each_binary_it_runs_with_the_tests_features() {
    let mut alias: TomlTable = Toml::parse(include_str!("../../../../.cargo/config.toml")).unwrap();
    alias = alias
        .take("alias")
        .expect("the cargo configuration holds aliases")
        .unwrap();
    let words: Vec<String> = alias
        .take("lan-build")
        .expect("the cargo configuration holds the `lan-build` alias")
        .unwrap();
    // The tests' selection and features, so the build takes the units the tests built
    // (02-engine-core.md, The LAN check builds in the dev profile).
    assert_eq!(words[..3], ["build", "--workspace", "--all-features"]);
    let mut built: Vec<&str> = words
        .windows(2)
        .filter(|pair| pair[0] == "--bin")
        .map(|pair| pair[1].as_str())
        .collect();
    built.sort_unstable();
    let mut run = vec!["campfire-lan-check"];
    run.extend(Binaries::NAMES);
    run.sort_unstable();
    assert_eq!(built, run);
}
