//! "Show code": a collapsible block of a story's captured source (from the
//! `#[story]` macro).

use leptos::prelude::*;

#[component]
pub fn ShowCode(source: &'static str) -> impl IntoView {
    let highlighted = crate::highlight::to_html(source);
    view! {
        <details class="theoria-code">
            <summary>"Show code"</summary>
            <pre>
                <code inner_html=highlighted></code>
            </pre>
        </details>
    }
}
