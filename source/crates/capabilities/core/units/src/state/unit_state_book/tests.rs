use campfire_script::{StateDecl, StateDefault, StateFieldDecl, StateType};

use super::*;
use crate::state::unit_states::UnitStates;

#[test]
fn a_unit_spawns_with_its_types_first_values_and_holds_only_classes_it_declares() {
    // In the order of their names: `a` its owner's first, `b` no client's, `c` its owner's
    // second, of 7, and `d` its team's, a text.
    let field = |kind, default, audience| StateFieldDecl {
        decl: StateDecl::new(kind, default).unwrap(),
        audience,
    };
    let fields = [
        ("a", field(StateType::Int, None, Audience::Owner)),
        ("b", field(StateType::Bool, None, Audience::None)),
        (
            "c",
            field(StateType::Int, Some(StateDefault::Int(7)), Audience::Owner),
        ),
        ("d", field(StateType::String, None, Audience::Team)),
    ];
    let fields = fields.iter();
    let schema = StateSchema::new(fields.map(|(name, field)| (*name, field.audience, &field.decl)));
    let book = UnitStateBook::from([StateSchema::default(), schema]);
    let (bare, unit_type) = (UnitType::new(0), UnitType::new(1));

    // It spawns with each class at its fields' first values, and none of all.
    let mut spawned = UnitStates::default();
    spawned.push(Audience::Owner, StateValue::Int(0));
    spawned.push(Audience::None, StateValue::Bool(false));
    spawned.push(Audience::Owner, StateValue::Int(7));
    spawned.push(Audience::Team, StateValue::Text(String::new()));
    assert_eq!(UnitStates::initial(&book, unit_type), spawned);
    assert_eq!(UnitStates::initial(&book, bare), UnitStates::default());
    assert_eq!(
        UnitStates::initial(&book, UnitType::new(2)),
        UnitStates::default()
    );

    // A unit holds no class its type has no field of, though the schema holds it empty.
    let int = [StateValue::Int(1), StateValue::Int(2)];
    assert!(book.holds(unit_type, Audience::Owner, &int));
    assert!(!book.holds(unit_type, Audience::Owner, &int[..1]));
    assert!(!book.holds(unit_type, Audience::All, &[]));
    assert!(!book.holds(bare, Audience::None, &[]));
    assert!(!book.holds(UnitType::new(2), Audience::Owner, &int));
}
