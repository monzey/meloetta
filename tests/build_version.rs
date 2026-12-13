#[path = "../src/build_version.rs"]
mod build_version;

use build_version::resolve;

#[test]
fn explicit_version_takes_precedence_and_loses_one_v_prefix() {
    assert_eq!(resolve(Some("0.4.0"), "0.0.1"), "0.4.0");
    assert_eq!(resolve(Some("v0.4.0"), "0.0.1"), "0.4.0");
}

#[test]
fn missing_or_empty_version_uses_the_package_version() {
    for version in [None, Some(""), Some("v")] {
        assert_eq!(resolve(version, "0.0.1"), "0.0.1");
    }
}
