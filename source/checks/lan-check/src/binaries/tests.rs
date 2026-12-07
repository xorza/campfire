use campfire_codec::{Toml, TomlTable};

use super::*;

#[test]
fn the_lan_build_alias_builds_the_check_and_each_binary_it_runs() {
    let mut alias: TomlTable = Toml::parse(include_str!("../../../../.cargo/config.toml")).unwrap();
    alias = alias
        .take("alias")
        .expect("the cargo configuration holds aliases")
        .unwrap();
    let words: Vec<String> = alias
        .take("lan-build")
        .expect("the cargo configuration holds the `lan-build` alias")
        .unwrap();
    assert_eq!(words[..2], ["build", "--bins"]);
    let mut built: Vec<&str> = words
        .windows(2)
        .filter(|pair| pair[0] == "-p")
        .map(|pair| pair[1].as_str())
        .collect();
    built.sort_unstable();
    let mut run = vec!["campfire-lan-check"];
    run.extend(Binaries::NAMES);
    run.sort_unstable();
    assert_eq!(built, run);
}
