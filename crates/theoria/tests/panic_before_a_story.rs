//! A panic JavaScript caught before the page's first story, as one in a
//! `should_panic` browser test is.

#![cfg(target_arch = "wasm32")]

mod panic_page;

use theoria::Story;
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
fn a_story_is_built_after_a_caught_panic() {
    panic_page::build(|| panic!("before any story"));

    assert_eq!(Story::new("A", || "a").name(), "A");
}
