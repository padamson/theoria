//! A page on which building a story panics, once. A caught panic leaves the
//! thread panicking, and Rust refuses to change the hook there, so each panic
//! gets a test binary, and so a page, of its own.

use std::cell::RefCell;
use std::panic::set_hook;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use js_sys::{Function, Reflect};
use leptos::wasm_bindgen::{JsCast, JsValue, closure::Closure};
use theoria::Story;

#[allow(dead_code, reason = "not every test binary reads both fields")]
pub struct Panicked {
    /// What `console.error` was called with.
    pub logged: Vec<String>,
    /// What reached the hook the page had before the story was built, which
    /// takes the place of the test runner's, since that one logs too.
    pub earlier_hook: Vec<String>,
}

/// Builds a story that panics. JavaScript makes the call, since only it can
/// catch the trap a panic ends in.
pub fn build(story: fn() -> Story) -> Panicked {
    let earlier_hook = Arc::new(Mutex::new(Vec::new()));
    set_hook(Box::new({
        let seen = Arc::clone(&earlier_hook);
        move |info| seen.lock().unwrap().push(info.to_string())
    }));
    let logged = Rc::new(RefCell::new(Vec::new()));
    let log = Closure::<dyn Fn(JsValue)>::new({
        let logged = Rc::clone(&logged);
        move |text: JsValue| {
            logged
                .borrow_mut()
                .push(text.as_string().unwrap_or_default());
        }
    });
    let console = Reflect::get(&js_sys::global(), &"console".into()).unwrap();
    let error = Reflect::get(&console, &"error".into()).unwrap();
    Reflect::set(&console, &"error".into(), log.as_ref()).unwrap();

    let call: Function = Closure::once_into_js(move || drop(story())).unchecked_into();
    let outcome = call.call0(&JsValue::NULL);

    Reflect::set(&console, &"error".into(), &error).unwrap();
    assert!(outcome.is_err(), "the story was built");
    Panicked {
        logged: logged.take(),
        earlier_hook: std::mem::take(&mut earlier_hook.lock().unwrap()),
    }
}
