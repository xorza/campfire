use std::num::NonZeroU32;

use campfire_visibility::Visibility;

use campfire_codec::Toml;
use campfire_common::PlayerSlot;
use campfire_sim::{MatchRate, StableId};

use super::*;
use crate::script_host::error::ScriptError;
use crate::scripts::error::{CallError, FailureKind};
use crate::scripts::script_text::ScriptText;
use crate::scripts::script_value::script_list::ScriptList;
use crate::scripts::state_decl::state_field_decl::{Audience, StateFieldDecl};
use crate::scripts::view::unit::Unit;

#[test]
fn a_field_starts_at_its_default_or_its_types_zero() {
    let text = |text: &str| Some(StateDefault::Text(text.to_owned()));
    let cases = [
        (
            (StateType::Int, Some(StateDefault::Int(4))),
            Some(StateValue::Int(4)),
        ),
        ((StateType::Int, None), Some(StateValue::Int(0))),
        (
            (StateType::Num, Some(StateDefault::Int(2))),
            Some(StateValue::Num(Num::from_int(2).unwrap())),
        ),
        (
            (StateType::Num, text("0.5")),
            Some(StateValue::Num(Num::HALF)),
        ),
        (
            (StateType::Bool, Some(StateDefault::Bool(true))),
            Some(StateValue::Bool(true)),
        ),
        (
            (StateType::String, text("pick")),
            Some(StateValue::Text("pick".into())),
        ),
        ((StateType::Unit, None), Some(StateValue::Unit(None))),
        (
            (StateType::UnitList, None),
            Some(StateValue::UnitList(Vec::new())),
        ),
        ((StateType::Vec, None), Some(StateValue::Vec(Vec3::ZERO))),
        // Defaults not of the type.
        ((StateType::Int, text("4")), None),
        ((StateType::Num, text("half")), None),
        ((StateType::Bool, Some(StateDefault::Int(1))), None),
        ((StateType::Unit, Some(StateDefault::Int(0))), None),
    ];
    for ((kind, default), initial) in cases {
        let declared = format!("{kind:?} {default:?}");
        let decl = StateDecl::new(kind, default);
        // A field's type is its first value's.
        assert!(
            decl.as_ref().is_none_or(|decl| decl.kind() == kind),
            "{declared}"
        );
        // A field writes its type, its first value as its default, and its audience, and reads
        // back to itself.
        if let Some(decl) = &decl {
            let field = StateFieldDecl {
                decl: decl.clone(),
                audience: Audience::Team,
            };
            let written = Toml::parse::<StateFieldDecl>(&Toml::write(&field));
            assert_eq!(written.as_ref(), Ok(&field), "{declared}");
        }
        assert_eq!(
            decl.map(|decl| decl.initial().clone()),
            initial,
            "{declared}"
        );
    }
}

