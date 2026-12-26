//! What Brume needs from this computer, asked to the script that starts it.

use std::{
    path::Path,
    process::{Command, Stdio},
};

/// Gives what is missing, with the command that adds it. Nothing when Brume can start.
pub fn missing(launcher: &Path, language: &str) -> Option<String> {
    let answer = Command::new("sh")
        .arg(launcher)
        .arg("--check")
        .env("BRUME_LANGUAGE", language)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    // The script says it itself at the start of Brume, if this one could not run.
    let answer = answer.ok().filter(|answer| !answer.status.success())?;
    let text = String::from_utf8_lossy(&answer.stdout).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// The lines of such a text that have to be typed in a terminal.
pub fn commands(text: &str) -> String {
    let is_command = |line: &&str| {
        ["sudo ", "emerge ", "echo "]
            .iter()
            .any(|start| line.starts_with(start))
    };
    text.lines()
        .filter(is_command)
        .collect::<Vec<_>>()
        .join("\n")
}
