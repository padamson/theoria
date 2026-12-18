use leptos::prelude::*;
use theoria::{StoryArg, story};

#[derive(Clone, Debug, StoryArg)]
struct Tab {
    label: String,
}

#[story(tabs(seed = 5))]
fn code_tabs(tabs: Vec<Tab>) -> impl IntoView {
    view! { <p>{tabs.len()}</p> }
}

fn main() {}
