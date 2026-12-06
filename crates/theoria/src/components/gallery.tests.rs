//! leptotes component tests for `Gallery`.

use std::collections::BTreeSet;

use leptos::prelude::*;
use leptotes::Dom;

use super::Gallery;
use super::gallery::{
    Drag, GALLERY_CSS, Opening, PANEL, SIDEBAR, Step, gallery_opened_at, opening, starts_a_drag,
    story_href, story_in, with_story,
};
use super::story_nav_tests::badges;
use crate::{Arg, Stories, Story};

fn alpha_beta() -> Vec<Story> {
    vec![
        Story::new("Alpha", || view! { <p>"alpha-body"</p> }),
        Story::new("Beta", || view! { <p>"beta-body"</p> }),
    ]
}

fn gallery_of(stories: Vec<Story>) -> Dom {
    leptotes::dom(move || view! { <Gallery stories=stories /> })
}

#[test]
fn stories_gallery_is_the_gallery_over_its_stories() {
    let stories: Stories = alpha_beta().into();
    assert_eq!(
        leptotes::render(move || stories.gallery()),
        gallery_of(alpha_beta()).to_string()
    );
}

#[test]
fn the_gallery_carries_its_own_stylesheet() {
    let dom = gallery_of(alpha_beta());
    // A Windows checkout gives the stylesheet CR LFs, which an HTML parser
    // reads as LFs.
    assert_eq!(
        dom.find("style").text_content(),
        GALLERY_CSS.replace("\r\n", "\n"),
        "{dom}"
    );
}

/// A struct arg for [`every_control`], drawn as a group of its fields.
#[derive(Clone, Debug, Default, crate::StoryArg)]
#[story_arg(seed = Pair::default())]
struct Pair {
    /// A field with a description.
    left: &'static str,
    #[story_arg(color)]
    ink: &'static str,
}

/// A story with every kind of control.
///
/// - and a list in its description
#[crate::story(
    name = "Group/Every control",
    radius = crate::Bounded::new(0.5).min(0.0).max(1.0),
    ink = "#000",
    build = crate::Choice::new(["a", "b"]),
    pair = Pair::default(),
    extra = Some(Pair::default()),
)]
fn every_control(
    on: bool,
    count: f64,
    label: String,
    radius: crate::Bounded,
    ink: crate::Color,
    build: crate::Choice<&'static str>,
    pair: Pair,
    extra: Option<Pair>,
) -> impl IntoView {
    let shown = format!("{on} {count} {label} {radius:?} {ink:?} {build:?} {pair:?} {extra:?}");
    view! { <p>{shown}</p> }
}

