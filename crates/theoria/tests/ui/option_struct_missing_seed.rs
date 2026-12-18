use leptos::prelude::*;
use theoria::{StoryArg, story};

#[derive(Clone, Debug, StoryArg)]
struct Palette {
    paper: String,
}

#[story]
fn page(dark: Option<Palette>) -> impl IntoView {
    view! { <main>"Hello"</main> }
}

fn main() {}
