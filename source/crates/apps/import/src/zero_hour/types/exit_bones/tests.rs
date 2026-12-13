use crate::zero_hour::types::exit_bones::ExitBones;

#[test]
fn a_count_takes_its_single_path_or_its_first_numbered_ones_while_the_model_names_them() {
    let path = |x: f32| [[x, 0.0], [x, 1.0]];
    let bones = ExitBones {
        single: Some(path(0.0)),
        numbered: vec![path(1.0), path(2.0), path(3.0)],
    };
    assert_eq!(bones.paths(-1), Some(&[][..]));
    assert_eq!(bones.paths(0), Some(&[][..]));
    assert_eq!(bones.paths(1), Some(&[path(0.0)][..]));
    assert_eq!(bones.paths(2), Some(&[path(1.0), path(2.0)][..]));
    assert_eq!(bones.paths(3), Some(&[path(1.0), path(2.0), path(3.0)][..]));
    assert_eq!(bones.paths(4), None);
    // A model of no single bone gives a count of 1 no path.
    let numbered = ExitBones {
        single: None,
        ..bones
    };
    assert_eq!(numbered.paths(1), Some(&[][..]));
}
