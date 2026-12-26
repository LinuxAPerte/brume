//! The scripts that start Brume, without a screen. See `packaging/linux`.

use std::{fs, os::unix::fs::symlink, process::Command};

const WORDS: &str = include_str!("../../packaging/linux/words.sh");
const CHECKS: &str = include_str!("../../packaging/linux/checks.sh");
const START: &str = include_str!("../../packaging/linux/start.sh");
/// A folder of the user can have any of these characters.
const FOLDER: &str = "/home/É \"b\" 'c' `d` $E \\f 100%";

/// The function of `START` that has this name.
fn function(name: &str) -> &'static str {
    let start = START.find(&format!("\n{name}() {{")).unwrap();
    &START[start..start + START[start..].find("\n}\n").unwrap() + 3]
}

/// Runs the functions of `script`, then `call` with the folder as `$1`.
fn run(script: &str, call: &str) -> String {
    let output = Command::new("sh")
        .args(["-uc", &format!("{script}\n{call}"), "sh", FOLDER])
        .env("LC_ALL", "C.UTF-8")
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success() && errors.is_empty(), "{errors}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn the_entry_of_the_menu_starts_brume_in_any_folder() {
    let command = run(function("menu_command"), "menu_command \"$1/brume.run\"");
    let program = r#""/home/É \\"b\\" 'c' \\`d\\` \\$E \\\\f 100%%/brume.run""#;
    // The desktop would look for a program with this very name, "%%" included.
    assert_eq!(command, format!("env {program}"));
}

#[test]
fn the_command_for_ubuntu_is_one_line_that_the_name_of_a_folder_cannot_change() {
    let script = [WORDS, CHECKS].concat();
    let command = run(&script, "FOLDER=$1; rule_command");
    let command = command.strip_suffix('\n').unwrap();
    assert!(!command.contains('\n'), "{command}");
    let (start, end) = ("sudo sh -c '", " > /etc/apparmor.d/brume && ");
    let print = command.strip_prefix(start).unwrap();
    let print = &print[..print.find(end).unwrap()];
    let rule = run("", print);
    let path = "/home/?? ?b? ?c? ?d? ?E ?f 100?/{,*/}brume".replace(' ', "?");
    assert!(
        rule.contains(&format!(
            "\nprofile brume {path} flags=(unconfined) {{\n  userns,\n}}\n"
        )),
        "{rule}"
    );
}

#[test]
fn uninstalling_does_not_follow_a_link() {
    let folder = std::env::temp_dir().join(format!("brume-links-{}", std::process::id()));
    let (app, other) = (folder.join("app"), folder.join("other"));
    let program = app.join("0.2.0-0123456789ab");
    for made in [&program, &other] {
        fs::create_dir_all(made).unwrap();
        fs::write(made.join("file"), "").unwrap();
    }
    symlink(&other, app.join("0.3.0-0123456789ab")).unwrap();
    let icons = ["16x16", "256x256"].map(|size| folder.join("icons").join(size).join("apps"));
    for icon in &icons {
        fs::create_dir_all(icon).unwrap();
        fs::write(icon.join("brume.png"), "").unwrap();
        fs::write(icon.join("other.png"), "").unwrap();
    }
    let names = format!(
        "DATA='{0}' APP='{0}/app' ICONS='{0}/icons' SIZES='16 256' MENU='{0}/menu'",
        folder.display()
    );
    let script = [WORDS, function("uninstall")].concat();
    run(&script, &format!("{names}; uninstall"));
    assert!(!program.exists() && other.join("file").exists());
    for icon in &icons {
        assert!(!icon.join("brume.png").exists() && icon.join("other.png").exists());
    }
    fs::remove_dir_all(folder).unwrap();
}
