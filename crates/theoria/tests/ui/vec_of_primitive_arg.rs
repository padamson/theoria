use leptos::prelude::*;
use theoria::story;

#[story]
fn widths(widths: Vec<f64>) -> impl IntoView {
    view! { <p>{widths.len()}</p> }
}

fn main() {}
