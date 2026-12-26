//! Runs the web interface in Node, to compare it with the one that Brume draws.

use std::{
    io::Write,
    process::{Command, Stdio},
};

use serde::de::DeserializeOwned;
use serde_json::Value;

pub const UI: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ui");

/// Gives the cases to a script of `native/tests`, and returns its answers.
pub fn run<T: DeserializeOwned>(script: &str, cases: Vec<Value>) -> Vec<T> {
    let script = format!("{}/tests/{script}", env!("CARGO_MANIFEST_DIR"));
    let mut node = Command::new("node")
        .args([&script, UI])
        .env("TZ", "UTC")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("this test needs Node");
    let count = cases.len();
    let asked = Value::Array(cases).to_string();
    // It reads everything before it answers.
    let mut input = node.stdin.take().unwrap();
    input.write_all(asked.as_bytes()).unwrap();
    drop(input);
    let answer = node.wait_with_output().unwrap();
    assert!(answer.status.success());
    let answers: Vec<T> = serde_json::from_slice(&answer.stdout).unwrap();
    assert_eq!(answers.len(), count);
    answers
}
