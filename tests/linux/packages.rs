//! What the packages ask for, compared with the program.

use std::process::Command;

use crate::desk::program;

/// Otherwise the packages can no longer be made, or give a program that does not start.
#[test]
fn the_packages_know_every_library_of_the_program() {
    let script = include_str!("../../scripts/linux/package.sh");
    let known = script.split_once("LIBRARIES=\"").unwrap().1;
    let known = known.split('"').next().unwrap();
    let output = Command::new("objdump").arg("-p").arg(program()).output();
    let headers = String::from_utf8_lossy(&output.unwrap().stdout).into_owned();
    let needed: Vec<_> = headers
        .lines()
        .filter_map(|line| line.trim().strip_prefix("NEEDED"))
        .map(str::trim)
        .collect();
    assert!(needed.contains(&"libwebkitgtk-6.0.so.4"), "{headers}");
    let has = |library: &&str| known.split_whitespace().any(|name| name == *library);
    let unknown: Vec<_> = needed.into_iter().filter(|library| !has(library)).collect();
    assert!(unknown.is_empty(), "add them to each package: {unknown:?}");
}
