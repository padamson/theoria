//! leptotes component test for `Markdown`.

use leptos::prelude::*;
use leptotes::Dom;

use super::Markdown;

fn rendered() -> Dom {
    leptotes::dom(|| {
        view! {
            <Markdown text="# Title\n\nSome **bold** text and a list:\n\n- one\n- two" />
        }
    })
}

#[test]
fn a_heading_is_drawn_as_a_heading() {
    let dom = rendered();
    assert_eq!(dom.find(".theoria-md > h1").text(), "Title", "{dom}");
}

#[test]
fn emphasis_is_drawn_as_strong() {
    let dom = rendered();
    assert_eq!(dom.find(".theoria-md strong").text(), "bold", "{dom}");
}

#[test]
fn a_list_is_drawn_as_its_items() {
    let dom = rendered();
    assert_eq!(dom.texts(".theoria-md > ul > li"), ["one", "two"], "{dom}");
}

fn drawn(text: &'static str) -> Dom {
    leptotes::dom(move || view! { <Markdown text=text /> })
}

#[test]
fn a_doc_link_to_an_item_is_drawn_as_its_name_in_code() {
    for (text, line) in [
        ("The mark of [`Brand`].", "The mark of Brand."),
        ("The mark of [`Brand`][].", "The mark of Brand."),
        ("The mark of [`Brand`](crate::Brand).", "The mark of Brand."),
        (
            "The mark of [`Brand`].\n\n[`Brand`]: crate::Brand",
            "The mark of Brand.",
        ),
    ] {
        let dom = drawn(text);
        assert_eq!(dom.find("p").text(), line, "{text}: {dom}");
        assert_eq!(dom.find("p > code").text(), "Brand", "{text}: {dom}");
    }
}

#[test]
fn a_doc_link_with_words_of_its_own_is_drawn_as_the_words() {
    for text in [
        "As [the brand][`Brand`] has it.",
        "As [the brand][crate::Brand] has it.",
        "As [the brand](crate::Brand) has it.",
        "As [the brand](Brand) has it.",
        "As [the brand](crate::Brand#structfield.name) has it.",
        "As [the brand](Brand#fields) has it.",
        "As [the brand][Brand] has it.",
        "As [the brand](brand()) has it.",
        "As [the brand](brand!) has it.",
        "As [the brand](Signal<T>) has it.",
        "As [the brand][brand()] has it.",
    ] {
        let dom = drawn(text);
        assert_eq!(
            dom.find("p").text(),
            "As the brand has it.",
            "{text}: {dom}"
        );
        assert_eq!(dom.count("a"), 0, "{text}: {dom}");
    }
}

#[test]
fn a_link_to_a_page_stays_a_link() {
    for url in [
        "https://example.com/a::b",
        "guide.html",
        "guide",
        "guide#install",
        "LICENSE",
        "guide.html#Foo::bar",
        "#Foo::bar",
    ] {
        let dom = leptotes::dom(
            move || view! { <Markdown text=format!("See [the page]({url}) now.") /> },
        );
        let link = dom.find("p > a");
        assert_eq!(link.attr("href"), Some(url), "{dom}");
        assert_eq!(link.text(), "the page", "{dom}");
    }
}

#[test]
fn brackets_that_are_no_doc_link_are_drawn_as_written() {
    for text in [
        "An [optional] word.",
        "The cell at grid[0][1].",
        "The cell at grid[Axis::X].",
        "The cell at a_[Axis::X].",
        "The cell at f(x)[Axis::X].",
        "The cell at grid[i][Axis::X].",
        "Log in as [root@localhost].",
        "Pass vec![Size::Small] here.",
        "Pass &[Size::Small] here.",
        "The cell at m [i][j].",
        "An [Important!] word.",
        "Put #[leptos::component] on it.",
        "Any of [Size::Small, Size::Large].",
        "The path [::].",
    ] {
        let dom = drawn(text);
        assert_eq!(dom.find("p").text(), text, "{dom}");
    }
    for (text, line) in [
        ("One of [`Small`, `Large`].", "One of [Small, Large]."),
        ("One of [`Vec<T>`, `Box<T>`].", "One of [Vec<T>, Box<T>]."),
        ("The index [`0`].", "The index [0]."),
        ("The cell at `grid`[`i`].", "The cell at grid[i]."),
        ("Where [`a<b`].", "Where [a<b]."),
        ("Where [`a>b`].", "Where [a>b]."),
        ("Not [`Vec<T>of`].", "Not [Vec<T>of]."),
    ] {
        let dom = drawn(text);
        assert_eq!(dom.find("p").text(), line, "{dom}");
    }
}

