//! Native test suite for the emulator test corpus.
//!
//! The same cases run in the browser worker (`tests/web.rs`); here they run on the interpreter.

#![cfg(not(target_family = "wasm"))]

use std::path::Path;

fn run_case(path: &Path) {
    let data = std::fs::read_to_string(path).unwrap();
    let case = serde_yaml::from_str(&data).unwrap();
    ::icicle_web::test_cases::run_case(path.parent().unwrap(), &case);
}

include!(concat!(env!("OUT_DIR"), "/run_tests.rs"));
