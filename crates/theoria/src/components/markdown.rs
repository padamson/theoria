//! Render a Markdown string (a story's description) to HTML for the
//! gallery's panel.
//! Headings, lists, emphasis, code, and links are supported; the MDX
//! *authoring format* is not.
//!
//! The input is trusted: a description is text in the stories crate's
//! source, not user input, so the rendered HTML is set directly as
//! `inner_html`.

use leptos::prelude::*;
use pulldown_cmark::{BrokenLink, Event, LinkType, Options, Parser, Tag, TagEnd, html};

/// Markdown source → HTML string. A rustdoc link to an item has no page to
/// open here, so it is drawn as its text.
pub fn to_html(md: &str) -> String {
    // Links do not nest, so one made in another's words would undo it.
    let links: Vec<_> = Parser::new(md)
        .into_offset_iter()
        .filter_map(|(event, span)| matches!(event, Event::Start(Tag::Link { .. })).then_some(span))
        .collect();
    let to_item = |link: BrokenLink<'_>| {
        let start = link.span.start;
        let has_words = link.link_type == LinkType::Reference;
        (names_an_item(&link.reference, has_words)
            && stands_alone(md, start)
            && !links.iter().any(|link| link.contains(&start)))
        .then(|| (link.reference.into_static(), "".into()))
    };
    let mut in_item_link = false;
    let events = Parser::new_with_broken_link_callback(md, Options::empty(), Some(to_item))
        .filter_map(|event| match event {
            Event::Start(Tag::Link {
                link_type,
                ref dest_url,
                ..
            }) => {
                in_item_link = link_type != LinkType::Email && names_an_item(dest_url, true);
                (!in_item_link).then_some(event)
            }
            Event::End(TagEnd::Link) if std::mem::take(&mut in_item_link) => None,
            Event::Code(text) if in_item_link => {
                Some(Event::Code(split_kind(&text).1.to_string().into()))
            }
            Event::Text(text) if in_item_link => {
                Some(Event::Text(split_kind(&text).1.to_string().into()))
            }
            _ => Some(event),
        });
    let mut out = String::new();
    html::push_html(&mut out, events);
    out
}

/// Whether the bracket at `start` opens a link, not an index (`grid[i]`), a
/// macro's list, a slice, an attribute, or an image.
fn stands_alone(md: &str, start: usize) -> bool {
    let before = md[..start].trim_end_matches(['_', '`']);
    let is_code = md[start..].starts_with("[`");
    !md[start..].starts_with('!')
        && !before.ends_with(|c: char| c.is_ascii_alphanumeric() || ")]!#".contains(c))
        && (is_code || !before.ends_with('&'))
}

/// Whether `target` is a Rust item as rustdoc writes one. Something has to
/// mark it as Rust: backticks, a `::`, or a kind (`struct@Brand`), or, for a
/// link that `has_words` of its own, a call's or a type's form (`drawn()`,
/// `Vec<T>`, `Brand`). `[the guide](guide)` may be a page.
fn names_an_item(target: &str, has_words: bool) -> bool {
    let code = target
        .strip_prefix('`')
        .and_then(|target| target.strip_suffix('`'));
    let (kind, written) = split_kind(without_fragment(code.unwrap_or(target)));
    let path = ["!()", "!{}", "()", "!"]
        .into_iter()
        .find_map(|call| written.strip_suffix(call))
        .unwrap_or(written);
    without_generics(path).is_some_and(|path| {
        let marked = code.is_some() || kind.is_some() || path.contains("::");
        (marked || has_words && (path != written || is_a_type_name(&path)))
            && path.split("::").all(is_a_name)
    })
}

/// Whether `name` is cased as a type's is, and not as `LICENSE` is.
fn is_a_type_name(name: &str) -> bool {
    name.starts_with(char::is_uppercase) && name.contains(char::is_lowercase)
}

/// `target` up to its `#`, which names a part of the item's page.
fn without_fragment(target: &str) -> &str {
    target.split_once('#').map_or(target, |(item, _)| item)
}

/// `path` with each `<..>` or `::<..>` taken out, or `None` where they do
/// not pair up or a name runs on after one.
fn without_generics(path: &str) -> Option<String> {
    let mut plain = String::new();
    let mut depth = 0_usize;
    for c in path.chars() {
        match c {
            '<' => depth += 1,
            '>' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    plain.push('>');
                }
            }
            _ if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    let plain = plain.replace("::>", ">").replace(">::", "::");
    let plain = plain.strip_suffix('>').unwrap_or(&plain);
    (depth == 0 && !plain.contains('>')).then(|| plain.to_string())
}

/// The kinds rustdoc takes before an `@`, to tell items of one name apart.
const KINDS: [&str; 21] = [
    "struct",
    "enum",
    "trait",
    "union",
    "mod",
    "module",
    "const",
    "constant",
    "fn",
    "function",
    "field",
    "variant",
    "method",
    "derive",
    "type",
    "value",
    "macro",
    "tyalias",
    "typealias",
    "prim",
    "primitive",
];

/// `text` as its kind, if it has one, and the path after it.
fn split_kind(text: &str) -> (Option<&str>, &str) {
    match text.split_once('@') {
        Some((kind, path)) if KINDS.contains(&kind) => (Some(kind), path),
        _ => (None, text),
    }
}

/// Whether `text` could be a Rust identifier.
fn is_a_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && text.chars().all(|c| c.is_alphanumeric() || c == '_')
}

// `#[prop(into)]` needs an owned `String` (so callers can pass `&str`/`String`);
// we only borrow it to render, hence the allow.
#[allow(clippy::needless_pass_by_value)]
#[component]
pub fn Markdown(#[prop(into)] text: String) -> impl IntoView {
    view! { <div class="theoria-md" inner_html=to_html(&text)></div> }
}
