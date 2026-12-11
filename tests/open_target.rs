// 002-term-open: route and validate targets without a running AppKit window.
use std::ffi::OsStr;
use std::fs;

use potterdeck::term::{OpenTarget, resolve};

#[test]
fn resolves_folders_and_positive_lines_from_the_callers_directory() {
    // RF-1.E1, RF-2.H1
    let root = tempfile::tempdir().unwrap();
    let workdir = root.path().join("workspace con espacios");
    fs::create_dir(&workdir).unwrap();
    let file = workdir.join("file.ts");
    fs::write(&file, "const example = true;\n").unwrap();
    assert_eq!(
        resolve(&workdir, OsStr::new(".")).unwrap(),
        OpenTarget::Folder(workdir.canonicalize().unwrap())
    );
    assert_eq!(
        resolve(&workdir, OsStr::new("file.ts:42")).unwrap(),
        OpenTarget::File {
            path: file.canonicalize().unwrap(),
            line: Some(42),
        }
    );
}

#[test]
fn existing_colon_names_take_priority_and_invalid_locations_fail() {
    // RF-2.E1, RF-4.E1
    let root = tempfile::tempdir().unwrap();
    let literal = root.path().join("literal:42");
    fs::write(&literal, "data").unwrap();
    assert_eq!(
        resolve(root.path(), OsStr::new("literal:42")).unwrap(),
        OpenTarget::File {
            path: literal.canonicalize().unwrap(),
            line: None,
        }
    );
    fs::write(root.path().join("file.ts"), "data").unwrap();
    for target in ["missing", "file.ts:0", "file.ts:4294967296", ".:42", ":42"] {
        assert!(
            resolve(root.path(), OsStr::new(target)).is_err(),
            "{target}"
        );
    }
}