/// Whether the gallery's stylesheet has a selector naming `class`.
fn has_rule(class: &str) -> bool {
    let selector = format!(".{class}");
    GALLERY_CSS.match_indices(&selector).any(|(at, _)| {
        !GALLERY_CSS[at + selector.len()..]
            .starts_with(|c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    })
}

/// Classes the gallery draws for tests and sites to select by, not to style.
const HOOKS: [&str; 1] = ["theoria-group"];

#[test]
fn every_class_the_gallery_draws_has_a_rule() {
    let dom = leptotes::dom(|| gallery_opened_at(vec![every_control()], Opening::Story(0)));
    let unstyled: BTreeSet<&str> = dom
        .attrs("[class]", "class")
        .into_iter()
        .flatten()
        .flat_map(str::split_ascii_whitespace)
        .filter(|class| !has_rule(class) && !HOOKS.contains(class))
        .collect();
    assert_eq!(unstyled, BTreeSet::new(), "{dom}");
}

fn first() -> impl Iterator<Item = Story> {
    alpha_beta().into_iter().take(1)
}

fn second() -> impl Iterator<Item = Story> {
    alpha_beta().into_iter().skip(1)
}

#[test]
fn stories_collect_in_order() {
    let stories: Stories = alpha_beta().into_iter().collect();
    assert_eq!(
        leptotes::render(move || stories.gallery()),
        gallery_of(alpha_beta()).to_string()
    );
}

#[test]
fn stories_extend_at_the_end() {
    let mut stories: Stories = first().collect();
    stories.extend(second());
    assert_eq!(
        leptotes::render(move || stories.gallery()),
        gallery_of(alpha_beta()).to_string()
    );
}

#[test]
fn stories_iterate_in_order() {
    let stories: Stories = alpha_beta().into();
    let names: Vec<_> = stories.into_iter().map(|s| s.name()).collect();
    assert_eq!(names, ["Alpha", "Beta"]);
}

#[test]
fn default_stories_are_empty() {
    assert_eq!(Stories::default().into_iter().count(), 0);
}

#[test]
fn the_sidebar_lists_every_story() {
    let dom = gallery_of(alpha_beta());
    assert_eq!(dom.texts(".theoria-nav a"), ["Alpha", "Beta"], "{dom}");
}

#[test]
fn the_first_story_is_on_the_stage_on_load() {
    let dom = gallery_of(alpha_beta());
    assert_eq!(dom.find(".theoria-stage").text(), "alpha-body", "{dom}");
}

fn gamma() -> Dom {
    leptotes::dom(move || {
        let stories = vec![Story::__from_macro(
            "Gamma",
            || view! { <p>"gamma-body"</p> }.into_any(),
            vec![Arg::new("flag", "bool", RwSignal::new(true))],
            "view! { <Gamma /> }",
            Some("A gamma story."),
        )];
        view! { <Gallery stories=stories /> }
    })
}

#[test]
fn a_story_with_args_is_drawn_on_the_stage() {
    let dom = gamma();
    assert_eq!(dom.find(".theoria-stage").text(), "gamma-body", "{dom}");
}

#[test]
fn the_panel_shows_the_storys_description() {
    let dom = gamma();
    assert_eq!(
        dom.find(".theoria-panel > .theoria-md").text(),
        "A gamma story.",
        "{dom}"
    );
}

#[test]
fn the_panel_shows_a_control_per_arg() {
    let dom = gamma();
    assert_eq!(
        dom.texts(".theoria-panel .theoria-controls .control-name"),
        ["flag"],
        "{dom}"
    );
}

#[test]
fn the_panel_shows_the_storys_code() {
    let dom = gamma();
    assert_eq!(
        dom.find(".theoria-panel .theoria-code code").text(),
        "view! { <Gamma /> }",
        "{dom}"
    );
}

#[test]
fn only_stories_with_a_description_get_a_nav_docs_badge() {
    let dom = gallery_of(vec![
        Story::new("Alpha", || view! { <p>"alpha-body"</p> }),
        Story::new("Beta", || view! { <p>"beta-body"</p> }).with_description("A beta story."),
    ]);
    assert_eq!(badges(&dom), [0, 1], "{dom}");
}

fn described() -> Vec<Story> {
    first()
        .map(|story| story.with_description("Why it is **here**."))
        .collect()
}

#[test]
fn a_story_built_by_hand_shows_its_description_as_markdown() {
    let dom = gallery_of(described());
    assert_eq!(
        dom.find(".theoria-panel > .theoria-md strong").text(),
        "here",
        "{dom}"
    );
}

#[test]
fn a_story_built_by_hand_with_a_description_gets_the_nav_docs_badge() {
    let dom = gallery_of(described());
    assert_eq!(badges(&dom), [1], "{dom}");
}

#[test]
fn a_storys_href_reads_back_as_its_name() {
    for name in [
        "Version bar/Playground",
        "Knobs · demo",
        "a&b=c",
        "1+1",
        "100%",
        "#top",
        "a%2Fb",
    ] {
        assert_eq!(
            story_in(&story_href(name)).as_deref(),
            Some(name),
            "through {:?}",
            story_href(name)
        );
    }
}

#[test]
fn a_query_without_story_names_none() {
    assert_eq!((story_in(""), story_in("?other=Alpha")), (None, None));
}

#[test]
fn an_empty_story_names_none() {
    assert_eq!(story_in("?story="), None);
}

#[test]
fn with_story_replaces_the_story_and_keeps_the_rest() {
    assert_eq!(
        with_story("?theme=dark&story=Alpha&zoom=2", "Beta"),
        "?theme=dark&zoom=2&story=Beta"
    );
}

#[test]
fn with_story_adds_the_story_after_the_rest() {
    assert_eq!(with_story("?theme=dark", "Beta"), "?theme=dark&story=Beta");
}

#[test]
fn a_slash_written_as_2f_reads_as_a_slash() {
    assert_eq!(
        story_in("?story=Version+bar%2FPlayground").as_deref(),
        Some("Version bar/Playground")
    );
}

#[test]
fn story_is_read_beside_other_parameters() {
    assert_eq!(story_in("?other=1&story=Alpha").as_deref(), Some("Alpha"));
}

const NAMES: [&str; 2] = ["Alpha", "Beta"];

#[test]
fn a_url_naming_a_story_opens_it_over_the_stored_one() {
    assert_eq!(
        opening(&NAMES, Some("Beta"), Some("Alpha")),
        Opening::Story(1)
    );
}

#[test]
fn a_url_naming_no_story_opens_none_and_names_what_it_asked_for() {
    assert_eq!(
        opening(&NAMES, Some("Gamma"), Some("Alpha")),
        Opening::NoSuchStory("Gamma".into())
    );
}

#[test]
fn a_bare_url_opens_the_stored_story() {
    assert_eq!(opening(&NAMES, None, Some("Beta")), Opening::Story(1));
}

#[test]
fn a_bare_url_opens_the_first_story_when_the_stored_one_is_gone() {
    assert_eq!(opening(&NAMES, None, Some("Gamma")), Opening::Story(0));
}

#[test]
fn a_bare_url_opens_the_first_story_when_nothing_is_stored() {
    assert_eq!(opening(&NAMES, None, None), Opening::Story(0));
}

fn opened_at(opened: Opening) -> Dom {
    leptotes::dom(move || gallery_opened_at(alpha_beta(), opened))
}

#[test]
fn a_gallery_opened_at_a_story_shows_it() {
    let dom = opened_at(Opening::Story(1));
    assert_eq!(dom.find(".theoria-stage").text(), "beta-body", "{dom}");
}

#[test]
fn a_gallery_opened_at_no_such_story_names_it_on_the_stage() {
    let dom = opened_at(Opening::NoSuchStory("Gamma".into()));
    assert_eq!(
        dom.find(".theoria-stage > .theoria-missing").text(),
        r#"No story named "Gamma""#,
        "{dom}"
    );
}

#[test]
fn a_gallery_opened_at_no_such_story_marks_no_story_current() {
    let dom = opened_at(Opening::NoSuchStory("Gamma".into()));
    assert_eq!(dom.count("[aria-current]"), 0, "{dom}");
}

#[test]
fn a_gallery_opened_at_no_such_story_shows_no_panel() {
    let dom = opened_at(Opening::NoSuchStory("Gamma".into()));
    assert_eq!(dom.count(".theoria-panel"), 0, "{dom}");
}

#[test]
fn the_panel_can_take_all_of_the_stage_but_200px() {
    assert_eq!(PANEL.most_beside(280, 714), 794);
}

#[test]
fn a_stage_already_under_200px_leaves_the_panel_its_least() {
    assert_eq!(PANEL.most_beside(220, 150), 220);
}

#[test]
fn the_sidebar_can_take_all_of_the_stage_but_200px() {
    assert_eq!(SIDEBAR.most_beside(210, 714), 724);
}

#[test]
fn a_stage_already_under_200px_leaves_the_sidebar_its_least() {
    assert_eq!(SIDEBAR.most_beside(160, 150), 160);
}

const MOST: i32 = 794;

#[test]
fn a_width_within_the_bounds_is_kept() {
    assert_eq!(PANEL.clamp(400, MOST), 400);
}

#[test]
fn a_width_under_the_least_is_the_least() {
    assert_eq!(PANEL.clamp(219, MOST), 220);
}

#[test]
fn a_width_over_the_most_is_the_most() {
    assert_eq!(PANEL.clamp(795, MOST), 794);
}

#[test]
fn a_width_under_the_sidebars_least_is_its_least() {
    assert_eq!(SIDEBAR.clamp(159, MOST), 160);
}

/// A drag by pointer 1 that began at x = 1000 with the panel 300px wide.
const DRAG: Drag = Drag {
    column: PANEL,
    pointer: 1,
    from: 1000,
    start: 300,
    most: MOST,
};

#[test]
fn dragging_left_widens_the_panel_as_far() {
    assert_eq!(DRAG.width_at(1, 900), Some(400));
}

#[test]
fn dragging_right_narrows_the_panel_as_far() {
    assert_eq!(DRAG.width_at(1, 1040), Some(260));
}

#[test]
fn a_drag_stops_at_the_most() {
    assert_eq!(DRAG.width_at(1, 0), Some(794));
}

#[test]
fn a_drag_stops_at_the_least() {
    assert_eq!(DRAG.width_at(1, 2000), Some(220));
}

#[test]
fn another_pointer_moves_nothing_in_a_drag() {
    assert_eq!(DRAG.width_at(2, 900), None);
}

/// A drag by pointer 1 that began at x = 220 with the sidebar 210px wide.
const SIDEBAR_DRAG: Drag = Drag {
    column: SIDEBAR,
    pointer: 1,
    from: 220,
    start: 210,
    most: MOST,
};

#[test]
fn dragging_right_widens_the_sidebar_as_far() {
    assert_eq!(SIDEBAR_DRAG.width_at(1, 320), Some(310));
}

#[test]
fn dragging_left_narrows_the_sidebar_as_far() {
    assert_eq!(SIDEBAR_DRAG.width_at(1, 190), Some(180));
}

#[test]
fn a_drag_stops_at_the_sidebars_least() {
    assert_eq!(SIDEBAR_DRAG.width_at(1, 0), Some(160));
}

#[test]
fn the_main_button_of_the_primary_pointer_starts_a_drag() {
    assert!(starts_a_drag(0, true));
}

#[test]
fn another_button_starts_no_drag() {
    for button in [1, 2] {
        assert!(!starts_a_drag(button, true), "button {button}");
    }
}

#[test]
fn a_pointer_that_is_not_primary_starts_no_drag() {
    assert!(!starts_a_drag(0, false));
}

#[test]
fn arrow_left_widens_the_panel() {
    assert_eq!(PANEL.step_for("ArrowLeft"), Some(Step::Wider));
}

#[test]
fn arrow_right_narrows_the_panel() {
    assert_eq!(PANEL.step_for("ArrowRight"), Some(Step::Narrower));
}

#[test]
fn arrow_right_widens_the_sidebar() {
    assert_eq!(SIDEBAR.step_for("ArrowRight"), Some(Step::Wider));
}

#[test]
fn arrow_left_narrows_the_sidebar() {
    assert_eq!(SIDEBAR.step_for("ArrowLeft"), Some(Step::Narrower));
}

#[test]
fn other_keys_leave_either_divider() {
    for column in [PANEL, SIDEBAR] {
        for key in ["ArrowUp", "ArrowDown", "Enter", "l"] {
            assert_eq!(column.step_for(key), None, "{key} on {column:?}");
        }
    }
}

#[test]
fn a_wider_step_adds_16px() {
    assert_eq!(PANEL.stepped(300, Step::Wider, MOST), 316);
}

#[test]
fn a_narrower_step_takes_16px() {
    assert_eq!(PANEL.stepped(300, Step::Narrower, MOST), 284);
}

#[test]
fn a_wider_step_stops_at_the_most() {
    assert_eq!(PANEL.stepped(790, Step::Wider, MOST), 794);
}

#[test]
fn a_narrower_step_stops_at_the_least() {
    assert_eq!(PANEL.stepped(230, Step::Narrower, MOST), 220);
}

#[test]
fn a_narrower_step_stops_at_the_sidebars_least() {
    assert_eq!(SIDEBAR.stepped(170, Step::Narrower, MOST), 160);
}

#[test]
fn nothing_stored_is_the_default_width() {
    assert_eq!(PANEL.stored_width(None), 280);
}

#[test]
fn a_stored_width_is_read_back() {
    assert_eq!(PANEL.stored_width(Some("350")), 350);
}

#[test]
fn a_stored_width_under_the_least_is_the_least() {
    assert_eq!(PANEL.stored_width(Some("100")), 220);
}

#[test]
fn nothing_stored_is_the_sidebars_default_width() {
    assert_eq!(SIDEBAR.stored_width(None), 210);
}

#[test]
fn a_stored_width_under_the_sidebars_least_is_its_least() {
    assert_eq!(SIDEBAR.stored_width(Some("100")), 160);
}

#[test]
fn a_stored_value_that_is_no_width_is_the_default() {
    for stored in ["", "wide", "350px", "350.5"] {
        assert_eq!(PANEL.stored_width(Some(stored)), 280, "{stored:?}");
    }
}

/// The value of `property` in an element's `style`, as Leptos writes it
/// (`name: value;` for each declaration).
fn style<'a>(dom: &'a Dom, selector: &str, property: &str) -> Option<&'a str> {
    dom.find(selector)
        .attr("style")?
        .split(';')
        .filter_map(|declaration| declaration.split_once(':'))
        .find(|(name, _)| name.trim() == property)
        .map(|(_, value)| value.trim())
}

