//! A `#[story]` attribute that panics as its story is built.

#![cfg(target_arch = "wasm32")]
#![allow(missing_docs, reason = "`#[story]` makes the function `pub`")]

mod panic_page;

use theoria::{Bounded, story};
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

wasm_bindgen_test_configure!(run_in_browser);

#[story(width = Bounded::new(0.0).min(1.0).max(0.0))]
fn crossed_bounds(width: Bounded) -> impl IntoView {
    width.value()
}

#[wasm_bindgen_test]
fn a_panic_in_a_story_attribute_is_logged() -> Result<(), String> {
    let logged = panic_page::build(crossed_bounds).logged;

    match &logged[..] {
        [error] if error.contains("Bounded min 1 is above its max 0") => Ok(()),
        _ => Err(format!("console.error got {logged:?}")),
    }
}
