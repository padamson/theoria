use leptos::prelude::*;
use theoria::{StoryArg, story};

#[derive(Clone, Debug, StoryArg)]
enum Code {
    Plain,
}

#[story]
fn code_tabs(tabs: Vec<(&'static str, Code)>) -> impl IntoView {
    view! { <p>{tabs.len()}</p> }
}

fn main() {}
