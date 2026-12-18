use leptos::prelude::*;

use crate::{Bounded, Choice, Color, StoryArg, story};

#[story(words = "Before")]
fn tracked_words(words: Signal<String>) -> impl IntoView {
    view! { <p>{move || words.get()}</p> }
}

#[story(words = "Before")]
fn untracked_words(words: Signal<String>) -> impl IntoView {
    let start = words.get();
    view! { <p>{start}</p> }
}

#[story(
    on = false,
    count = 1.0,
    radius = Bounded::new(0.25).min(0.0).max(1.0).step(0.25),
    words = "Hello",
    ink = "#243832",
    size = Choice::new(["sm", "md", "lg"]),
)]
fn leaves(
    on: Signal<bool>,
    count: Signal<f64>,
    radius: Signal<Bounded>,
    words: Signal<String>,
    ink: Signal<Color>,
    size: Signal<Choice<&'static str>>,
) -> impl IntoView {
    view! {
        <p
            data-on=move || on.get().to_string()
            data-count=move || count.get().to_string()
            data-radius=move || radius.get().value().to_string()
            data-words=move || words.get()
            data-ink=move || ink.get().to_string()
            data-size=move || size.get().value()
        />
    }
}

#[derive(Clone, Debug, StoryArg)]
#[story_arg(seed = Code::Plain)]
enum Code {
    Plain,
    Text(#[story_arg(lines)] String),
    Html(String),
}

#[derive(Clone, Debug, StoryArg)]
#[story_arg(seed = Theme { paper: "#ffffff" })]
struct Theme {
    #[story_arg(color)]
    paper: &'static str,
}

#[story(
    theme = Theme { paper: "#f6f1e7" },
    dark = None,
    code = Code::Text("cargo test".into()),
    tabs = vec![("Shell", Code::Text("cargo test".into()))],
)]
fn structured(
    theme: Signal<Theme>,
    dark: Signal<Option<Theme>>,
    code: Signal<Code>,
    tabs: Signal<Vec<(&'static str, Code)>>,
) -> impl IntoView {
    view! {
        <p
            data-paper=move || theme.get().paper
            data-dark=move || dark.get().map_or("none", |theme| theme.paper)
            data-code=move || format!("{:?}", code.get())
            data-tabs=move || format!("{:?}", tabs.get())
        />
    }
}

#[story(words = "Before")]
fn plain_words(words: String) -> impl IntoView {
    view! { <p>{words}</p> }
}

#[test]
fn view_after_takes_the_view_before_running_edits() {
    let tracked = leptotes::dom(|| {
        tracked_words().view_after(|c| {
            c.arg("words").set_text("After");
        })
    });
    assert_eq!(tracked.find("p").text(), "After", "{tracked}");

    let untracked = leptotes::dom(|| {
        untracked_words().view_after(|c| {
            c.arg("words").set_text("After");
        })
    });
    assert_eq!(untracked.find("p").text(), "Before", "{untracked}");
}

#[test]
fn controls_edits_a_plain_value_arg_before_view() {
    let dom = leptotes::dom(|| {
        let story = plain_words();
        story.controls().arg("words").set_text("After");
        story.view()
    });
    assert_eq!(dom.find("p").text(), "After", "{dom}");
}

#[test]
fn set_bool_updates_a_checkbox_arg() {
    let dom = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("on").set_bool(true);
        })
    });
    assert_eq!(dom.find("p").attr("data-on"), Some("true"), "{dom}");
}

#[test]
fn set_num_updates_a_number_arg() {
    let dom = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("count").set_num(4.5);
        })
    });
    assert_eq!(dom.find("p").attr("data-count"), Some("4.5"), "{dom}");
}

#[test]
fn set_num_clamps_and_snaps_a_bounded_arg() {
    let dom = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("radius").set_num(5.0);
        })
    });
    assert_eq!(dom.find("p").attr("data-radius"), Some("1"), "{dom}");
}

#[test]
fn set_text_updates_a_text_arg() {
    let dom = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("words").set_text("Updated");
        })
    });
    assert_eq!(dom.find("p").attr("data-words"), Some("Updated"), "{dom}");
}

#[test]
fn set_color_updates_a_color_arg() {
    let dom = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("ink").set_color("rebeccapurple");
        })
    });
    assert_eq!(
        dom.find("p").attr("data-ink"),
        Some("rebeccapurple"),
        "{dom}"
    );
}

