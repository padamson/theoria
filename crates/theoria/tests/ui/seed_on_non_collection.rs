use leptos::prelude::*;
use theoria::story;

#[story(label(seed = "hi"))]
fn greeting(label: String) -> impl IntoView {
    view! { <p>{label}</p> }
}

fn main() {}
