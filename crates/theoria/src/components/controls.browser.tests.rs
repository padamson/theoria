//! leptotes browser-lane tests for `Controls`: what each control does with
//! a click, typed text, a chosen option, or a blur.

use leptos::prelude::*;
use leptos::wasm_bindgen::JsValue;
use leptos::web_sys::js_sys::Function;
use leptotes::browser::{Page, mount};
use wasm_bindgen_test::wasm_bindgen_test;

use super::Controls;
use crate::{Arg, Bounded, Choice, Color, Story, StoryArg, story};

/// A panel of one arg over `signal`.
async fn one<V: crate::__private::Leaf>(name: &'static str, signal: RwSignal<V>) -> Page {
    mount(move || view! { <Controls args=vec![Arg::new(name, "T", signal)] /> }).await
}

fn radius() -> RwSignal<Bounded> {
    RwSignal::new(Bounded::new(0.25).min(0.0).max(1.0).step(0.0625))
}

#[wasm_bindgen_test]
async fn checking_a_box_reaches_the_arg() {
    let on = RwSignal::new(false);
    let page = one("on", on).await;

    page.find("input[type=checkbox]").check().await;

    assert!(on.get_untracked(), "{page}");
}

#[wasm_bindgen_test]
async fn text_typed_reaches_the_arg() {
    let label = RwSignal::new("hi".to_string());
    let page = one("label", label).await;

    page.find("input[type=text]").type_text("bye").await;

    assert_eq!(label.get_untracked(), "bye", "{page}");
}

/// A panel of one box of lines, and the text it edits.
async fn lines() -> (Page, Signal<String>) {
    let (code, arg) =
        crate::__private::lines_field::<String>("code", "String", "fn main() {}".to_string(), 4);
    let page = mount(move || view! { <Controls args=vec![arg] /> }).await;
    (page, code)
}

#[wasm_bindgen_test]
async fn a_box_of_lines_opens_on_its_start_text() {
    let (page, _) = lines().await;

    assert_eq!(page.find("textarea").value(), "fn main() {}", "{page}");
}

#[wasm_bindgen_test]
async fn lines_typed_reach_the_arg_with_their_newlines() {
    let (page, code) = lines().await;

    page.find("textarea").type_text("fn main() {\n}").await;

    assert_eq!(code.get_untracked(), "fn main() {\n}", "{page}");
}

#[wasm_bindgen_test]
async fn reset_shows_the_default_in_a_box_of_lines_typed_in() {
    let (page, _) = lines().await;
    page.find("textarea").type_text("one\ntwo").await;

    page.find(".theoria-reset").click().await;

    assert_eq!(page.find("textarea").value(), "fn main() {}", "{page}");
}

#[wasm_bindgen_test]
async fn a_number_typed_reaches_the_arg() {
    let count = RwSignal::new(2.0);
    let page = one("count", count).await;

    page.find("input[type=number]").type_text("7").await;

    assert_eq!(count.get_untracked(), 7.0, "{page}");
}

#[wasm_bindgen_test]
async fn reset_puts_every_arg_back_to_its_default() {
    let (on, label, count) = (
        RwSignal::new(true),
        RwSignal::new("hi".to_string()),
        RwSignal::new(2.0),
    );
    let page = mount(move || {
        view! {
            <Controls args=vec![
                Arg::new("on", "bool", on),
                Arg::new("label", "String", label),
                Arg::new("count", "f64", count),
            ] />
        }
    })
    .await;
    on.set(false);
    label.set("bye".to_string());
    count.set(7.0);

    page.find(".theoria-reset").click().await;

    assert_eq!(
        (
            on.get_untracked(),
            label.get_untracked(),
            count.get_untracked()
        ),
        (true, "hi".to_string(), 2.0),
        "{page}"
    );
}

#[wasm_bindgen_test]
async fn reset_shows_the_default_in_a_number_box_typed_in() {
    let page = one("count", RwSignal::new(2.0)).await;
    page.find("input[type=number]").type_text("7").await;

    page.find(".theoria-reset").click().await;

    assert_eq!(page.find("input[type=number]").value(), "2", "{page}");
}