#[test]
fn select_picks_a_choice_option_by_index() {
    let dom = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("size").select(2);
        })
    });
    assert_eq!(dom.find("p").attr("data-size"), Some("lg"), "{dom}");
}

#[test]
fn select_label_picks_a_choice_option_by_label() {
    let dom = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("size").select_label("md");
        })
    });
    assert_eq!(dom.find("p").attr("data-size"), Some("md"), "{dom}");
}

#[test]
fn field_edits_a_group_field() {
    let dom = leptotes::dom(|| {
        structured().view_after(|c| {
            c.arg("theme").field("paper").set_color("#111111");
        })
    });
    assert_eq!(dom.find("p").attr("data-paper"), Some("#111111"), "{dom}");
}

#[test]
fn set_switch_turns_on_an_option_arg_and_chains_to_its_fields() {
    let dom = leptotes::dom(|| {
        structured().view_after(|c| {
            c.arg("dark")
                .set_switch(true)
                .field("paper")
                .set_color("#000000");
        })
    });
    assert_eq!(dom.find("p").attr("data-dark"), Some("#000000"), "{dom}");
}

#[test]
fn select_label_switches_an_enum_variant_and_chains_to_its_fields() {
    let dom = leptotes::dom(|| {
        structured().view_after(|c| {
            c.arg("code")
                .select_label("Html")
                .field("0")
                .set_text("<b>hi</b>");
        })
    });
    assert_eq!(
        dom.find("p").attr("data-code"),
        Some("Html(\"<b>hi</b>\")"),
        "{dom}"
    );
}

#[test]
fn add_and_item_edit_a_list_of_pairs_and_nested_enum_variants() {
    let dom = leptotes::dom(|| {
        structured().view_after(|c| {
            c.arg("tabs").add().item(1).field("0").set_text("Rust");
            c.arg("tabs")
                .item(1)
                .field("1")
                .select(1)
                .field("0")
                .set_text("fn main() {}");
        })
    });
    assert_eq!(
        dom.find("p").attr("data-tabs"),
        Some("[(\"Shell\", Text(\"cargo test\")), (\"Rust\", Text(\"fn main() {}\"))]"),
        "{dom}"
    );
}

#[test]
fn remove_takes_out_a_list_item() {
    let dom = leptotes::dom(|| {
        structured().view_after(|c| {
            c.arg("tabs").remove(0);
        })
    });
    assert_eq!(dom.find("p").attr("data-tabs"), Some("[]"), "{dom}");
}

#[test]
fn control_reset_puts_back_only_that_arg() {
    let dom = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("words").set_text("Changed").reset();
            c.arg("on").set_bool(true);
        })
    });
    assert_eq!(dom.find("p").attr("data-words"), Some("Hello"), "{dom}");
    assert_eq!(dom.find("p").attr("data-on"), Some("true"), "{dom}");
}

#[test]
fn controls_reset_puts_back_every_arg() {
    let dom = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("words").set_text("Changed");
            c.arg("on").set_bool(true);
            c.reset();
        })
    });
    assert_eq!(dom.find("p").attr("data-words"), Some("Hello"), "{dom}");
    assert_eq!(dom.find("p").attr("data-on"), Some("false"), "{dom}");
}

#[test]
#[should_panic(expected = "has no arg `missing`")]
fn missing_arg_panics_naming_the_arg() {
    let _ = leptotes::dom(|| {
        leaves().view_after(|c| {
            let _ = c.arg("missing");
        })
    });
}

#[test]
#[should_panic(expected = "`theme` has no field `missing`")]
fn missing_group_field_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        structured().view_after(|c| {
            let _ = c.arg("theme").field("missing");
        })
    });
}

#[test]
#[should_panic(expected = "`code` has no field `missing`")]
fn missing_variant_field_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        structured().view_after(|c| {
            let _ = c.arg("code").field("missing");
        })
    });
}

#[test]
#[should_panic(expected = "`words` has no fields")]
fn field_on_a_leaf_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        leaves().view_after(|c| {
            let _ = c.arg("words").field("0");
        })
    });
}

#[test]
#[should_panic(expected = "`tabs` has 1 item(s), not index 1")]
fn item_out_of_range_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        structured().view_after(|c| {
            let _ = c.arg("tabs").item(1);
        })
    });
}

