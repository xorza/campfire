use super::*;

#[test]
fn an_input_is_its_name_then_its_value_in_its_declared_type() {
    let types = |name: &str| match name {
        "hero" => Some(InputType::String),
        "spells" => Some(InputType::StringList),
        "money" => Some(InputType::Int),
        _ => None,
    };
    let hero = ModeInput {
        name: "hero",
        value: InputValue::String("rime"),
    };
    let spells = ModeInput {
        name: "spells",
        value: InputValue::StringList(vec!["haste", "mend"]),
    };
    let encode = |input: &ModeInput<'_>| {
        let mut body = Vec::new();
        input.encode_into(&mut body);
        body
    };
    // A string is its length and bytes; a list its count, then each string.
    let body = encode(&hero);
    assert_eq!(body, [&[4][..], b"hero", &[4], b"rime"].concat());
    assert_eq!(ModeInput::decode(&body, types), Some(hero.clone()));
    let body = encode(&spells);
    let expected = [&[6][..], b"spells", &[2, 5], b"haste", &[4], b"mend"].concat();
    assert_eq!(body, expected);
    assert_eq!(ModeInput::decode(&body, types), Some(spells.clone()));
    // An integer is its zigzag varint: 4000 is 8000, 0x40 with the high bit, then 8000 >> 7, 62.
    let money = ModeInput {
        name: "money",
        value: InputValue::Int(4000),
    };
    let body = encode(&money);
    assert_eq!(body, [&[5][..], b"money", &[0xC0, 62]].concat());
    assert_eq!(ModeInput::decode(&body, types), Some(money));

    // A name the mode does not declare, a value of another type, a short body and trailing
    // bytes: none decodes.
    let unknown = ModeInput {
        name: "pet",
        value: InputValue::String("owl"),
    };
    let as_list = ModeInput {
        name: "hero",
        value: InputValue::StringList(vec!["rime"]),
    };
    let as_text = ModeInput {
        name: "money",
        value: InputValue::String("4000"),
    };
    let hero = encode(&hero);
    for flawed in [
        encode(&unknown),
        encode(&as_list),
        encode(&as_text),
        hero[..hero.len() - 1].to_vec(),
        [hero.as_slice(), &[0]].concat(),
    ] {
        assert_eq!(ModeInput::decode(&flawed, types), None, "{flawed:?}");
    }

    // A payload holds each as a command to the mode: one command, to a capability, 1, of index 8.
    let mut payload = Vec::new();
    spells.write_payload(&mut vec![0xff], &mut payload);
    assert_eq!(payload[..3], [1, 1, 8]);
    let mut bodies = Vec::new();
    assert!(Command::read(&payload, |command, _| {
        assert_eq!(command.to, Addressee::Capability(Capability::Mode));
        bodies.push(command.body);
    }));
    assert_eq!(bodies, [expected.as_slice()]);
}