/// The divider before the panel.
const PANEL_DIVIDER: &str = ".theoria-stage + .theoria-divider";
/// The divider after the sidebar.
const SIDEBAR_DIVIDER: &str = ".theoria-nav + .theoria-divider";

#[test]
fn the_divider_sits_between_the_stage_and_the_panel() {
    let dom = gallery_of(alpha_beta());
    assert_eq!(
        dom.count(".theoria > .theoria-stage + .theoria-divider + .theoria-panel"),
        1,
        "{dom}"
    );
}

#[test]
fn a_divider_sits_between_the_sidebar_and_the_stage() {
    let dom = gallery_of(alpha_beta());
    assert_eq!(
        dom.count(".theoria > .theoria-nav + .theoria-divider + .theoria-stage"),
        1,
        "{dom}"
    );
}

#[test]
fn each_divider_is_a_separator() {
    let dom = gallery_of(alpha_beta());
    for divider in [SIDEBAR_DIVIDER, PANEL_DIVIDER] {
        assert_eq!(
            dom.find(divider).attr("role"),
            Some("separator"),
            "{divider} in {dom}"
        );
    }
}

#[test]
fn each_divider_takes_the_focus_in_page_order() {
    let dom = gallery_of(alpha_beta());
    for divider in [SIDEBAR_DIVIDER, PANEL_DIVIDER] {
        assert_eq!(
            dom.find(divider).attr("tabindex"),
            Some("0"),
            "{divider} in {dom}"
        );
    }
}