#[test]
#[should_panic(expected = "`words` is not a list")]
fn item_on_a_non_list_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        leaves().view_after(|c| {
            let _ = c.arg("words").item(0);
        })
    });
}

#[test]
#[should_panic(expected = "`words` did not get a checkbox")]
fn set_bool_on_wrong_control_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("words").set_bool(true);
        })
    });
}

#[test]
#[should_panic(expected = "`words` did not get a number control")]
fn set_num_on_wrong_control_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("words").set_num(1.0);
        })
    });
}

#[test]
#[should_panic(expected = "`tabs[0].1` did not get a text box")]
fn set_text_on_nested_wrong_control_panics_naming_the_full_path() {
    let _ = leptotes::dom(|| {
        structured().view_after(|c| {
            c.arg("tabs").item(0).field("1").set_text("nope");
        })
    });
}

#[test]
#[should_panic(expected = "`words` did not get a color control")]
fn set_color_on_wrong_control_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("words").set_color("#fff");
        })
    });
}

#[test]
#[should_panic(expected = "`size` has 3 option(s), not index 3")]
fn select_out_of_range_on_choice_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("size").select(3);
        })
    });
}

#[test]
#[should_panic(expected = "`code` has 3 variant(s), not index 3")]
fn select_out_of_range_on_variant_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        structured().view_after(|c| {
            c.arg("code").select(3);
        })
    });
}

#[test]
#[should_panic(expected = "`words` did not get a menu")]
fn select_on_wrong_control_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("words").select(0);
        })
    });
}

#[test]
#[should_panic(expected = "`size` has no option labelled \"xl\"")]
fn select_label_missing_on_choice_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("size").select_label("xl");
        })
    });
}

#[test]
#[should_panic(expected = "`code` has no variant named \"Missing\"")]
fn select_label_missing_on_variant_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        structured().view_after(|c| {
            c.arg("code").select_label("Missing");
        })
    });
}

#[test]
#[should_panic(expected = "`words` did not get a menu")]
fn select_label_on_wrong_control_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("words").select_label("x");
        })
    });
}

#[test]
#[should_panic(expected = "`theme` has no switch")]
fn set_switch_without_a_switch_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        structured().view_after(|c| {
            c.arg("theme").set_switch(true);
        })
    });
}

#[test]
#[should_panic(expected = "`words` is not a list")]
fn add_on_non_list_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("words").add();
        })
    });
}

#[test]
#[should_panic(expected = "`tabs` has 1 item(s), not index 1")]
fn remove_out_of_range_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        structured().view_after(|c| {
            c.arg("tabs").remove(1);
        })
    });
}

#[test]
#[should_panic(expected = "`words` is not a list")]
fn remove_on_non_list_panics_naming_the_path() {
    let _ = leptotes::dom(|| {
        leaves().view_after(|c| {
            c.arg("words").remove(0);
        })
    });
}

#[test]
fn arg_returns_the_control_s_underlying_arg() {
    Owner::new().with(|| {
        let story = structured();
        let arg = story
            .controls()
            .arg("tabs")
            .item(0)
            .field("1")
            .field("0")
            .arg();
        assert_eq!(arg.name(), "0");
        assert_eq!(arg.rows(), Some(4));
    });
}

