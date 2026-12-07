use std::ffi::OsStr;

use crate::cargo_vars;

#[test]
fn only_the_variables_cargo_sets_for_its_run_are_cargos() {
    for name in [
        "CARGO",
        "CARGO_MANIFEST_DIR",
        "CARGO_MANIFEST_PATH",
        "CARGO_PKG_NAME",
        "CARGO_PKG_VERSION_PRE",
    ] {
        assert!(cargo_vars::is_one(OsStr::new(name)), "{name}");
    }
    // The shell's own, which a build reads as the user set them.
    for name in [
        "CARGO_HOME",
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_BUILD_DIR",
        "CARGO_PKGS",
        "RUSTFLAGS",
        "CARGO_MANIFEST",
    ] {
        assert!(!cargo_vars::is_one(OsStr::new(name)), "{name}");
    }
}
