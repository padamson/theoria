//! leptotes browser-lane tests for `StoryNav`: what a click on a story's
//! link or a group's label does.

use leptos::prelude::*;
use leptotes::browser::{Page, mount};
use wasm_bindgen_test::wasm_bindgen_test;

use super::StoryNav;

/// A sidebar of a story outside any group and two inside one, with the first
/// selected, and the selection it sets.
async fn sidebar() -> (Page, ReadSignal<Option<usize>>) {
    let (selected, set_selected) = signal(Some(0));
    let page = mount(move || {
        view! {
            <StoryNav
                names=vec!["Alpha", "House/Outline", "House/Roof"]
                selected=selected
                set_selected=set_selected
            />
        }
    })
    .await;
    (page, selected)
}

const ROOF: &str = r#"a[href="?story=House/Roof"]"#;
const HOUSE: &str = ".theoria-group-label";
const COLLAPSED: &str = ".theoria-group > ul.collapsed";

#[wasm_bindgen_test]
async fn clicking_a_storys_link_selects_the_story() {
    let (page, selected) = sidebar().await;

    page.find(ROOF).click().await;

    assert_eq!(selected.get_untracked(), Some(2), "{page}");
}

#[wasm_bindgen_test]
async fn clicking_a_storys_link_marks_it_alone() {
    let (page, _) = sidebar().await;

    page.find(ROOF).click().await;

    assert_eq!(page.texts("[aria-current=page]"), ["Roof"], "{page}");
}

#[wasm_bindgen_test]
async fn clicking_an_open_groups_label_collapses_it() {
    let (page, _) = sidebar().await;

    page.find(HOUSE).click().await;

    assert_eq!(page.count(COLLAPSED), 1, "{page}");
}

#[wasm_bindgen_test]
async fn clicking_a_collapsed_groups_label_opens_it() {
    let (page, _) = sidebar().await;
    page.find(HOUSE).click().await;
    assert_eq!(page.count(COLLAPSED), 1, "{page}");

    page.find(HOUSE).click().await;

    assert_eq!(page.count(COLLAPSED), 0, "{page}");
}
