//! Native test suite for the emulator test corpus.
//!
//! The same cases run in the browser worker (`tests/web.rs`); here they run on the interpreter.

#![cfg(not(target_family = "wasm"))]

mod harness;

include!(concat!(env!("OUT_DIR"), "/cases.rs"));
