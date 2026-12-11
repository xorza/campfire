use std::collections::BTreeMap;
use std::panic;

use super::*;

#[test]
fn a_value_writes_compact_and_parses_back_and_bad_text_fails() {
    let value = BTreeMap::from([("a", vec![1, 2])]);
    assert_eq!(Json::write(&value), r#"{"a":[1,2]}"#);
    assert_eq!(
        Json::parse::<BTreeMap<String, Vec<u8>>>(r#"{"a":[1,2]}"#).unwrap()["a"],
        [1, 2]
    );
    assert!(Json::parse::<Vec<u8>>("[1,").is_err());
    assert!(panic::catch_unwind(|| Json::write(&BTreeMap::from([((1, 2), 3)]))).is_err());
    // Into a text sink, the same text, a string's escapes and its letters past ASCII whole.
    let text = BTreeMap::from([("ä \"q\"", "é\n")]);
    let mut out = String::new();
    Json::write_into(&text, &mut out).unwrap();
    assert_eq!(out, Json::write(&text));
    // Moved into another type of the same JSON, and refused by one of other JSON.
    let moved: BTreeMap<String, Vec<u16>> = Json::convert(&value).unwrap();
    assert_eq!(moved["a"], [1, 2]);
    assert!(Json::convert::<_, Vec<u8>>(&value).is_err());
}

/// A member holding its default goes, compared by value, `-0.0` as `0` and `1.0` as `1`,
/// through each element of an array; one of another value stays, as does a path that leads
/// nowhere; and a `{}` default after its members removes the object they emptied, not one
/// that keeps a member.
#[test]
fn a_pruned_write_leaves_out_each_default_its_path_holds() {
    let document: serde_json::Value = Json::parse(
        r#"{"nodes":[{"r":[-0.0,0.0,0.0,1.0],"t":[1,0,0]},{"r":[0,0,0,1]},7],
            "m":[{"pbr":{"f":1.0}},{"pbr":{"f":1,"g":2}}],"k":"a"}"#,
    )
    .unwrap();
    let defaults = [
        JsonDefault {
            path: &["nodes", "*", "r"],
            value: "[0,0,0,1]",
        },
        JsonDefault {
            path: &["nodes", "*", "t"],
            value: "[0,0,0]",
        },
        JsonDefault {
            path: &["m", "*", "pbr", "f"],
            value: "1",
        },
        JsonDefault {
            path: &["m", "*", "pbr"],
            value: "{}",
        },
        JsonDefault {
            path: &["absent", "*", "x"],
            value: "0",
        },
        JsonDefault {
            path: &["k"],
            value: "\"b\"",
        },
    ];
    assert_eq!(
        Json::write_pruned(&document, &defaults),
        r#"{"k":"a","m":[{},{"pbr":{"g":2}}],"nodes":[{"t":[1,0,0]},{},7]}"#
    );
    // An `f32` member keeps its own shortest text through the prune.
    let turn = BTreeMap::from([("r", [0.707_106_77_f32, 0.0, 0.0, 0.707_106_77])]);
    assert_eq!(
        Json::write_pruned(&turn, &defaults),
        r#"{"r":[0.70710677,0.0,0.0,0.70710677]}"#
    );
}

/// Each `f32` writes as its own shortest text, which reads back through an `f64` to its
/// bits, where `convert` writes the `f64`'s: of a sweep of every exponent's mantissas and
/// the signed zeros, each reads back, and none is longer than the `f64`'s text.
#[test]
fn an_f32_writes_as_its_shortest_text_and_reads_back_to_its_bits() {
    let bounds = [-17.125_175_f32, 0.1, 1.0e-7];
    assert_eq!(
        Json::write(&Json::f32s::<serde_json::Value>(&bounds).unwrap()),
        "[-17.125175,0.1,1e-7]"
    );
    assert_eq!(
        Json::write(&Json::convert::<_, serde_json::Value>(&bounds).unwrap()),
        "[-17.12517547607422,0.10000000149011612,1.0000000116860974e-7]"
    );
    let sweep: Vec<f32> = (0..256_u32)
        .flat_map(|exponent| {
            [0, 1, 0x2a_aaab, 0x7f_ffff].map(|mantissa| (exponent << 23) | mantissa)
        })
        .flat_map(|bits| [f32::from_bits(bits), -f32::from_bits(bits)])
        .filter(|value| value.is_finite())
        .chain([0.0, -0.0])
        .collect();
    let short: Vec<serde_json::Value> = Json::f32s(&sweep).unwrap();
    for (value, number) in sweep.iter().zip(&short) {
        let read = number.as_f64().unwrap();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a reader's rounding to f32"
        )]
        let read = read as f32;
        assert_eq!(read.to_bits(), value.to_bits(), "{value:?}");
        let long = Json::write(&f64::from(*value));
        assert!(Json::write(number).len() <= long.len(), "{value:?}");
    }
}