#[test]
fn each_divider_stands_upright() {
    let dom = gallery_of(alpha_beta());
    for divider in [SIDEBAR_DIVIDER, PANEL_DIVIDER] {
        assert_eq!(
            dom.find(divider).attr("aria-orientation"),
            Some("vertical"),
            "{divider} in {dom}"
        );
    }
}

#[test]
fn the_divider_is_named_for_the_panels_width() {
    let dom = gallery_of(alpha_beta());
    assert_eq!(
        dom.find(PANEL_DIVIDER).attr("aria-label"),
        Some("Panel width"),
        "{dom}"
    );
}

#[test]
fn the_sidebars_divider_is_named_for_its_width() {
    let dom = gallery_of(alpha_beta());
    assert_eq!(
        dom.find(SIDEBAR_DIVIDER).attr("aria-label"),
        Some("Sidebar width"),
        "{dom}"
    );
}

#[test]
fn the_divider_reads_the_panels_default_width() {
    let dom = gallery_of(alpha_beta());
    assert_eq!(
        dom.find(PANEL_DIVIDER).attr("aria-valuenow"),
        Some("280"),
        "{dom}"
    );
}

#[test]
fn the_sidebars_divider_reads_its_default_width() {
    let dom = gallery_of(alpha_beta());
    assert_eq!(
        dom.find(SIDEBAR_DIVIDER).attr("aria-valuenow"),
        Some("210"),
        "{dom}"
    );
}

