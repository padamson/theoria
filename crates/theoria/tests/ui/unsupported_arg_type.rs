use leptos::prelude::*;
use theoria::story;

#[story(label = "Ink")]
fn swatch(label: Signal<String>, bold: i32) -> impl IntoView {
    view! { <b>{move || label.get()}</b> }
}

fn main() {}
