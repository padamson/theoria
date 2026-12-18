use leptos::prelude::*;
use theoria::{StoryArg, story};

#[derive(Clone, Debug, StoryArg)]
struct Tab {
    label: String,
}

#[story(tabs(seed = Tab { label: "New".into() }, fields = ("a", "b")))]
fn code_tabs(tabs: Vec<Tab>) -> impl IntoView {
    view! { <p>{tabs.len()}</p> }
}

fn main() {}