#[test]
fn the_divider_reads_the_panels_least() {
    let dom = gallery_of(alpha_beta());
    assert_eq!(
        dom.find(PANEL_DIVIDER).attr("aria-valuemin"),
        Some("220"),
        "{dom}"
    );
}

#[test]
fn the_sidebars_divider_reads_its_least() {
    let dom = gallery_of(alpha_beta());
    assert_eq!(
        dom.find(SIDEBAR_DIVIDER).attr("aria-valuemin"),
        Some("160"),
        "{dom}"
    );
}

#[test]
fn each_divider_reads_a_width_within_its_range_before_it_is_measured() {
    let dom = gallery_of(alpha_beta());
    for selector in [SIDEBAR_DIVIDER, PANEL_DIVIDER] {
        let divider = dom.find(selector);
        let value = |attr| -> i32 {
            divider
                .attr(attr)
                .and_then(|value| value.parse().ok())
                .unwrap_or_else(|| panic!("{attr} of {selector} is no number in {dom}"))
        };
        let (least, now, most) = (
            value("aria-valuemin"),
            value("aria-valuenow"),
            value("aria-valuemax"),
        );
        assert!(
            least <= now && now <= most,
            "{selector}: {least} <= {now} <= {most}"
        );
    }
}

#[test]
fn the_panel_starts_at_its_default_width() {
    let dom = gallery_of(alpha_beta());
    assert_eq!(
        style(&dom, ".theoria-panel", "flex-basis"),
        Some("280px"),
        "{dom}"
    );
}

