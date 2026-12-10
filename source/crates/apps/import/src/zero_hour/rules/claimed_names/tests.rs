use super::*;

#[test]
fn a_name_is_its_first_originals_and_another_original_of_it_clashes_by_its_namespace() {
    for space in NameSpace::ALL {
        let mut names = ClaimedNames::new(space);
        let claimed = |name: &str| Ok(DeclaredName::new(name).unwrap());
        // One original claimed twice gives one name.
        assert_eq!(names.claim("Red_Guard"), claimed("red_guard"));
        assert_eq!(names.claim("Red_Guard"), claimed("red_guard"));
        // Two that differ in case, and two that differ in `-` against `_`, give one name.
        for other in ["RED_Guard", "Red-Guard"] {
            let clash = NameClash {
                space,
                first: "Red_Guard".to_owned(),
                second: other.to_owned(),
            };
            assert_eq!(names.claim(other), Err(clash.into()), "{space:?}");
        }
        // The refused take nothing, and another name is free.
        assert_eq!(names.claim("Red_Guard"), claimed("red_guard"));
        assert_eq!(names.claim("Red"), claimed("red"));
        // A name that starts with no letter takes an `x` before it.
        assert_eq!(names.claim("2nd"), claimed("x2nd"));
        // A name past the bytes a declared name holds is refused, and takes none.
        let long = "a".repeat(DeclaredName::MAX_LEN + 1);
        assert_eq!(names.claim(&long), Err(NameError::TooLong(long.clone())));
    }
    let clash = NameClash {
        space: NameSpace::Science,
        first: "A".to_owned(),
        second: "a".to_owned(),
    };
    assert_eq!(clash.to_string(), "the sciences A and a give one name");
}