#[wasm_bindgen_test]
async fn moving_a_bounded_slider_moves_its_number_box() {
    let page = one("radius", radius()).await;

    page.find("input[type=range]").type_text("0.5").await;

    assert_eq!(page.find("input[type=number]").value(), "0.5", "{page}");
}

#[wasm_bindgen_test]
async fn moving_a_bounded_slider_reaches_the_arg() {
    let radius = radius();
    let page = one("radius", radius).await;

    page.find("input[type=range]").type_text("0.5").await;

    assert_eq!(radius.get_untracked().value(), 0.5, "{page}");
}

#[wasm_bindgen_test]
async fn a_bounded_number_typed_out_of_range_shows_the_bound_when_it_loses_focus() {
    let page = one("radius", radius()).await;
    let number = page.find("input[type=number]");
    number.type_text("7").await;

    number.blur().await;

    assert_eq!(number.value(), "1", "{page}");
}

#[wasm_bindgen_test]
async fn a_bounded_number_typed_out_of_range_moves_the_slider_to_the_bound() {
    let page = one("radius", radius()).await;

    page.find("input[type=number]").type_text("7").await;

    assert_eq!(page.find("input[type=range]").value(), "1", "{page}");
}

#[wasm_bindgen_test]
async fn a_bounded_number_reaches_the_arg_clamped_while_it_is_typed() {
    let radius = radius();
    let page = one("radius", radius).await;

    page.find("input[type=number]").type_text("7").await;

    assert_eq!(radius.get_untracked().value(), 1.0, "{page}");
}

#[wasm_bindgen_test]
async fn a_bounded_number_keeps_its_text_while_it_is_typed() {
    let page = one("radius", radius()).await;
    let number = page.find("input[type=number]");

    number.type_text("7").await;

    assert_eq!(number.value(), "7", "{page}");
}

#[wasm_bindgen_test]
async fn a_bounded_number_typed_between_steps_reaches_the_arg_on_a_step() {
    let radius = radius();
    let page = one("radius", radius).await;

    page.find("input[type=number]").type_text("0.3").await;

    assert_eq!(radius.get_untracked().value(), 0.3125, "{page}");
}

#[wasm_bindgen_test]
async fn an_emptied_bounded_number_shows_the_value_again_when_it_loses_focus() {
    let page = one("radius", radius()).await;
    let number = page.find("input[type=number]");
    number.type_text("").await;

    number.blur().await;

    assert_eq!(number.value(), "0.25", "{page}");
}

#[wasm_bindgen_test]
async fn an_emptied_number_shows_the_value_again_when_it_loses_focus() {
    let page = one("count", RwSignal::new(2.0)).await;
    let number = page.find("input[type=number]");
    number.type_text("").await;

    number.blur().await;

    assert_eq!(number.value(), "2", "{page}");
}

fn ink() -> RwSignal<Color> {
    RwSignal::new(Color::from("#243832"))
}

#[wasm_bindgen_test]
async fn picking_a_color_writes_its_hex_into_the_text() {
    let page = one("ink", ink()).await;

    page.find("input[type=color]").type_text("#ff8000").await;

    assert_eq!(page.find("input[type=text]").value(), "#ff8000", "{page}");
}

#[wasm_bindgen_test]
async fn picking_a_color_reaches_the_arg() {
    let ink = ink();
    let page = one("ink", ink).await;

    page.find("input[type=color]").type_text("#ff8000").await;

    assert_eq!(ink.get_untracked(), Color::from("#ff8000"), "{page}");
}

#[wasm_bindgen_test]
async fn a_color_typed_as_a_function_reaches_the_arg_as_written() {
    let ink = ink();
    let page = one("ink", ink).await;

    page.find("input[type=text]")
        .type_text("rgb(36 56 50 / 0.8)")
        .await;

    assert_eq!(
        ink.get_untracked(),
        Color::from("rgb(36 56 50 / 0.8)"),
        "{page}"
    );
}

#[wasm_bindgen_test]
async fn a_color_typed_into_the_text_paints_the_swatch() {
    let page = one("ink", ink()).await;

    page.find("input[type=text]")
        .type_text("rgb(36 56 50 / 0.8)")
        .await;

    assert_eq!(
        page.find(".theoria-swatch > span")
            .style("background-color"),
        Some("rgba(36, 56, 50, 0.8)".to_string()),
        "{page}"
    );
}

