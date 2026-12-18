//! theoria stories for the show-code block — theoria dogfooding its own component
//! as a fixture (one level; not a Gallery-in-Gallery). Compiled only under the
//! `stories` feature.

use leptos::prelude::*;

use super::ShowCode;
use crate::Story;

pub fn stories() -> Vec<Story> {
    vec![Story::new("ShowCode · block", || {
        view! {
            <ShowCode source=concat!(
                "// Warm palette preview for every highlighted Rust token kind.\n",
                "#[story(name = \"Yard/Default\")]\n",
                "fn yard<'a>(label: &'static str) -> impl IntoView {\n",
                "    let yard_w = 70.0;\n",
                "    view! { <Yard label=label yard_w=yard_w yard_d=30.0 px_ft=12.0 /> }\n",
                "}"
            ) />
        }
    })]
}
