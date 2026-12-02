//! Test suite for the Web and headless browsers.
//!
//! The actual cases live in `tests/cases/**/case.toml`; `build.rs` generates one
//! `#[wasm_bindgen_test]` per case.

#![cfg(target_family = "wasm")]

extern crate wasm_bindgen_test;

use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_dedicated_worker);

include!(concat!(env!("OUT_DIR"), "/run_tests.rs"));
