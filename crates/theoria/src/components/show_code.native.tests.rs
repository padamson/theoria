//! leptotes component test for `ShowCode`.

use leptos::prelude::*;
use leptotes::Dom;

use super::ShowCode;

fn shown() -> Dom {
    leptotes::dom(|| view! { <ShowCode source="view! { <Yard /> }" /> })
}

#[test]
fn the_toggle_is_labelled_show_code() {
    let dom = shown();
    assert_eq!(
        dom.find("details.theoria-code > summary").text(),
        "Show code",
        "{dom}"
    );
}

#[test]
fn the_source_is_shown_as_written_in_a_code_block() {
    let dom = shown();
    assert_eq!(
        dom.find("details.theoria-code pre > code").text(),
        "view! { <Yard /> }",
        "{dom}"
    );
}

#[test]
fn rust_tokens_in_show_code_are_wrapped_in_theoria_highlight_spans() {
    let source = "let x: Yard = view! { <Yard yard_w=70.0 /> }; // comment";
    let dom = leptotes::dom(|| view! { <ShowCode source=source /> });
    assert_eq!(
        dom.find("details.theoria-code pre > code").text(),
        source,
        "{dom}"
    );
    assert_eq!(
        dom.texts("details.theoria-code .theoria-hl-kw"),
        ["let"],
        "{dom}"
    );
    assert_eq!(
        dom.texts("details.theoria-code .theoria-hl-type"),
        ["Yard", "Yard"],
        "{dom}"
    );
    assert_eq!(
        dom.texts("details.theoria-code .theoria-hl-macro"),
        ["view!"],
        "{dom}"
    );
    assert_eq!(
        dom.texts("details.theoria-code .theoria-hl-num"),
        ["70.0"],
        "{dom}"
    );
    assert_eq!(
        dom.texts("details.theoria-code .theoria-hl-cmt"),
        ["// comment"],
        "{dom}"
    );
}

#[test]
fn every_highlight_class_has_a_rule_in_the_gallery_stylesheet() {
    let css = include_str!("gallery.css");
    for kind in crate::highlight::TokenKind::HIGHLIGHTED {
        let cls = kind.class().expect("highlighted kind has a class");
        let selector = format!(".{cls}");
        assert!(
            css.contains(&selector),
            "gallery.css is missing a rule for {selector}"
        );
    }
}
