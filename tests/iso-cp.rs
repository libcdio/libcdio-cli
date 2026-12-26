use std::fs;

use assert_cmd::{Command, cargo::cargo_bin_cmd};
use assert_fs::{NamedTempFile, assert::PathAssert};

fn cmd() -> Command {
    cargo_bin_cmd!("iso-cp")
}

static UDF_FILE: &str = "tests/data/udf1.iso";
#[test]
fn extract_udf() {
    let output = NamedTempFile::new("out").unwrap();
    cmd()
        .arg(UDF_FILE)
        .arg("licenses/COPYING")
        .arg(output.path())
        .assert()
        .success();

    let gpl = fs::read_to_string("COPYING").unwrap();
    output.assert(gpl);
}

static ISO9660_FILE: &str = "tests/data/xa.iso";
#[test]
fn extract_iso9660() {
    let output = NamedTempFile::new("out").unwrap();
    cmd()
        .arg(ISO9660_FILE)
        .arg("copying")
        .arg(output.path())
        .assert()
        .success();

    let gpl = fs::read_to_string("COPYING").unwrap();
    output.assert(gpl);
}

static ROCK_RIDGE_FILE: &str = "tests/data/rock-ridge.iso";
#[cfg(unix)]
#[test]
fn preserves_rock_ridge_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let output = NamedTempFile::new("out").unwrap();
    cmd()
        .arg(ROCK_RIDGE_FILE)
        .arg("COPYING")
        .arg(output.path())
        .assert()
        .success();

    // COPYING is `-r--r--r--` in the image.
    let mode = fs::metadata(output.path()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o444);
}

#[cfg(unix)]
#[test]
fn recreates_rock_ridge_symlink() {
    let output = NamedTempFile::new("link").unwrap();
    cmd()
        .arg(ROCK_RIDGE_FILE)
        .arg("Copy2")
        .arg(output.path())
        .assert()
        .success();

    // `Copy2 -> COPYING` in the image. The link is dangling here, so
    // inspect it without following.
    let meta = fs::symlink_metadata(output.path()).unwrap();
    assert!(meta.file_type().is_symlink());
    assert_eq!(
        fs::read_link(output.path()).unwrap().to_str(),
        Some("COPYING")
    );
}

#[test]
fn missing_source_creates_no_output() {
    let output = NamedTempFile::new("out").unwrap();
    cmd()
        .arg(ROCK_RIDGE_FILE)
        .arg("no-such-file")
        .arg(output.path())
        .assert()
        .failure();

    assert!(!output.path().exists());
}

#[cfg(unix)]
#[test]
fn replaces_existing_destination_with_symlink() {
    let dir = assert_fs::TempDir::new().unwrap();
    let dest = dir.path().join("Copy2");
    fs::write(&dest, "stale").unwrap();

    cmd()
        .arg("tests/data/rock-ridge.iso")
        .arg("Copy2")
        .arg(&dest)
        .assert()
        .success();

    let link = fs::read_link(&dest).unwrap();
    assert_eq!(link.to_str().unwrap(), "COPYING");
}