#[test]
fn an_enum_starts_at_its_default_or_first_member_and_holds_only_its_members() {
    let members = || vec!["pick".to_owned(), "play".to_owned()];
    let text = |text: &str| Some(StateDefault::Text(text.to_owned()));
    let initial = |members, default| {
        StateDecl::enumeration(members, default).map(|decl| decl.initial().clone())
    };
    // A member's value is its place among the members: `pick` 0, `play` 1.
    assert_eq!(initial(members(), None), Some(StateValue::Member(0)));
    assert_eq!(
        initial(members(), text("play")),
        Some(StateValue::Member(1))
    );
    // No member, a member twice, and a default that is no member, or no text, fail.
    let twice = vec!["a".to_owned(), "a".to_owned()];
    for (members, default) in [
        (Vec::new(), None),
        (twice, None),
        (members(), text("end")),
        (members(), Some(StateDefault::Int(0))),
    ] {
        assert_eq!(initial(members, default), None);
    }
    // A member's text takes its place; another text, or a value of another type, fails the call.
    let decl = StateDecl::enumeration(members(), None).unwrap();
    assert_eq!(decl.kind(), StateType::Enum);
    let play = ScriptValue::of(ScriptText::from("play"));
    assert_eq!(decl.take(&play).unwrap(), StateValue::Member(1));
    assert_eq!(decl.member(1), "play");
    let fails = |value: ScriptValue| {
        let error = decl.take(&value).unwrap_err();
        CallError::from_script(ScriptError::from_eval(error)).kind()
    };
    assert_eq!(
        fails(ScriptValue::of(ScriptText::from("end"))),
        FailureKind::Api(ApiError::NotAMember)
    );
    assert_eq!(
        fails(ScriptValue::of(1_i64)),
        FailureKind::Api(ApiError::WrongStateType)
    );
    assert!(decl.holds(&StateValue::Member(1)));
    assert!(!decl.holds(&StateValue::Member(2)));
    assert!(!decl.holds(&StateValue::Text("play".into())));
    assert!(!decl.holds(&StateValue::Int(0)));
    // A field of another type holds its type's values alone, a text whatever it says.
    let string = StateDecl::new(StateType::String, None).unwrap();
    assert!(string.holds(&StateValue::Text("end".into())));
    assert!(!string.holds(&StateValue::Int(0)));
    assert!(!string.holds(&StateValue::Member(0)));
    // Data gives an enum its members as `values`, which no other type takes, and an enum
    // needs.
    let read = |text: &str| Toml::parse::<StateFieldDecl>(text).map(|field| field.decl);
    let phase = read("type = \"enum\"\nvalues = [\"pick\", \"play\"]\ndefault = \"play\"");
    let phase = phase.unwrap();
    assert_eq!(phase.initial(), &StateValue::Member(1));
    // It writes its members and its first value, and reads back to itself.
    assert_eq!(Toml::parse::<StateDecl>(&Toml::write(&phase)), Ok(phase));
    let refusal = |text: &str| read(text).unwrap_err().message().to_owned();
    assert_eq!(
        refusal("type = \"int\"\nvalues = [\"a\"]"),
        "`values` of the type Int"
    );
    assert_eq!(refusal("type = \"enum\""), "an enum with no `values`");
    // Each refusal is a case of the declaration's own conversion, which the read reports.
    let fields = |kind, default, values: Option<&[&str]>| DeclFields {
        kind,
        default,
        values: values.map(|values| values.iter().map(|&value| value.to_owned()).collect()),
    };
    let declared = |fields: DeclFields| StateDecl::try_from(fields).map(|decl| decl.kind());
    assert_eq!(
        declared(fields(StateType::Int, None, Some(&["a"]))),
        Err(StateDeclError::ValuesOfType(StateType::Int))
    );
    assert_eq!(
        declared(fields(StateType::Enum, None, None)),
        Err(StateDeclError::EnumWithoutValues)
    );
    for (kind, default, values) in [
        (StateType::Int, text("4"), None),
        (StateType::Enum, text("end"), Some(&["pick", "play"][..])),
        (StateType::Enum, None, Some(&["a", "a"][..])),
        (StateType::Enum, None, Some(&[][..])),
    ] {
        assert_eq!(
            declared(fields(kind, default, values)),
            Err(StateDeclError::DefaultOrMembers(kind))
        );
    }
    assert_eq!(
        declared(fields(
            StateType::Enum,
            text("play"),
            Some(&["pick", "play"])
        )),
        Ok(StateType::Enum)
    );
}