#[wasm_bindgen_test]
async fn text_that_is_not_a_color_empties_the_swatch() {
    let page = one("ink", ink()).await;

    page.find("input[type=text]").type_text("notacolor").await;

    assert_eq!(
        page.find(".theoria-swatch > span")
            .style("background-color"),
        None,
        "{page}"
    );
}

/// The page, and the picker's value once a `click` event reaches it, with
/// `text` typed first. Uses `dispatch` rather than `click`, whose
/// `HTMLElement.click()` would open the picker.
async fn picker_clicked_on(text: &str) -> (Page, String) {
    let page = one("ink", ink()).await;
    page.find("input[type=text]").type_text(text).await;
    let picker = page.find("input[type=color]");

    picker.dispatch("click").await;

    let value = picker.value();
    (page, value)
}

#[wasm_bindgen_test]
async fn clicking_the_picker_starts_it_at_the_swatchs_opaque_color() {
    let (page, value) = picker_clicked_on("teal").await;
    assert_eq!(value, "#008080", "{page}");
}

#[wasm_bindgen_test]
async fn clicking_the_picker_starts_it_one_step_off_a_swatch_with_alpha() {
    let (page, value) = picker_clicked_on("rgb(36 56 50 / 0.8)").await;
    assert_eq!(value, "#243833", "{page}");
}

#[wasm_bindgen_test]
async fn a_menu_opens_on_the_selected_option() {
    let build = RwSignal::new(Choice::new(["dev", "0.13.0", "0.14.0"]).selected("0.13.0"));

    let page = one("build", build).await;

    assert_eq!(page.find("option:checked").text(), "0.13.0", "{page}");
}

#[wasm_bindgen_test]
async fn choosing_an_option_reaches_the_arg() {
    let build = RwSignal::new(Choice::new(["dev", "0.13.0", "0.14.0"]).selected("0.13.0"));
    let page = one("build", build).await;

    page.find("select").choose("2").await;

    assert_eq!(build.get_untracked().value(), "0.14.0", "{page}");
}

#[wasm_bindgen_test]
async fn choosing_a_labelled_option_gives_the_arg_the_value_under_it() {
    let font = RwSignal::new(
        Choice::labelled([
            ("Serif", "Georgia, serif"),
            ("Sans", "system-ui, sans-serif"),
        ])
        .selected("Sans"),
    );
    let page = one("font", font).await;

    page.find("select").choose("0").await;

    assert_eq!(font.get_untracked().value(), "Georgia, serif", "{page}");
}

/// A card, as a struct whose fields are the controls.
#[derive(Clone, Debug, StoryArg)]
struct Card {
    title: &'static str,
    #[story_arg(length(min = 0, max = 2, step = 0.125, unit = "rem"))]
    radius: &'static str,
    border: Border,
    shadow: Option<Shadow>,
}

#[derive(Clone, Debug, StoryArg)]
struct Border {
    width: Bounded,
}

#[derive(Clone, Debug, StoryArg)]
#[story_arg(seed = shadow())]
struct Shadow {
    blur: Bounded,
}

fn shadow() -> Shadow {
    Shadow {
        blur: Bounded::new(6.0).min(0.0).max(24.0).step(1.0),
    }
}

/// Shows each field of the card it gets, one per element.
#[story(card = Card {
    title: "Patio",
    radius: "0.5rem",
    border: Border { width: Bounded::new(1.0).min(0.0).max(8.0).step(1.0) },
    shadow: Some(shadow()),
})]
fn card(card: Signal<Card>) -> impl IntoView {
    view! {
        <p class="title">{move || card.get().title}</p>
        <p class="radius">{move || card.get().radius}</p>
        <p class="border">{move || card.get().border.width.value()}</p>
        <p class="shadow">
            {move || card.get().shadow.map_or_else(|| "none".to_string(), |s| s.blur.value().to_string())}
        </p>
    }
}

/// The card story beside its controls.
async fn card_panel() -> Page {
    mount(|| {
        let story = card();
        let args = story.args().to_vec();
        view! {
            <div class="stage">{story.view()}</div>
            <Controls args=args />
        }
    })
    .await
}

const TITLE: &str = r#"[role=group][aria-label="card"] input[aria-label="title"]"#;
const RADIUS_SLIDER: &str =
    r#"[role=group][aria-label="card"] input[type=range][aria-label="radius"]"#;
