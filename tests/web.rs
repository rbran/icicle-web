//! Test suite for the Web and headless browsers.
//!
//! The actual cases live in `tests/cases/**/case.toml`; `build.rs` generates one
//! `#[wasm_bindgen_test]` per case.

#![cfg(target_family = "wasm")]

extern crate wasm_bindgen_test;

use std::path::Path;

use icicle_web::get_file;

use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_dedicated_worker);

fn run_case(path: &Path) {
    let data = get_file(path).unwrap();
    let case = serde_yaml::from_slice(&data).unwrap();
    ::icicle_web::test_cases::run_case(path.parent().unwrap(), &case);
}

include!(concat!(env!("OUT_DIR"), "/run_tests.rs"));
