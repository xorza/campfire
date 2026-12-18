use std::num::NonZeroU32;

use campfire_codec::Toml;
use campfire_common::DeclaredName;
use campfire_math::Num;

use super::*;

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct File {
    on_death: OnDeathData,
}

#[test]
fn a_death_reads_by_its_name_or_as_its_ways_and_writes_back() {
    let read = |text: &str| Toml::parse::<File>(text).map(|file| file.on_death);
    // A way of every death, of weight 1, kept 2500 ms; and one of crushes alone, of weight 10
    // and 2 hundredths more for each whole most life of overkill, kept 500 to 600 ms.
    let crushed = DeathWayData {
        deaths: vec![DeclaredName::new("crushed").unwrap()],
        weight: NonZeroU32::new(10).unwrap(),
        overkill_percent: Num::int(2),
        keep_ms: 500,
        spread_ms: 100,
        ..DeathWayData::kept(0)
    };
    let ways = OnDeathData::Ways(vec![DeathWayData::kept(2500), crushed]);
    let text = "on_death = { ways = [{ keep_ms = 2500 }, { deaths = [\"crushed\"], \
                weight = 10, overkill_percent = \"2\", keep_ms = 500, spread_ms = 100 }] }";
    for (text, death) in [
        (r#"on_death = "stay""#, OnDeathData::Stay),
        (r#"on_death = "despawn""#, OnDeathData::Despawn),
        (text, ways),
    ] {
        assert_eq!(read(text).unwrap(), death, "{text}");
        let written = Toml::write(&File {
            on_death: death.clone(),
        });
        assert_eq!(read(&written).unwrap(), death, "{written}");
    }
    // A way of no weight, a name of no death, a way of no keep and a field of none fail.
    for wrong in [
        "on_death = { ways = [{ keep_ms = 1, weight = 0 }] }",
        r#"on_death = "linger""#,
        "on_death = { ways = [{}] }",
        "on_death = { keep_ms = 2500 }",
    ] {
        assert!(read(wrong).is_err(), "{wrong}");
    }
}
