//! Compile-fail UI tests for `#[story]` and `#[derive(StoryArg)]`.
//!
//! Each `.rs` file under `tests/ui/` must fail to compile with the diagnostic
//! and span pinned in its matching `.stderr` file. Refresh snapshots with
//! `TRYBUILD=overwrite cargo test -p theoria --test ui`.

#![cfg(not(target_arch = "wasm32"))]

#[test]
fn ui() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/ui/*.rs");
}
