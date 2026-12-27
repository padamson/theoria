//! The gallery: a [`StoryNav`](super::StoryNav) sidebar plus the selected
//! story's view on a stage, and its panel beside it, with a divider between
//! the stage and each of them that sets that column's width. The selected
//! story's name is in the URL (`?story=<name>`), and it and both widths are
//! in `localStorage`, so a link opens its story and a reload (Trunk's hot
//! reload during development) keeps the one on screen at the widths it had.

use leptos::html::{Div, Main};
use leptos::prelude::*;

use super::{Controls, Markdown, ShowCode, StoryNav};
use crate::Story;

/// The gallery's stylesheet.
pub(crate) const GALLERY_CSS: &str = include_str!("gallery.css");

/// `localStorage` key for the selected story name.
const SELECTED_KEY: &str = "theoria:selected-story";

/// The gallery over `stories`: the sidebar of story names on the left, the
/// stage in the middle, where the selected story is drawn, and the panel on
/// the right, with the story's description, controls, and source.
///
/// It draws its own styles. Their rules for the page are in the cascade
/// layer `theoria` (`@layer`: a named tier of CSS rules, where a page's
/// tiers rank in the order it first names them and a rule in none beats
/// them all, short of `!important`), which [`Stories::mount`](crate::Stories::mount) declares
/// ahead of the page's stylesheets, so that any rule of the site's for the
/// page wins, in a layer or not. A page that mounts the gallery another way
/// declares it there itself: `<style>@layer theoria;</style>`.
///
/// # Selectors for browser tests
///
/// A browser test of a built gallery can rely on these selectors. They stay
/// the same in every patch release of a minor version, so in all of 0.1.x.
/// Any other class or element in the gallery can change in any release.
///
/// | Selector | What it finds |
/// |---|---|
/// | `.theoria-nav` | The sidebar |
/// | `.theoria-nav a` | The link to each story, whose `href` is its URL (`?story=<name>`) |
/// | `.theoria-nav [aria-current=page]` | The link to the selected story |
/// | `.theoria-stage` | The stage, around what the story draws |
/// | `.theoria-controls` | The controls, in the panel of a story with args |
/// | `.theoria-controls [aria-label="<name>"]` | The control of the arg or field the panel shows as `<name>` |
/// | `.theoria-controls [role=group][aria-label="<name>"]` | The group of a struct, enum, or list arg, around its fields' controls |
///
/// A name can match more than one element, so name the element too. A slider
/// (`input[type=range]`) shares its name with its number box
/// (`input[type=number]`), a swatch (`input[type=color]`) with its text
/// (`input[type=text]`), and a group with an enum's menu (`select`) or an
/// `Option`'s switch (`input[type=checkbox]`). Fields of two groups can share
/// a name, so look for a field inside its group.
///
/// ```
/// use leptos::prelude::*;
/// use theoria::{Bounded, Gallery, StoryArg, story};
///
/// #[derive(Clone, Debug, StoryArg)]
/// struct Theme {
///     #[story_arg(color)]
///     ink: &'static str,
/// }
///
/// #[story(
///     name = "Cards/Card",
///     radius = Bounded::new(4.0).min(0.0).max(8.0),
///     theme = Theme { ink: "#123456" },
/// )]
/// fn card(radius: Bounded, theme: Theme) -> impl IntoView {
///     view! { <p>{format!("{} {}", radius.value(), theme.ink)}</p> }
/// }
///
/// let page = leptotes::dom(|| view! { <Gallery stories=vec![card()] /> });
///
/// assert_eq!(page.find(".theoria-nav a").attr("href"), Some("?story=Cards/Card"));
/// assert_eq!(page.find(".theoria-nav [aria-current=page]").text(), "Card");
/// assert_eq!(page.find(".theoria-stage").text(), "4 #123456");
/// assert_eq!(
///     page.attrs(r#".theoria-controls [aria-label="radius"]"#, "type"),
///     [Some("number"), Some("range")]
/// );
/// assert_eq!(
///     page.find(r#".theoria-controls [role=group][aria-label="theme"]"#)
///         .attrs(r#"[aria-label="ink"]"#, "type"),
///     [Some("color"), Some("text")]
/// );
/// ```
#[component]
pub fn Gallery(stories: Vec<Story>) -> impl IntoView {
    let names: Vec<&'static str> = stories.iter().map(|s| s.name).collect();
    let opened = opening(
        &names,
        story_in_url().as_deref(),
        load(SELECTED_KEY).as_deref(),
    );
    gallery_opened_at(stories, opened)
}

