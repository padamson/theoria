//! A `Story` builder call that panics as its story is built.

#![cfg(target_arch = "wasm32")]

mod panic_page;

use std::cell::LazyCell;

use theoria::Story;
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

use panic_page::Panicked;

wasm_bindgen_test_configure!(run_in_browser);

const MESSAGE: &str = r#"story "A" has a blank description"#;

thread_local! {
    static PANICKED: LazyCell<Panicked> = LazyCell::new(|| {
        panic_page::build(|| Story::new("A", || "a").with_description(""))
    });
}

#[wasm_bindgen_test]
fn a_panic_in_a_story_builder_is_logged() -> Result<(), String> {
    PANICKED.with(|panicked| match &panicked.logged[..] {
        [error] if error.contains(MESSAGE) => Ok(()),
        logged => Err(format!("console.error got {logged:?}")),
    })
}

/// Such as wasm-bindgen-test's, which a `should_panic` test reads its message
/// from.
#[wasm_bindgen_test]
fn a_hook_set_before_the_story_still_gets_the_panic() -> Result<(), String> {
    PANICKED.with(|panicked| match &panicked.earlier_hook[..] {
        [error] if error.contains(MESSAGE) => Ok(()),
        seen => Err(format!("the earlier hook got {seen:?}")),
    })
}