const CARD_CODE: &str = r#"[role=group][aria-label="card"] > .control-code code"#;
const BORDER_WIDTH: &str =
    r#"[role=group][aria-label="border"] input[type=number][aria-label="width"]"#;
const SHADOW_SWITCH: &str =
    r#"[role=group][aria-label="shadow"] input[type=checkbox][aria-label="shadow"]"#;
/// The shadow's blur box, which only a switched-on shadow draws.
const BLUR: &str = r#"[role=group][aria-label="shadow"] input[type=number][aria-label="blur"]"#;

#[wasm_bindgen_test]
async fn a_field_typed_into_under_its_structs_name_reaches_the_story() {
    let page = card_panel().await;

    page.find(TITLE).type_text("Porch").await;

    assert_eq!(page.find(".stage .title").text(), "Porch", "{page}");
}

#[wasm_bindgen_test]
async fn switching_a_group_off_takes_it_from_the_story() {
    let page = card_panel().await;

    page.find(SHADOW_SWITCH).click().await;

    assert_eq!(page.find(".stage .shadow").text(), "none", "{page}");
}

#[wasm_bindgen_test]
async fn switching_a_group_off_takes_its_fields_from_the_panel() {
    let page = card_panel().await;

    page.find(SHADOW_SWITCH).click().await;

    assert_eq!(page.count(BLUR), 0, "{page}");
}

#[wasm_bindgen_test]
async fn switching_a_group_on_again_shows_its_fields_as_they_were_left() {
    let page = card_panel().await;
    page.find(BLUR).type_text("9").await;
    page.find(SHADOW_SWITCH).click().await;

    page.find(SHADOW_SWITCH).click().await;

    assert_eq!(page.find(BLUR).value(), "9", "{page}");
}

#[wasm_bindgen_test]
async fn a_field_typed_into_inside_a_nested_group_reaches_the_story() {
    let page = card_panel().await;

    page.find(BORDER_WIDTH).type_text("4").await;

    assert_eq!(page.find(".stage .border").text(), "4", "{page}");
}

#[wasm_bindgen_test]
async fn moving_a_length_fields_slider_gives_the_story_the_length_in_its_unit() {
    let page = card_panel().await;

    page.find(RADIUS_SLIDER).type_text("1.5").await;

    assert_eq!(page.find(".stage .radius").text(), "1.5rem", "{page}");
}

#[wasm_bindgen_test]
async fn an_edit_to_a_field_rewrites_the_struct_args_code() {
    let page = card_panel().await;
    let before = page.find(CARD_CODE).text_content();
    assert!(
        before.contains(r#""Patio""#),
        "the card's code has no \"Patio\" title to change: {before}"
    );

    page.find(TITLE).type_text("Porch").await;

    assert_eq!(
        page.find(CARD_CODE).text_content(),
        before.replace(r#""Patio""#, r#""Porch""#),
        "{page}"
    );
}

#[derive(Clone, Debug, StoryArg)]
#[story_arg(seed = Tab { label: "New", width: 1.0 })]
struct Tab {
    label: &'static str,
    width: f64,
}

/// Shows each tab's label it gets, one per element, under a title.
#[story(
    tabs = vec![Tab { label: "Rust", width: 2.0 }, Tab { label: "TOML", width: 3.0 }],
    title = "Code",
)]
fn tabs(tabs: Signal<Vec<Tab>>, title: Signal<String>) -> impl IntoView {
    view! {
        <h2>{move || title.get()}</h2>
        <ul class="stage">
            {move || {
                tabs.get()
                    .into_iter()
                    .map(|tab| view! { <li>{tab.label}</li> })
                    .collect::<Vec<_>>()
            }}
        </ul>
    }
}

/// `story` beside its controls.
async fn story_panel(story: Story) -> Page {
    mount(move || {
        let args = story.args().to_vec();
        view! {
            {story.view()}
            <Controls args=args />
        }
    })
    .await
}