#[test]
fn a_doc_link_is_drawn_as_rustdoc_draws_it() {
    for (text, line) in [
        ("[`Signal<Theme>`]", "Signal<Theme>"),
        ("[`drawn()`]", "drawn()"),
        ("[`Vec<T>::new()`]", "Vec<T>::new()"),
        ("[`Vec::<T>`]", "Vec::<T>"),
        ("[`Map<K, &'static str>`]", "Map<K, &'static str>"),
        ("[`Vec::<T>::new`]", "Vec::<T>::new"),
        ("[`Signal<Option<Theme>>`]", "Signal<Option<Theme>>"),
        ("[`view!`]", "view!"),
        ("[`view!{}`]", "view!{}"),
        ("[`story!()`]", "story!()"),
        ("[`story_impl`]", "story_impl"),
        ("[`_private`]", "_private"),
        ("[`struct@Brand`]", "Brand"),
        ("[fn@drawn]", "drawn"),
        ("[crate::Brand]", "crate::Brand"),
        ("[the brand](struct@Brand)", "the brand"),
    ] {
        let dom = drawn(text);
        assert_eq!(dom.find("p").text(), line, "{text}: {dom}");
        assert_eq!(dom.count("a"), 0, "{text}: {dom}");
    }
}

/// On the text, since a parser drops a `</a>` that closes nothing.
#[test]
fn a_doc_link_leaves_no_tag_of_its_own() {
    assert_eq!(
        super::markdown::to_html("[`Brand`]"),
        "<p><code>Brand</code></p>\n"
    );
}

#[test]
fn a_page_link_after_a_doc_link_stays_a_link() {
    let dom = drawn("[`Brand`] on [the page](guide.html) now.");
    assert_eq!(dom.find("p").text(), "Brand on the page now.", "{dom}");
    assert_eq!(dom.texts("a"), ["the page"], "{dom}");
}

#[test]
fn a_kind_outside_a_doc_link_is_drawn_as_written() {
    for text in ["fn@drawn", "`fn@drawn`"] {
        let dom = drawn(text);
        assert_eq!(dom.find("p").text(), "fn@drawn", "{dom}");
    }
}

#[test]
fn a_doc_link_is_found_against_the_marks_and_words_around_it() {
    for (text, line) in [
        ("_[`Brand`]_", "Brand"),
        ("__[crate::Brand]__", "crate::Brand"),
        ("*[`Brand`]*", "Brand"),
        ("The mark (see [`Brand`]).", "The mark (see Brand)."),
        ("`Vec<`[`Brand`]`>`", "Vec<Brand>"),
        ("Takes &[`Brand`] here.", "Takes &Brand here."),
        ("これは[`Brand`]です", "これはBrandです"),
    ] {
        let dom = drawn(text);
        assert_eq!(dom.find("p").text(), line, "{text}: {dom}");
    }
}

#[test]
fn a_page_link_with_an_item_in_its_words_stays_a_link() {
    let dom = drawn("Now [see [`Brand`] here](guide.html), or [`Theme`].");
    let link = dom.find("p > a");
    assert_eq!(link.attr("href"), Some("guide.html"), "{dom}");
    assert_eq!(link.text(), "see [Brand] here", "{dom}");
    assert_eq!(
        dom.find("p").text(),
        "Now see [Brand] here, or Theme.",
        "{dom}"
    );
}

#[test]
fn an_email_address_that_starts_as_a_kind_stays_a_link() {
    let dom = drawn("<fn@localhost>");
    let link = dom.find("p > a");
    assert_eq!(link.attr("href"), Some("mailto:fn@localhost"), "{dom}");
    assert_eq!(link.text(), "fn@localhost", "{dom}");
}

#[test]
fn a_doc_link_with_an_item_in_its_words_is_drawn_as_the_words() {
    let dom = drawn("As [the [`Brand`] struct](crate::Brand) has it.");
    assert_eq!(
        dom.find("p").text(),
        "As the [Brand] struct has it.",
        "{dom}"
    );
}
