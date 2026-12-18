use leptos::prelude::*;
use theoria::story;

#[story(label(default = "hi", fields = ("a", "b")))]
fn greeting(label: String) -> impl IntoView {
    view! { <p>{label}</p> }
}

fn main() {}
