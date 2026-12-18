use leptos::prelude::*;
use theoria::{Choice, story};

#[story]
fn bar(build: Choice<&'static str>) -> impl IntoView {
    view! { <p>{build.value()}</p> }
}

fn main() {}