#[test]
fn label_reads_a_named_field_heading_and_none_when_unset() {
    #[derive(Clone, Debug, StoryArg)]
    enum Snippet {
        Text(#[story_arg(name = "code", lines)] String),
    }

    #[story(snippet = Snippet::Text("hi".into()))]
    fn snippet_story(snippet: Signal<Snippet>) -> impl IntoView {
        view! { <p>{move || format!("{:?}", snippet.get())}</p> }
    }

    Owner::new().with(|| {
        let story = snippet_story();
        assert_eq!(story.controls().arg("snippet").label(), None);
        assert_eq!(
            story.controls().arg("snippet").field("0").label(),
            Some("code")
        );
    });
}

#[test]
fn rows_reads_the_line_count_of_a_multiline_text_control() {
    Owner::new().with(|| {
        let story = structured();
        assert_eq!(story.controls().arg("code").field("0").rows(), Some(4));
        assert_eq!(
            story
                .controls()
                .arg("code")
                .select_label("Html")
                .field("0")
                .rows(),
            None
        );
    });
}

#[test]
fn bool_reads_a_checkbox_control_before_and_after_editing() {
    Owner::new().with(|| {
        let story = leaves();
        let on = story.controls().arg("on");
        assert!(!on.bool());
        on.set_bool(true);
        assert!(on.bool());
    });
}

#[test]
fn num_reads_both_number_and_bounded_controls() {
    Owner::new().with(|| {
        let story = leaves();
        assert_eq!(story.controls().arg("count").num(), 1.0);
        assert_eq!(story.controls().arg("radius").num(), 0.25);
        story.controls().arg("radius").set_num(0.5);
        assert_eq!(story.controls().arg("radius").num(), 0.5);
    });
}

#[test]
fn bounded_reads_a_bounded_control_s_value_bounds_and_step() {
    Owner::new().with(|| {
        let story = leaves();
        assert_eq!(
            story.controls().arg("radius").bounded(),
            Bounded::new(0.25).min(0.0).max(1.0).step(0.25)
        );
    });
}

#[test]
fn text_reads_a_text_control_nested_in_a_list_pair_variant() {
    Owner::new().with(|| {
        let story = structured();
        let text = story
            .controls()
            .arg("tabs")
            .item(0)
            .field("1")
            .field("0")
            .text();
        assert_eq!(text, "cargo test");
    });
}

#[test]
fn color_reads_a_color_control_inside_a_group() {
    Owner::new().with(|| {
        let story = structured();
        assert_eq!(
            story.controls().arg("theme").field("paper").color(),
            Color::from("#f6f1e7")
        );
    });
}

#[test]
fn selected_and_selected_label_read_a_choice_control() {
    Owner::new().with(|| {
        let leaves = leaves();
        let size = leaves.controls().arg("size");
        assert_eq!(size.selected(), 0);
        assert_eq!(size.selected_label(), "sm");
        size.select_label("lg");
        assert_eq!(size.selected(), 2);
        assert_eq!(size.selected_label(), "lg");
    });
}

#[test]
fn selected_and_selected_label_read_an_enum_variant_control() {
    Owner::new().with(|| {
        let structured = structured();
        let code = structured.controls().arg("tabs").add().item(1).field("1");
        assert_eq!(code.selected(), 0);
        assert_eq!(code.selected_label(), "Plain");
        code.select_label("Text");
        assert_eq!(code.selected(), 1);
        assert_eq!(code.selected_label(), "Text");
    });
}

#[test]
fn switch_reads_an_option_control_s_switch_state() {
    Owner::new().with(|| {
        let story = structured();
        let dark = story.controls().arg("dark");
        assert!(!dark.switch());
        dark.set_switch(true);
        assert!(dark.switch());
    });
}

#[test]
#[should_panic(expected = "`words` did not get a checkbox")]
fn bool_on_wrong_control_panics_naming_the_path() {
    Owner::new().with(|| {
        let _ = leaves().controls().arg("words").bool();
    });
}

#[test]
#[should_panic(expected = "`words` did not get a number control")]
fn num_on_wrong_control_panics_naming_the_path() {
    Owner::new().with(|| {
        let _ = leaves().controls().arg("words").num();
    });
}

#[test]
#[should_panic(expected = "`count` did not get a bounded control")]
fn bounded_on_plain_number_panics_naming_the_path() {
    Owner::new().with(|| {
        let _ = leaves().controls().arg("count").bounded();
    });
}

#[test]
#[should_panic(expected = "`tabs[0].1` did not get a text box")]
fn text_on_nested_wrong_control_panics_naming_the_full_path() {
    Owner::new().with(|| {
        let _ = structured()
            .controls()
            .arg("tabs")
            .item(0)
            .field("1")
            .text();
    });
}

#[test]
#[should_panic(expected = "`words` did not get a color control")]
fn color_on_wrong_control_panics_naming_the_path() {
    Owner::new().with(|| {
        let _ = leaves().controls().arg("words").color();
    });
}

#[test]
#[should_panic(expected = "`words` did not get a menu")]
fn selected_on_wrong_control_panics_naming_the_path() {
    Owner::new().with(|| {
        let _ = leaves().controls().arg("words").selected();
    });
}

#[test]
#[should_panic(expected = "`words` did not get a menu")]
fn selected_label_on_wrong_control_panics_naming_the_path() {
    Owner::new().with(|| {
        let _ = leaves().controls().arg("words").selected_label();
    });
}

#[test]
#[should_panic(expected = "`theme` has no switch")]
fn switch_without_a_switch_panics_naming_the_path() {
    Owner::new().with(|| {
        let _ = structured().controls().arg("theme").switch();
    });
}

#[test]
fn code_reads_a_struct_args_copy_text_and_follows_edits() {
    Owner::new().with(|| {
        let story = structured();
        let theme = story.controls().arg("theme");
        assert_eq!(theme.code(), "Theme {\n    paper: \"#f6f1e7\",\n}");
        theme.field("paper").set_color("#111111");
        assert_eq!(theme.code(), "Theme {\n    paper: \"#111111\",\n}");
    });
}

#[test]
#[should_panic(expected = "`words` has no Copy box")]
fn code_on_a_leaf_panics_naming_the_path() {
    Owner::new().with(|| {
        let _ = leaves().controls().arg("words").code();
    });
}

#[test]
#[should_panic(expected = "`theme.paper` has no Copy box")]
fn code_on_a_nested_field_panics_naming_the_full_path() {
    Owner::new().with(|| {
        let _ = structured().controls().arg("theme").field("paper").code();
    });
}

#[derive(Clone, Debug, StoryArg)]
#[story_arg(copy = format_code_input, seed = CodeInput { language: Choice::labelled([("Plain", None), ("Rust", Some("rs"))]), code: "fn main() {}".into() })]
struct CodeInput {
    language: Choice<Option<&'static str>>,
    #[story_arg(lines)]
    code: String,
}

fn format_code_input(input: &CodeInput) -> String {
    match input.language.value() {
        None => format!("{:?}", input.code),
        Some(ext) => format!("Code::html(snippets::SNIPPET) /* snippets/snippet.{ext} */"),
    }
}

#[story(
    input = CodeInput {
        language: Choice::labelled([("Plain", None), ("Rust", Some("rs"))]),
        code: "let x = 1;".into(),
    },
    tabs = vec![CodeInput {
        language: Choice::labelled([("Plain", None), ("Rust", Some("rs"))]),
        code: "let x = 1;".into(),
    }],
)]
fn custom_copy_struct(input: Signal<CodeInput>, tabs: Signal<Vec<CodeInput>>) -> impl IntoView {
    view! { <p data-n=move || tabs.get().len()>{move || input.get().code}</p> }
}