#[test]
fn a_list_of_scalars_holds_items_of_its_type_alone() {
    let list = |items: Vec<ScriptValue>| ScriptValue::of(items.into_iter().collect::<ScriptList>());
    let (one, two) = (ScriptValue::of(1_i64), ScriptValue::of(2_i64));
    let half = ScriptValue::of(Num::HALF);
    let yes = ScriptValue::of(true);
    let word = ScriptValue::of(ScriptText::from("a"));
    let take = |kind, value: &ScriptValue| StateValue::of_kind(kind, value);
    assert_eq!(
        take(StateType::IntList, &list(vec![one.clone(), two])),
        Some(StateValue::IntList(vec![1, 2]))
    );
    // An integer is a `Num` too, in a list as alone.
    assert_eq!(
        take(StateType::NumList, &list(vec![one.clone(), half.clone()])),
        Some(StateValue::NumList(vec![Num::ONE, Num::HALF]))
    );
    assert_eq!(
        take(StateType::BoolList, &list(vec![yes])),
        Some(StateValue::BoolList(vec![true]))
    );
    assert_eq!(
        take(StateType::StringList, &list(vec![word.clone()])),
        Some(StateValue::TextList(vec!["a".to_owned()]))
    );
    // An item of another type, or a value that is no list, fails.
    assert_eq!(
        take(StateType::IntList, &list(vec![one.clone(), half])),
        None
    );
    assert_eq!(take(StateType::BoolList, &list(vec![word])), None);
    assert_eq!(take(StateType::IntList, &one), None);
    // A list of units gives their ids in its order, and leaves the script its list.
    let view = View::new(
        MatchRate::new(NonZeroU32::new(30).unwrap()),
        Visibility::DEFAULT,
        |_| {},
    );
    let ids = [3, 1].map(|slot| StableId::of_player(PlayerSlot::new(slot)));
    let unit = |id| ScriptValue::of(Unit::new(id, 0, view.clone()));
    let units = list(vec![unit(ids[0]), unit(ids[1])]);
    assert_eq!(
        take(StateType::UnitList, &units),
        Some(StateValue::UnitList(ids.to_vec()))
    );
    assert_eq!(
        take(StateType::Unit, &unit(ids[1])),
        Some(StateValue::Unit(Some(ids[1])))
    );
    assert_eq!(
        take(StateType::Unit, &ScriptValue::UNIT),
        Some(StateValue::Unit(None))
    );
    assert_eq!(
        take(StateType::UnitList, &list(vec![unit(ids[0]), one])),
        None
    );
    assert_eq!(Unit::ids(units), ids);
    // Each list starts empty, and reads back as the list it holds.
    let back = StateValue::IntList(vec![1, 2]).to_value(&view);
    let items: Vec<_> = back
        .into_list()
        .unwrap()
        .into_iter()
        .map(|item| item.as_int())
        .collect();
    assert_eq!(items, [Some(1), Some(2)]);
    // An enum's member reads as its text, one text for each member, shared by every read.
    let members = vec!["pick".to_owned(), "play".to_owned()];
    let phase = StateDecl::enumeration(members, None).unwrap();
    let read = |at| {
        phase
            .read(&StateValue::Member(at), &view)
            .into_text()
            .unwrap()
    };
    assert_eq!((read(0).as_str(), read(1).as_str()), ("pick", "play"));
    assert!(read(1).same(&read(1)));
    // A declaration of the same members, built apart, reads a member as the same text.
    let members = vec!["pick".to_owned(), "play".to_owned()];
    let again = StateDecl::enumeration(members, None).unwrap();
    let text = again
        .read(&StateValue::Member(1), &view)
        .into_text()
        .unwrap();
    assert!(text.same(&read(1)));
    let empty = StateDecl::new(StateType::StringList, None).unwrap();
    assert_eq!(empty.initial(), &StateValue::TextList(Vec::new()));
}

#[test]
fn a_value_copies_into_the_buffer_it_replaces() {
    let text = |text: &str| StateValue::Text(text.to_owned());
    // A text takes another into its own buffer, which holds it.
    let mut held = StateValue::Text(String::with_capacity(16));
    let StateValue::Text(buffer) = &held else {
        unreachable!()
    };
    let place = buffer.as_ptr();
    held.clone_from(&text("wave"));
    assert_eq!(held, text("wave"));
    let StateValue::Text(buffer) = &held else {
        unreachable!()
    };
    assert_eq!(buffer.as_ptr(), place);
    // A value of another type becomes the value it takes.
    let mut held = StateValue::Int(1);
    held.clone_from(&text("a"));
    assert_eq!(held, text("a"));
    held.clone_from(&StateValue::Member(2));
    assert_eq!(held, StateValue::Member(2));
    // A list takes a shorter one and holds its items alone, each list of its type.
    let words =
        |words: &[&str]| StateValue::TextList(words.iter().map(|&word| word.to_owned()).collect());
    let mut held = words(&["one", "two"]);
    held.clone_from(&words(&["three"]));
    assert_eq!(held, words(&["three"]));
    let pairs = [
        (
            StateValue::IntList(vec![1, 2]),
            StateValue::IntList(vec![3]),
        ),
        (
            StateValue::NumList(vec![Num::ONE, Num::HALF]),
            StateValue::NumList(vec![Num::ZERO]),
        ),
        (
            StateValue::BoolList(vec![true, false]),
            StateValue::BoolList(Vec::new()),
        ),
        (
            StateValue::UnitList(vec![StableId::MATCH, StableId::MATCH]),
            StateValue::UnitList(vec![StableId::MATCH]),
        ),
    ];
    for (mut held, taken) in pairs {
        held.clone_from(&taken);
        assert_eq!(held, taken);
        assert_eq!(taken.clone(), taken);
    }
}
