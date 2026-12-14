use campfire_store::internals::TestDir;

use super::*;

#[test]
fn a_run_clears_only_a_directory_of_its_packages() {
    let dir = TestDir::new();
    let out = dir.path("zh-package");
    // No directory: nothing to clear.
    assert!(!holds_packages(&out).unwrap());
    clear(&out).unwrap();
    // The two packages and the stamp: cleared whole.
    dir.write("zh-package/game/manifest.toml", "");
    dir.write("zh-package/zero-hour/manifest.toml", "");
    dir.write(format!("zh-package/{}", ImportStamp::NAME), "");
    assert!(holds_packages(&out).unwrap());
    clear(&out).unwrap();
    assert_eq!(dir.kind("zh-package"), None);
    // A server's data beside them: refused, and kept.
    dir.write("zh-package/game/manifest.toml", "");
    dir.write("zh-package/server/lock", "");
    let refused = holds_packages(&out).unwrap_err();
    assert!(
        matches!(refused, CheckError::NotPackages(ref path) if *path == out),
        "{refused:?}"
    );
    assert!(matches!(clear(&out), Err(CheckError::NotPackages(_))));
    assert_eq!(dir.names("zh-package"), ["game", "server"]);
}