/// The gallery over `stories`, opened at `opened`.
pub(crate) fn gallery_opened_at(stories: Vec<Story>, opened: Opening) -> impl IntoView {
    let names: Vec<&'static str> = stories.iter().map(|s| s.name).collect();
    let has_docs: Vec<bool> = stories.iter().map(|s| s.description().is_some()).collect();

    let (initial, missing) = match opened {
        Opening::Story(index) => (Some(index), None),
        Opening::NoSuchStory(name) => (None, Some(name)),
    };
    let (selected, set_selected) = signal(initial);

    // Record the selection whenever it changes (no-op under ssr / in tests).
    let names_for_save = names.clone();
    Effect::new(move |_| {
        if let Some(name) = selected.get().and_then(|index| names_for_save.get(index)) {
            save(SELECTED_KEY, name);
            show_in_url(name);
        }
    });

    // Keep `stories` reachable from several reactive closures (stage, controls,
    // docs, show-code) — `StoredValue` is `Copy` and read-shared.
    let stories = StoredValue::new(stories);

    let stage = move || match selected.get() {
        Some(index) => stories.with_value(|s| s.get(index).map(Story::view)),
        None => missing.as_ref().map(|name| {
            view! { <p class="theoria-missing">{format!("No story named \"{name}\"")}</p> }
                .into_any()
        }),
    };
    let stage_ref = NodeRef::new();
    let sidebar_divider = Divider::new(SIDEBAR, stage_ref);
    let panel_divider = Divider::new(PANEL, stage_ref);
    // Each column's most depends on the stage's width, which a divider's
    // drag, a panel drawn for a story, and the other column all change.
    // Measure on the next frame, once the new widths are laid out, since an
    // Effect can run before the style it follows is written.
    Effect::new(move |_| {
        for divider in [sidebar_divider, panel_divider] {
            divider.drawn.track();
            divider.width.track();
        }
        request_animation_frame(move || {
            sidebar_divider.measure();
            panel_divider.measure();
        });
    });

    let panel = move || {
        stories.with_value(|s| {
            selected.get().and_then(|index| s.get(index)).map(|st| {
                let description = st.description();
                let args = st.args().to_vec();
                let source = st.source();
                view! {
                    {panel_divider.view()}
                    <aside
                        class="theoria-panel"
                        style:flex-basis=move || format!("{}px", panel_divider.width.get())
                        style:min-width=format!("{}px", PANEL.least)
                    >
                        {description.map(|d| view! { <Markdown text=d /> })}
                        <Controls args=args />
                        {source.map(|src| view! { <ShowCode source=src /> })}
                    </aside>
                }
            })
        })
    };

    view! {
        <style inner_html=GALLERY_CSS></style>
        <div class="theoria">
            <StoryNav
                names=names
                selected=selected
                set_selected=set_selected
                has_docs=has_docs
                style:flex-basis=move || format!("{}px", sidebar_divider.width.get())
                style:min-width=format!("{}px", SIDEBAR.least)
            />
            {sidebar_divider.view()}
            <main
                class="theoria-stage"
                node_ref=stage_ref
                style:min-width=format!("{STAGE_LEAST}px")
            >
                {stage}
            </main>
            {panel}
        </div>
    }
}

/// The divider beside a column: the column's width, the stage and the
/// divider as drawn, and the column's most as last measured.
#[derive(Clone, Copy)]
struct Divider {
    column: Column,
    width: RwSignal<i32>,
    stage: NodeRef<Main>,
    drawn: NodeRef<Div>,
    most: RwSignal<i32>,
}

impl Divider {
    /// The divider beside `column`, at the width `localStorage` holds for
    /// it, kept there as it changes.
    fn new(column: Column, stage: NodeRef<Main>) -> Self {
        let width = RwSignal::new(column.stored_width(load(column.key).as_deref()));
        Effect::new(move |_| save(column.key, &width.get().to_string()));
        Self {
            column,
            width,
            stage,
            drawn: NodeRef::new(),
            most: RwSignal::new(width.get_untracked()),
        }
    }

    /// The column's drawn width and its most beside the stage, also kept as
    /// the divider's most. `None` until the stage, the divider, and the
    /// column are drawn.
    fn measure(self) -> Option<(i32, i32)> {
        use leptos::wasm_bindgen::JsCast;
        let divider = self.drawn.get_untracked()?;
        let column = match self.column.side {
            Side::Left => divider.previous_element_sibling(),
            Side::Right => divider.next_element_sibling(),
        }?;
        let width = column
            .dyn_into::<leptos::web_sys::HtmlElement>()
            .ok()?
            .offset_width();
        let most = self
            .column
            .most_beside(width, self.stage.get_untracked()?.offset_width());
        self.most.set(most);
        Some((width, most))
    }

