use core::time::Duration;

use campfire_common::DeclaredName;

use crate::layout_bind_error::LayoutBindError;
use crate::view::client_data::end_binding::samples;
use crate::view::client_data::end_binding::{CellPlace, EndBinding, RowPlaces};

#[test]
fn the_end_binds_each_window_it_names_to_its_place_and_refuses_one_its_layout_lacks() {
    let bound = EndBinding::bind(samples::end_file(), samples::read).unwrap();
    assert_eq!(
        bound.rows,
        [RowPlaces {
            name: 1,
            icon: None,
            cells: vec![CellPlace {
                window: 2,
                tally: samples::name("kills"),
            }],
        }]
    );
    assert_eq!(bound.leave, 3);
    assert_eq!(bound.shown, Duration::from_secs(4));
    // A layout that does not read, and a leave button the score screen lacks.
    let lacking = |layout_name: &DeclaredName| {
        (layout_name.as_str() != "defeat")
            .then(|| samples::read(layout_name))
            .flatten()
    };
    assert_eq!(
        EndBinding::bind(samples::end_file(), lacking).unwrap_err(),
        LayoutBindError::NoLayout(samples::name("defeat"))
    );
    let leaveless = |layout_name: &DeclaredName| match layout_name.as_str() {
        "score" => Some(samples::layout(800, &[("player0", true), ("kills0", true)])),
        _ => samples::read(layout_name),
    };
    assert_eq!(
        LayoutBindError::NoWindow {
            layout: samples::name("score"),
            window: samples::name("leave"),
        },
        EndBinding::bind(samples::end_file(), leaveless).unwrap_err()
    );
}