/// The label box of the tab at `index`.
fn tab_label(index: usize) -> String {
    format!(r#"[role=group][aria-label="tabs[{index}]"] input[aria-label="label"]"#)
}

#[wasm_bindgen_test]
async fn an_added_item_outlives_the_panel_drawing_its_rows_again() {
    let story = tabs();
    let title = story.arg("title").unwrap();
    let page = story_panel(story).await;
    page.find("button.control-add").click().await;
    page.find(&tab_label(2)).type_text("YAML").await;

    // A reset of an arg beside the list draws the panel's rows again.
    title.reset();
    leptos::task::tick().await;

    assert_eq!(page.texts(".stage li"), ["Rust", "TOML", "YAML"], "{page}");
}

#[wasm_bindgen_test]
async fn a_lists_reset_shows_the_default_in_an_items_number_box_typed_in() {
    let story = tabs();
    let tabs = story.arg("tabs").unwrap();
    let page = story_panel(story).await;
    let width = r#"[role=group][aria-label="tabs[0]"] input[aria-label="width"]"#;
    page.find(width).type_text("7").await;

    tabs.reset();
    leptos::task::tick().await;

    assert_eq!(page.find(width).value(), "2", "{page}");
}

#[wasm_bindgen_test]
async fn clicking_add_gives_the_story_an_item_at_the_seed() {
    let page = story_panel(tabs()).await;

    page.find("button.control-add").click().await;

    assert_eq!(page.texts(".stage li"), ["Rust", "TOML", "New"], "{page}");
}

#[wasm_bindgen_test]
async fn clicking_an_items_remove_takes_it_from_the_story() {
    let page = story_panel(tabs()).await;

    page.find(r#"button[aria-label="Remove tabs[1]"]"#)
        .click()
        .await;

    assert_eq!(page.texts(".stage li"), ["Rust"], "{page}");
}

#[wasm_bindgen_test]
async fn a_field_typed_into_in_an_added_item_reaches_the_story() {
    let page = story_panel(tabs()).await;
    page.find("button.control-add").click().await;

    page.find(&tab_label(2)).type_text("YAML").await;

    assert_eq!(page.texts(".stage li"), ["Rust", "TOML", "YAML"], "{page}");
}

#[wasm_bindgen_test]
async fn an_item_moved_up_by_a_remove_keeps_its_value_in_its_box() {
    let page = story_panel(tabs()).await;

    page.find(r#"button[aria-label="Remove tabs[0]"]"#)
        .click()
        .await;

    assert_eq!(page.find(&tab_label(0)).value(), "TOML", "{page}");
}

#[wasm_bindgen_test]
async fn reset_draws_the_start_items_again_at_their_start_values() {
    let page = story_panel(tabs()).await;
    page.find(r#"button[aria-label="Remove tabs[0]"]"#)
        .click()
        .await;
    page.find("button.control-add").click().await;

    page.find(".theoria-reset").click().await;

    assert_eq!(
        [
            page.find(&tab_label(0)).value(),
            page.find(&tab_label(1)).value()
        ],
        ["Rust", "TOML"],
        "{page}"
    );
}

#[derive(Clone, Debug, StoryArg)]
enum Code {
    Plain,
    Text(#[story_arg(lines)] String),
    Custom { label: String, bold: bool },
    Html(#[story_arg(lines)] String),
}

#[story(code = Code::Text("cargo test".into()))]
fn code_story(code: Signal<Code>) -> impl IntoView {
    view! {
        <p class="stage">
            {move || match code.get() {
                Code::Plain => "plain".to_string(),
                Code::Text(text) => format!("text:{text}"),
                Code::Custom { label, bold } => format!("custom:{label}:{bold}"),
                Code::Html(html) => format!("html:{html}"),
            }}
        </p>
    }
}

#[wasm_bindgen_test]
async fn choosing_another_variant_swaps_its_fields_and_reaches_the_story() {
    let page = story_panel(code_story()).await;

    page.find(r#"select[aria-label="code"]"#).choose("2").await;
    page.find(r#"input[aria-label="label"]"#)
        .type_text("Shell")
        .await;
    assert_eq!(page.find(".stage").text(), "custom:Shell:false", "{page}");

    page.find(r#"select[aria-label="code"]"#).choose("0").await;
    assert_eq!(page.count(".control-fields"), 0, "{page}");
    assert_eq!(page.find(".stage").text(), "plain", "{page}");
}

#[wasm_bindgen_test]
async fn switching_back_to_a_variant_keeps_its_edited_fields() {
    let page = story_panel(code_story()).await;
    page.find(r#"textarea[aria-label="code"]"#)
        .type_text("cargo run\ncargo test")
        .await;

    page.find(r#"select[aria-label="code"]"#).choose("0").await;
    page.find(r#"select[aria-label="code"]"#).choose("1").await;

    assert_eq!(
        page.find(r#"textarea[aria-label="code"]"#).value(),
        "cargo run\ncargo test",
        "{page}"
    );
    assert_eq!(
        page.find(".stage").text_content(),
        "text:cargo run\ncargo test",
        "{page}"
    );
}

#[wasm_bindgen_test]
async fn resetting_an_enum_arg_restores_its_menu_and_field_in_the_panel() {
    let page = story_panel(code_story()).await;
    page.find(r#"textarea[aria-label="code"]"#)
        .type_text("edited")
        .await;
    page.find(r#"select[aria-label="code"]"#).choose("0").await;

    page.find(".theoria-reset").click().await;

    assert_eq!(
        page.find(r#"select[aria-label="code"]"#).value(),
        "1",
        "{page}"
    );
    assert_eq!(
        page.find(r#"textarea[aria-label="code"]"#).value(),
        "cargo test",
        "{page}"
    );
    assert_eq!(page.find(".stage").text(), "text:cargo test", "{page}");
}

#[wasm_bindgen_test]
async fn choosing_a_matching_variant_carries_text_into_its_box_and_the_stage() {
    let page = story_panel(code_story()).await;
    page.find(r#"textarea[aria-label="code"]"#)
        .type_text("<b>hi</b>")
        .await;

    page.find(r#"select[aria-label="code"]"#).choose("3").await;

    assert_eq!(
        page.find(r#"textarea[aria-label="code"]"#).value(),
        "<b>hi</b>",
        "{page}"
    );
    assert_eq!(page.find(".stage").text(), "html:<b>hi</b>", "{page}");
}

/// The page's `navigator.clipboard` replaced until this is dropped.
struct Clipboard;

impl Clipboard {
    /// Replaces it with `value`, a JavaScript expression.
    fn replaced_with(value: &str) -> Self {
        run(&format!(
            "Object.defineProperty(navigator, 'clipboard', {{ configurable: true, value: {value} }})"
        ));
        Self
    }

    fn that_takes_writes() -> Self {
        Self::replaced_with("{ writeText: () => Promise.resolve() }")
    }

    fn that_refuses_writes() -> Self {
        Self::replaced_with(
            "{ writeText: () => Promise.reject(new DOMException('refused', 'NotAllowedError')) }",
        )
    }

    /// None, as on a page that is not a secure context.
    fn missing() -> Self {
        Self::replaced_with("undefined")
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        // The browser's own is on the prototype.
        run("delete navigator.clipboard");
    }
}

fn run(script: &str) {
    Function::new_no_args(script)
        .call0(&JsValue::NULL)
        .expect("the script runs");
}

const COPY: &str = r#"button[aria-label="Copy card"]"#;

#[wasm_bindgen_test]
async fn copy_says_it_copied() {
    let _clipboard = Clipboard::that_takes_writes();
    let page = card_panel().await;

    page.find(COPY).click().await;

    assert_eq!(page.find(COPY).text(), "Copied", "{page}");
}

#[wasm_bindgen_test]
async fn copy_the_browser_refuses_says_it_failed() {
    let _clipboard = Clipboard::that_refuses_writes();
    let page = card_panel().await;

    page.find(COPY).click().await;

    assert_eq!(page.find(COPY).text(), "Failed", "{page}");
}

#[wasm_bindgen_test]
async fn copy_on_a_page_with_no_clipboard_says_it_failed() {
    let _clipboard = Clipboard::missing();
    let page = card_panel().await;

    page.find(COPY).click().await;

    assert_eq!(page.find(COPY).text(), "Failed", "{page}");
}

#[wasm_bindgen_test]
async fn what_copy_did_is_told_to_a_screen_reader() {
    let _clipboard = Clipboard::that_refuses_writes();
    let page = card_panel().await;

    page.find(COPY).click().await;

    let told = page.find(r#"[aria-label="card"] > .control-code [role=status]"#);
    assert_eq!(told.text(), "Failed", "{page}");
}