    /// The divider, the bar between the column and the stage, which sets
    /// the column's width by pointer or key.
    fn view(self) -> impl IntoView {
        let drag = StoredValue::new(None::<Drag>);
        let end = move |_| drag.set_value(None);
        view! {
            <div
                class="theoria-divider"
                node_ref=self.drawn
                role="separator"
                tabindex="0"
                aria-label=self.column.label
                aria-orientation="vertical"
                aria-valuenow=move || self.column.clamp(self.width.get(), self.most.get())
                aria-valuemin=self.column.least
                aria-valuemax=move || self.most.get()
                on:focus=move |_| {
                    self.measure();
                }
                on:pointerdown=move |ev| {
                    if starts_a_drag(ev.button(), ev.is_primary())
                        && let Some((start, most)) = self.measure()
                    {
                        ev.prevent_default();
                        capture(&ev);
                        drag.set_value(
                            Some(Drag {
                                column: self.column,
                                pointer: ev.pointer_id(),
                                from: ev.client_x(),
                                start,
                                most,
                            }),
                        );
                    }
                }
                on:pointermove=move |ev| {
                    if let Some(dragged) = drag
                        .get_value()
                        .and_then(|drag| drag.width_at(ev.pointer_id(), ev.client_x()))
                    {
                        self.width.set(dragged);
                    }
                }
                on:pointerup=end
                on:pointercancel=end
                on:lostpointercapture=end
                on:keydown=move |ev| {
                    if let Some(step) = self.column.step_for(&ev.key())
                        && let Some((now, most)) = self.measure()
                    {
                        ev.prevent_default();
                        self.width.set(self.column.stepped(now, step, most));
                    }
                }
                on:dblclick=move |_| self.width.set(self.column.default)
            ></div>
        }
    }
}

/// Sends the rest of a pointer's moves to the divider it pressed, wherever
/// the pointer goes.
fn capture(ev: &leptos::ev::PointerEvent) {
    let _ = event_target::<leptos::web_sys::Element>(ev).set_pointer_capture(ev.pointer_id());
}

/// A column beside the stage, which a divider between them resizes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Column {
    /// Its width, in pixels, until it is dragged.
    pub(crate) default: i32,
    /// The narrowest it goes.
    pub(crate) least: i32,
    /// Which side of the stage it is on.
    side: Side,
    /// Its divider's accessible name.
    label: &'static str,
    /// The `localStorage` key for its width.
    key: &'static str,
}

/// A side of the stage.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Left,
    Right,
}

/// The sidebar of story names, left of the stage.
pub(crate) const SIDEBAR: Column = Column {
    default: 210,
    least: 160,
    side: Side::Left,
    label: "Sidebar width",
    key: "theoria:sidebar-width",
};

/// The panel of the story's docs, controls, and source, right of the stage.
pub(crate) const PANEL: Column = Column {
    default: 280,
    least: 220,
    side: Side::Right,
    label: "Panel width",
    key: "theoria:panel-width",
};

/// The narrowest a divider leaves the stage.
pub(crate) const STAGE_LEAST: i32 = 200;
/// How far an arrow key moves a divider.
pub(crate) const STEP: i32 = 16;

impl Column {
    /// The widest the column goes with it and the stage drawn at these widths.
    pub(crate) fn most_beside(self, width: i32, stage: i32) -> i32 {
        (width + stage - STAGE_LEAST).max(self.least)
    }

    /// `width` kept between the column's least and `most`.
    pub(crate) fn clamp(self, width: i32, most: i32) -> i32 {
        width.clamp(self.least, most)
    }

    /// The step a key (`KeyboardEvent.key`) takes the column, if any: an
    /// arrow moves the divider its way, which widens the column on the
    /// other side of it.
    pub(crate) fn step_for(self, key: &str) -> Option<Step> {
        match (key, self.side) {
            ("ArrowLeft", Side::Right) | ("ArrowRight", Side::Left) => Some(Step::Wider),
            ("ArrowLeft", Side::Left) | ("ArrowRight", Side::Right) => Some(Step::Narrower),
            _ => None,
        }
    }

    /// The column's width a step from `width`.
    pub(crate) fn stepped(self, width: i32, step: Step, most: i32) -> i32 {
        let width = match step {
            Step::Wider => width + STEP,
            Step::Narrower => width - STEP,
        };
        self.clamp(width, most)
    }

    /// The column's width from what `localStorage` holds.
    pub(crate) fn stored_width(self, stored: Option<&str>) -> i32 {
        stored
            .and_then(|width| width.parse::<i32>().ok())
            .map_or(self.default, |width| width.max(self.least))
    }
}