#[test]
fn the_panel_shrinks_no_narrower_than_its_least() {
    let dom = gallery_of(alpha_beta());
    assert_eq!(
        style(&dom, ".theoria-panel", "min-width"),
        Some("220px"),
        "{dom}"
    );
}

#[test]
fn the_sidebar_starts_at_its_default_width() {
    let dom = gallery_of(alpha_beta());
    assert_eq!(
        style(&dom, ".theoria-nav", "flex-basis"),
        Some("210px"),
        "{dom}"
    );
}

#[test]
fn the_sidebar_shrinks_no_narrower_than_its_least() {
    let dom = gallery_of(alpha_beta());
    assert_eq!(
        style(&dom, ".theoria-nav", "min-width"),
        Some("160px"),
        "{dom}"
    );
}

#[test]
fn the_stage_shrinks_no_narrower_than_200px() {
    let dom = gallery_of(alpha_beta());
    assert_eq!(
        style(&dom, ".theoria-stage", "min-width"),
        Some("200px"),
        "{dom}"
    );
}

#[test]
fn a_gallery_opened_at_no_such_story_shows_no_panels_divider() {
    let dom = opened_at(Opening::NoSuchStory("Gamma".into()));
    assert_eq!(dom.count(PANEL_DIVIDER), 0, "{dom}");
}

#[test]
fn a_gallery_opened_at_no_such_story_keeps_the_sidebars_divider() {
    let dom = opened_at(Opening::NoSuchStory("Gamma".into()));
    assert_eq!(dom.count(SIDEBAR_DIVIDER), 1, "{dom}");
}