#[test]
fn story_arg_copy_formats_a_struct_and_composes_in_a_vec() {
    Owner::new().with(|| {
        let story = custom_copy_struct();
        let input = story.controls().arg("input");
        assert_eq!(input.code(), "\"let x = 1;\"");

        input.field("language").select_label("Rust");
        assert_eq!(
            input.code(),
            "Code::html(snippets::SNIPPET) /* snippets/snippet.rs */"
        );

        let tabs = story.controls().arg("tabs");
        tabs.item(0).field("language").select_label("Rust");
        tabs.add();
        assert_eq!(
            tabs.code(),
            "vec![\n    Code::html(snippets::SNIPPET) /* snippets/snippet.rs */,\n    \"fn main() {}\",\n]"
        );
    });
}

#[derive(Clone, Debug, StoryArg)]
#[story_arg(color, seed = Swatch::Solid("#ffffff"), copy = Swatch::format_copy)]
enum Swatch {
    Solid(&'static str),
    None,
}

impl Swatch {
    fn format_copy(&self) -> String {
        match self {
            Self::Solid(hex) => format!("Swatch::hex({hex:?})"),
            Self::None => String::from("Swatch::transparent()"),
        }
    }
}

#[story(swatch = Some(Swatch::Solid("#243832")))]
fn custom_copy_enum(swatch: Signal<Option<Swatch>>) -> impl IntoView {
    view! { <p>{move || format!("{:?}", swatch.get())}</p> }
}

#[test]
fn story_arg_copy_formats_an_enum_combined_with_seed_and_color() {
    Owner::new().with(|| {
        let story = custom_copy_enum();
        let swatch = story.controls().arg("swatch");
        assert_eq!(swatch.code(), "Some(\n    Swatch::hex(\"#243832\"),\n)");

        swatch.field("0").set_color("#112233");
        assert_eq!(swatch.code(), "Some(\n    Swatch::hex(\"#112233\"),\n)");

        swatch.select_label("None");
        assert_eq!(swatch.code(), "Some(\n    Swatch::transparent(),\n)");

        swatch.set_switch(false);
        assert_eq!(swatch.code(), "None");
    });
}