/// Whether a press (`PointerEvent.button`, `isPrimary`) starts a drag of a
/// divider: the main button of the primary pointer, so a right-click, whose
/// menu can take the release, or a second finger does not.
pub(crate) fn starts_a_drag(button: i16, primary: bool) -> bool {
    button == 0 && primary
}

/// A drag of a divider: the column it resizes, the pointer that began it,
/// where it was then, and the column's width and most then.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Drag {
    pub(crate) column: Column,
    pub(crate) pointer: i32,
    pub(crate) from: i32,
    pub(crate) start: i32,
    pub(crate) most: i32,
}

impl Drag {
    /// The column's width with `pointer` at `x`, or `None` for a pointer
    /// other than the one that began the drag.
    pub(crate) fn width_at(self, pointer: i32, x: i32) -> Option<i32> {
        let moved = x - self.from;
        let width = match self.column.side {
            Side::Left => self.start + moved,
            Side::Right => self.start - moved,
        };
        (pointer == self.pointer).then(|| self.column.clamp(width, self.most))
    }
}

/// Which way a key moves a column's width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Step {
    Wider,
    Narrower,
}

/// Which story a gallery opens on load.
#[derive(Debug, PartialEq)]
pub(crate) enum Opening {
    Story(usize),
    NoSuchStory(String),
}

/// The story to open, from the name in the URL, else the stored name, else
/// the first story.
pub(crate) fn opening(names: &[&str], in_url: Option<&str>, stored: Option<&str>) -> Opening {
    let index = |wanted: &str| names.iter().position(|&name| name == wanted);
    match in_url {
        Some(wanted) => {
            index(wanted).map_or_else(|| Opening::NoSuchStory(wanted.into()), Opening::Story)
        }
        None => Opening::Story(stored.and_then(index).unwrap_or(0)),
    }
}

/// The query key that names a story.
const STORY: &str = "story";

/// The URL query that opens the story named `name`.
pub(crate) fn story_href(name: &str) -> String {
    with_story("", name)
}

/// The story named in a URL's query string (`location.search`), if any.
pub(crate) fn story_in(search: &str) -> Option<String> {
    form_urlencoded::parse(without_question_mark(search).as_bytes())
        .find(|(key, _)| key == STORY)
        .map(|(_, name)| name.into_owned())
        .filter(|name| !name.is_empty())
}

/// A URL's query string (`location.search`) with `story` set to `name`, after
/// every other parameter, form-encoded but for `/`, which stays as it is.
pub(crate) fn with_story(search: &str, name: &str) -> String {
    let mut query = form_urlencoded::Serializer::for_suffix(String::from("?"), 1);
    query.extend_pairs(
        form_urlencoded::parse(without_question_mark(search).as_bytes())
            .filter(|(key, _)| key != STORY),
    );
    query.append_pair(STORY, name);
    query.finish().replace("%2F", "/")
}

fn without_question_mark(search: &str) -> &str {
    search.strip_prefix('?').unwrap_or(search)
}

/// The story named in the page's URL.
fn story_in_url() -> Option<String> {
    story_in(&location()?.0)
}

/// The page's `location.search` and `location.hash`. `None` off the browser
/// (ssr/tests).
fn location() -> Option<(String, String)> {
    #[cfg(feature = "csr")]
    {
        let location = web_sys::window()?.location();
        Some((location.search().ok()?, location.hash().ok()?))
    }
    #[cfg(not(feature = "csr"))]
    {
        None
    }
}

/// Point the page's URL at the story named `name`.
fn show_in_url(name: &str) {
    let (search, hash) = location().unwrap_or_default();
    replace_url(&(with_story(&search, name) + &hash));
}

/// Replace the page's URL (no-op off the browser).
fn replace_url(url: &str) {
    #[cfg(feature = "csr")]
    {
        if let Some(history) = web_sys::window().and_then(|w| w.history().ok()) {
            let _ =
                history.replace_state_with_url(&leptos::wasm_bindgen::JsValue::NULL, "", Some(url));
        }
    }
    #[cfg(not(feature = "csr"))]
    {
        let _ = url;
    }
}

#[cfg(feature = "csr")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

/// What `localStorage` holds under `key`. `None` off the browser (ssr/tests).
fn load(key: &str) -> Option<String> {
    #[cfg(feature = "csr")]
    {
        storage()?.get_item(key).ok().flatten()
    }
    #[cfg(not(feature = "csr"))]
    {
        let _ = key;
        None
    }
}

/// Keep `value` in `localStorage` under `key` (no-op off the browser).
fn save(key: &str, value: &str) {
    #[cfg(feature = "csr")]
    {
        if let Some(s) = storage() {
            let _ = s.set_item(key, value);
        }
    }
    #[cfg(not(feature = "csr"))]
    {
        let _ = (key, value);
    }
}
