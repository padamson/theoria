use leptos::prelude::*;

use crate::{ArgControl, Choice, Stories, Story, StoryArg, Unchanged, story};

#[component]
fn Wrap(children: Children) -> impl IntoView {
    view! { <b>{children()}</b> }
}

#[story(name = "Words/Untracked", words = "Start")]
fn words_untracked(words: Signal<String>) -> impl IntoView {
    move || view! { <Wrap>{words.get()}</Wrap> }
}

#[story(name = "Words/Tracked", words = "Start")]
fn words_tracked(words: Signal<String>) -> impl IntoView {
    move || view! { <Wrap>{move || words.get()}</Wrap> }
}

#[story(name = "Words/Plain", words = "Start")]
fn words_plain(words: String) -> impl IntoView {
    view! { <Wrap>{words}</Wrap> }
}

#[story(name = "Three", first = "1", second = "2", third = "3")]
fn three(first: Signal<String>, second: Signal<String>, third: Signal<String>) -> impl IntoView {
    move || {
        view! {
            <Wrap>{first.get()}</Wrap>
            <Wrap>{move || second.get()}</Wrap>
            <Wrap>{third.get()}</Wrap>
        }
    }
}

#[story(name = "One size", size = Choice::new(["m"]))]
fn one_size(size: Signal<Choice<&'static str>>) -> impl IntoView {
    move || view! { <Wrap>{move || size.get().value()}</Wrap> }
}

#[story(name = "Clamped", columns = 3.0)]
fn clamped(columns: Signal<f64>) -> impl IntoView {
    view! { <p>{move || columns.get().clamp(1.0, 3.0)}</p> }
}

#[story(name = "Dependent", link = false, href = "/a")]
fn dependent(link: Signal<bool>, href: Signal<String>) -> impl IntoView {
    move || {
        if link.get() {
            view! { <a href=move || href.get()>"Go"</a> }.into_any()
        } else {
            view! { <button>"Go"</button> }.into_any()
        }
    }
}

#[story(name = "Property", on = false)]
fn property(on: Signal<bool>) -> impl IntoView {
    view! { <input type="checkbox" prop:checked=move || on.get() /> }
}

#[story(name = "Parsed", width = "12")]
fn parsed(width: Signal<String>) -> impl IntoView {
    view! { <p>{move || width.get().parse::<u32>().expect("a width")}</p> }
}

#[story(name = "Refused", size = "s")]
fn refused(size: Signal<String>) -> impl IntoView {
    view! {
        <p>
            {move || {
                assert!(size.get() == "s", "not a size");
                size.get()
            }}
        </p>
    }
}

#[derive(Clone, Debug, StoryArg)]
struct Corner {
    radius: f64,
}

#[derive(Clone, Debug, StoryArg)]
struct Theme {
    ink: String,
    corner: Corner,
}

fn theme_start() -> Theme {
    Theme {
        ink: "dark".to_owned(),
        corner: Corner { radius: 2.0 },
    }
}

#[story(name = "Theme/Untracked", theme = theme_start())]
fn theme_untracked(theme: Signal<Theme>) -> impl IntoView {
    move || view! { <Wrap>{theme.get().ink}</Wrap> }
}

#[story(name = "Theme/Tracked", theme = theme_start())]
fn theme_tracked(theme: Signal<Theme>) -> impl IntoView {
    view! { <Wrap>{move || theme.get().ink}</Wrap> }
}

#[story(name = "Theme/Parsed", theme = theme_start())]
fn theme_parsed(theme: Signal<Theme>) -> impl IntoView {
    view! {
        <p>
            {move || {
                let radius = theme.get().corner.radius;
                assert!(radius.total_cmp(&2.0).is_eq(), "a radius of 2");
                radius
            }}
        </p>
    }
}

#[derive(Clone, Debug, StoryArg)]
#[story_arg(seed = Glow { depth: 1.0 })]
struct Glow {
    depth: f64,
}

#[story(name = "Glow/Untracked", glow = Some(Glow { depth: 2.0 }))]
fn glow_untracked(glow: Signal<Option<Glow>>) -> impl IntoView {
    move || view! { <Wrap>{glow.get().map(|glow| glow.depth)}</Wrap> }
}

#[story(name = "Glow/Off", glow = None)]
fn glow_off(glow: Signal<Option<Glow>>) -> impl IntoView {
    view! { <Wrap>{move || glow.get().map(|glow| glow.depth)}</Wrap> }
}

#[derive(Clone, Debug, StoryArg)]
#[story_arg(seed = Halo { glow: None })]
struct Halo {
    glow: Option<Glow>,
}

#[story(name = "Halo/Off", halo = None)]
fn halo_off(halo: Signal<Option<Halo>>) -> impl IntoView {
    view! { <Wrap>{move || halo.get().and_then(|halo| halo.glow).map(|glow| glow.depth)}</Wrap> }
}

#[story(name = "Broken", words = "Start")]
fn broken(words: Signal<String>) -> impl IntoView {
    view! {
        <p>
            {move || {
                assert!(words.get() != "Start", "not at its start");
                words.get()
            }}
        </p>
    }
}

#[derive(Clone, Debug, StoryArg)]
#[story_arg(seed = Tab { label: "New" })]
struct Tab {
    label: &'static str,
}

#[story(name = "Tabs/Untracked", tabs = vec![Tab { label: "One" }])]
fn tabs_untracked(tabs: Signal<Vec<Tab>>) -> impl IntoView {
    move || view! { <Wrap>{tabs.get().len()}</Wrap> }
}

#[story(name = "Tabs/Tracked", tabs = vec![Tab { label: "One" }])]
fn tabs_tracked(tabs: Signal<Vec<Tab>>) -> impl IntoView {
    view! { <Wrap>{move || tabs.get().len()}</Wrap> }
}

#[derive(Clone, Debug, StoryArg)]
struct Bar {
    tabs: Vec<Tab>,
}

#[story(name = "Bar", bar = Bar { tabs: vec![Tab { label: "One" }] })]
fn bar(bar: Signal<Bar>) -> impl IntoView {
    move || view! { <Wrap>{bar.get().tabs.len()}</Wrap> }
}

#[story(name = "Tabs/Empty", tabs = vec![])]
fn tabs_empty(tabs: Signal<Vec<Tab>>) -> impl IntoView {
    move || view! { <Wrap>{tabs.get().len()}</Wrap> }
}

fn sweep(stories: Vec<Story>) -> Vec<Unchanged> {
    Stories::from(stories).sweep_controls()
}

fn unchanged(story: &'static str, path: &str) -> Unchanged {
    Unchanged {
        story,
        path: path.to_owned(),
    }
}

fn list(story: &Story) -> crate::ListControl {
    let ArgControl::List(tabs) = story.arg("tabs").expect("no arg named `tabs`").control() else {
        panic!("`tabs` did not get the list control");
    };
    tabs
}

#[test]
fn a_text_read_in_a_components_children_is_unchanged() {
    assert_eq!(
        sweep(vec![words_untracked()]),
        [unchanged("Words/Untracked", "words")]
    );
}

#[test]
fn a_text_read_in_its_own_closure_redraws() {
    assert_eq!(sweep(vec![words_tracked()]), []);
}

#[test]
fn a_plain_value_arg_redraws() {
    assert_eq!(sweep(vec![words_plain()]), []);
}

#[test]
fn a_control_with_no_other_value_is_not_listed() {
    assert_eq!(sweep(vec![one_size()]), []);
}

#[test]
fn every_unchanged_control_of_every_story_is_listed_in_order() {
    assert_eq!(
        sweep(vec![three(), words_tracked(), words_untracked()]),
        [
            unchanged("Three", "first"),
            unchanged("Three", "third"),
            unchanged("Words/Untracked", "words")
        ]
    );
}

#[test]
fn a_tracked_read_that_draws_the_same_html_redraws() {
    assert_eq!(sweep(vec![clamped()]), []);
}

#[test]
fn a_control_read_only_while_another_is_edited_redraws() {
    assert_eq!(sweep(vec![dependent()]), []);
}

#[test]
fn a_control_drawn_only_as_a_property_is_listed() {
    assert_eq!(sweep(vec![property()]), [unchanged("Property", "on")]);
}

#[test]
#[should_panic(
    expected = "the control sweep set `width` of \"Parsed\" to another value, and the story panicked: a width"
)]
fn a_story_that_panics_on_an_edit_is_named_with_the_arg_and_its_message() {
    let _ = sweep(vec![parsed()]);
}

#[test]
#[should_panic(expected = "and the story panicked: not a size")]
fn a_story_that_panics_with_a_literal_gives_its_message() {
    let _ = sweep(vec![refused()]);
}

#[test]
fn every_arg_is_back_at_its_default_after_a_retry() {
    let story = dependent();
    let ArgControl::Bool(link) = story.arg("link").expect("no arg named `link`").control() else {
        panic!("`link` did not get the checkbox control");
    };

    let _ = sweep(vec![story]);

    assert!(!link.get_untracked());
}

#[test]
fn each_arg_is_back_at_its_default_after_the_sweep() {
    let story = words_tracked();
    let ArgControl::Text(words) = story.arg("words").expect("no arg named `words`").control()
    else {
        panic!("`words` did not get the text control");
    };

    let _ = sweep(vec![story]);

    assert_eq!(words.get_untracked(), "Start");
}

#[test]
fn each_field_of_a_group_is_listed_by_its_path() {
    assert_eq!(
        sweep(vec![theme_untracked()]),
        [
            unchanged("Theme/Untracked", "theme.ink"),
            unchanged("Theme/Untracked", "theme.corner.radius")
        ]
    );
}

#[test]
fn a_group_read_in_its_own_closure_redraws() {
    assert_eq!(sweep(vec![theme_tracked()]), []);
}

#[test]
#[should_panic(expected = "the control sweep set `theme.corner.radius` of \"Theme/Parsed\"")]
fn a_story_that_panics_on_a_fields_edit_is_named_with_its_path() {
    let _ = sweep(vec![theme_parsed()]);
}

#[test]
fn a_switch_and_its_fields_are_listed() {
    assert_eq!(
        sweep(vec![glow_untracked()]),
        [
            unchanged("Glow/Untracked", "glow"),
            unchanged("Glow/Untracked", "glow.depth")
        ]
    );
}

#[test]
fn a_field_behind_a_switch_that_starts_off_redraws() {
    assert_eq!(sweep(vec![glow_off()]), []);
}

#[test]
fn a_field_behind_two_switches_that_start_off_redraws() {
    assert_eq!(sweep(vec![halo_off()]), []);
}

#[test]
#[should_panic(
    expected = "the control sweep drew \"Broken\" with every control at its start, and the story panicked: not at its start"
)]
fn a_story_that_panics_at_its_start_is_named_without_an_edit() {
    let _ = sweep(vec![broken()]);
}

#[test]
fn a_list_and_its_items_fields_are_listed() {
    assert_eq!(
        sweep(vec![tabs_untracked()]),
        [
            unchanged("Tabs/Untracked", "tabs"),
            unchanged("Tabs/Untracked", "tabs[0].label")
        ]
    );
}

#[test]
fn a_list_read_in_its_own_closure_redraws() {
    assert_eq!(sweep(vec![tabs_tracked()]), []);
}

#[test]
fn a_list_in_a_group_and_its_items_fields_are_listed_by_their_paths() {
    assert_eq!(
        sweep(vec![bar()]),
        [
            unchanged("Bar", "bar.tabs"),
            unchanged("Bar", "bar.tabs[0].label")
        ]
    );
}

#[test]
fn an_empty_list_is_listed_by_its_name() {
    assert_eq!(sweep(vec![tabs_empty()]), [unchanged("Tabs/Empty", "tabs")]);
}

#[test]
fn a_switch_is_back_at_its_default_after_the_sweep() {
    let story = glow_untracked();
    let on = story
        .arg("glow")
        .expect("no arg named `glow`")
        .switch()
        .expect("`glow` has no switch");

    let _ = sweep(vec![story]);

    assert!(on.get_untracked());
}

#[test]
fn the_item_the_sweep_adds_is_taken_out() {
    let story = tabs_untracked();
    let tabs = list(&story);

    let _ = sweep(vec![story]);

    assert_eq!(tabs.items().len(), 1);
}

#[test]
fn a_field_of_a_group_is_back_at_its_default_after_the_sweep() {
    let story = theme_tracked();
    let ArgControl::Group(theme) = story.arg("theme").expect("no arg named `theme`").control()
    else {
        panic!("`theme` did not get the group control");
    };
    let ArgControl::Text(ink) = theme.arg("ink").expect("no field named `ink`").control() else {
        panic!("`ink` did not get the text control");
    };

    let _ = sweep(vec![story]);

    assert_eq!(ink.get_untracked(), "dark");
}

mod edit {
    use leptos::prelude::*;

    use super::super::edit;
    use crate::{ArgControl, Bounded, Choice, Color, Story, story};

    #[story(size = Choice::new(["s", "m", "l"]))]
    fn sizes(size: Signal<Choice<&'static str>>) -> impl IntoView {
        move || size.get().value()
    }

    #[story(size = Choice::new(["s", "l"]))]
    fn two_sizes(size: Signal<Choice<&'static str>>) -> impl IntoView {
        move || size.get().value()
    }

    /// The `size` arg's choice control, selected at `index`.
    fn size_at(story: &Story, index: usize) -> crate::ChoiceControl {
        let ArgControl::Choice(size) = story.arg("size").expect("no arg named `size`").control()
        else {
            panic!("`size` did not get the choice control");
        };
        size.select(index);
        size
    }

    #[test]
    fn a_checkbox_is_flipped() {
        let on = RwSignal::new(false);

        edit(ArgControl::Bool(on));

        assert!(on.get_untracked());
    }

    #[test]
    fn a_number_moves() {
        for start in [2.0, 1e17, f64::INFINITY, f64::NAN] {
            let width = RwSignal::new(start);

            edit(ArgControl::Num(width));

            assert_ne!(
                width.get_untracked().to_bits(),
                start.to_bits(),
                "from {start}"
            );
        }
    }

    #[test]
    fn an_empty_text_gets_words() {
        let words = RwSignal::new(String::new());

        edit(ArgControl::Text(words));

        assert_ne!(words.get_untracked(), "");
    }

    #[test]
    fn a_bounded_number_moves_up_a_step() {
        let radius = RwSignal::new(Bounded::new(0.0).min(0.0).max(10.0).step(5.0));

        edit(ArgControl::Bounded(radius));

        assert_eq!(radius.get_untracked().value(), 5.0);
    }

    #[test]
    fn a_bounded_number_at_its_max_moves_down_a_step() {
        let radius = RwSignal::new(Bounded::new(10.0).min(0.0).max(10.0).step(5.0));

        edit(ArgControl::Bounded(radius));

        assert_eq!(radius.get_untracked().value(), 5.0);
    }

    #[test]
    fn a_bounded_number_with_no_step_moves() {
        let radius = RwSignal::new(Bounded::new(0.25).min(0.0).max(1.0));

        edit(ArgControl::Bounded(radius));

        assert_ne!(radius.get_untracked().value(), 0.25);
    }

    #[test]
    fn a_bounded_number_that_a_step_leaves_as_it_was_moves() {
        let big = RwSignal::new(Bounded::new(1e17));

        edit(ArgControl::Bounded(big));

        assert_ne!(big.get_untracked().value(), 1e17);
    }

    #[test]
    fn a_bounded_number_with_one_value_has_no_edit() {
        let radius = RwSignal::new(Bounded::new(1.0).min(1.0).max(1.0));

        assert!(!edit(ArgControl::Bounded(radius)));
    }

    #[test]
    fn a_color_changes() {
        for start in ["", "#243832", "#ff00ff", "#00ff00"] {
            let ink = RwSignal::new(Color::from(start));

            edit(ArgControl::Color(ink));

            assert_ne!(ink.get_untracked().as_str(), start, "from {start}");
        }
    }

    #[test]
    fn a_list_gets_an_item() {
        Owner::new().with(|| {
            let tabs = super::list(&super::tabs_untracked());

            edit(ArgControl::List(tabs));

            assert_eq!(tabs.items().len(), 2);
        });
    }

    #[test]
    fn a_choice_moves_to_the_next_option() {
        Owner::new().with(|| {
            let size = size_at(&sizes(), 1);

            edit(ArgControl::Choice(size));

            assert_eq!(size.selected(), 2);
        });
    }

    #[test]
    fn a_choice_at_its_last_option_moves_to_the_first() {
        Owner::new().with(|| {
            let size = size_at(&sizes(), 2);

            edit(ArgControl::Choice(size));

            assert_eq!(size.selected(), 0);
        });
    }

    #[test]
    fn a_choice_of_two_options_moves_to_the_other() {
        Owner::new().with(|| {
            let size = size_at(&two_sizes(), 0);

            edit(ArgControl::Choice(size));

            assert_eq!(size.selected(), 1);
        });
    }

    #[test]
    fn a_choice_of_one_option_has_no_edit() {
        Owner::new().with(|| {
            let size = size_at(&super::one_size(), 0);

            assert!(!edit(ArgControl::Choice(size)));
        });
    }

    #[test]
    fn each_control_with_another_value_has_an_edit() {
        Owner::new().with(|| {
            let controls = [
                ("checkbox", ArgControl::Bool(RwSignal::new(false))),
                ("number", ArgControl::Num(RwSignal::new(0.0))),
                ("text", ArgControl::Text(RwSignal::new(String::new()))),
                (
                    "bounded",
                    ArgControl::Bounded(RwSignal::new(Bounded::new(0.0).max(1.0))),
                ),
                (
                    "color",
                    ArgControl::Color(RwSignal::new(Color::from("#243832"))),
                ),
                ("choice", ArgControl::Choice(size_at(&sizes(), 0))),
                (
                    "variant",
                    ArgControl::Variant(mode_at(&super::mode_tracked(), 1)),
                ),
            ];
            for (kind, control) in controls {
                assert!(edit(control), "{kind} had no edit");
            }
        });
    }

    fn mode_at(story: &Story, index: usize) -> crate::VariantControl {
        let ArgControl::Variant(variant) = story.arg("mode").unwrap().control() else {
            panic!("`mode` is not a variant");
        };
        variant.select(index);
        variant
    }

    #[derive(Clone, Debug, crate::StoryArg)]
    enum Two {
        First,
        Second,
    }

    #[story(two = Two::First)]
    fn two_variants(two: Signal<Two>) -> impl IntoView {
        view! { <p>{move || format!("{:?}", two.get())}</p> }
    }

    #[test]
    fn a_variant_moves_to_the_next_option() {
        Owner::new().with(|| {
            let mode = mode_at(&super::mode_tracked(), 1);

            edit(ArgControl::Variant(mode));

            assert_eq!(mode.selected(), 2);
        });
    }

    #[test]
    fn a_variant_at_its_last_option_moves_to_the_first() {
        Owner::new().with(|| {
            let mode = mode_at(&super::mode_tracked(), 2);

            edit(ArgControl::Variant(mode));

            assert_eq!(mode.selected(), 0);
        });
    }

    #[test]
    fn a_variant_of_two_options_moves_to_the_other() {
        Owner::new().with(|| {
            let story = two_variants();
            let ArgControl::Variant(two) = story.arg("two").unwrap().control() else {
                panic!("`two` is not a variant");
            };

            edit(ArgControl::Variant(two));

            assert_eq!(two.selected(), 1);
        });
    }

    #[test]
    fn a_variant_of_one_option_has_no_edit() {
        Owner::new().with(|| {
            let story = super::single_variant_tracked();
            let ArgControl::Variant(single) = story.arg("single").unwrap().control() else {
                panic!("`single` is not a variant");
            };

            assert!(!edit(ArgControl::Variant(single)));
        });
    }
}

#[derive(Clone, Debug, StoryArg)]
#[story_arg(seed = Mode::Plain)]
enum Mode {
    Plain,
    Text(String),
    Html(String),
}

#[derive(Clone, Debug, StoryArg)]
enum Single {
    Only(String),
}

#[story(mode = Mode::Text("hi".into()))]
fn mode_tracked(mode: Signal<Mode>) -> impl IntoView {
    view! {
        <p>
            {move || match mode.get() {
                Mode::Plain => "plain".to_string(),
                Mode::Text(t) => format!("text:{t}"),
                Mode::Html(h) => format!("html:{h}"),
            }}
        </p>
    }
}

impl Mode {
    fn tag(&self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Text(_) => "text",
            Self::Html(_) => "html",
        }
    }
}

#[story(mode = Mode::Text("hi".into()))]
fn mode_untracked(mode: Signal<Mode>) -> impl IntoView {
    move || view! { <Wrap>{mode.get().tag()}</Wrap> }
}

#[story(mode = None)]
fn optional_mode_tracked(mode: Signal<Option<Mode>>) -> impl IntoView {
    view! {
        <p>
            {move || match mode.get() {
                None => "none".to_string(),
                Some(Mode::Plain) => "plain".to_string(),
                Some(Mode::Text(t)) => format!("text:{t}"),
                Some(Mode::Html(h)) => format!("html:{h}"),
            }}
        </p>
    }
}

#[story(single = Single::Only("hi".into()))]
fn single_variant_tracked(single: Signal<Single>) -> impl IntoView {
    view! {
        <p>
            {move || match single.get() {
                Single::Only(text) => text,
            }}
        </p>
    }
}

#[test]
fn an_enum_arg_passes_when_every_variant_and_field_is_tracked() {
    assert_eq!(Stories::from(vec![mode_tracked()]).sweep_controls(), []);
}

#[test]
fn sweeping_an_enum_with_matching_variants_leaves_its_start_variant_and_field_intact() {
    Owner::new().with(|| {
        let story = mode_tracked();
        let ArgControl::Variant(mode) = story.arg("mode").unwrap().control() else {
            panic!("`mode` is not a variant");
        };
        assert_eq!(Stories::from(vec![story]).sweep_controls(), []);
        assert_eq!(mode.selected(), 1);
        let ArgControl::Text(text) = mode.arg("0").unwrap().control() else {
            panic!("`0` is not text");
        };
        assert_eq!(text.get_untracked(), "hi");
    });
}

#[test]
fn an_enum_arg_lists_its_menu_and_variant_fields_when_untracked() {
    assert_eq!(
        Stories::from(vec![mode_untracked()]).sweep_controls(),
        [
            Unchanged {
                story: "mode_untracked",
                path: "mode".into(),
            },
            Unchanged {
                story: "mode_untracked",
                path: "mode.Text.0".into(),
            },
            Unchanged {
                story: "mode_untracked",
                path: "mode.Html.0".into(),
            },
        ]
    );
}

#[test]
fn an_option_of_an_enum_starting_at_none_passes_when_tracked() {
    assert_eq!(
        Stories::from(vec![optional_mode_tracked()]).sweep_controls(),
        []
    );
}

#[story(single = Single::Only("hi".into()))]
fn single_variant_untracked(single: Signal<Single>) -> impl IntoView {
    move || {
        view! {
            <Wrap>
                {match single.get() {
                    Single::Only(text) => text,
                }}
            </Wrap>
        }
    }
}

#[test]
fn a_single_variant_enum_skips_the_menu_and_sweeps_its_fields() {
    assert_eq!(
        Stories::from(vec![single_variant_tracked()]).sweep_controls(),
        []
    );
    assert_eq!(
        Stories::from(vec![single_variant_untracked()]).sweep_controls(),
        [Unchanged {
            story: "single_variant_untracked",
            path: "single.Only.0".into(),
        }]
    );
}

#[story(tabs = vec![("Shell", Mode::Text("cargo test".into()))])]
fn pair_list_tracked(tabs: Signal<Vec<(&'static str, Mode)>>) -> impl IntoView {
    view! {
        <p>
            {move || {
                tabs.get()
                    .into_iter()
                    .map(|(label, mode)| match mode {
                        Mode::Plain => label.to_string(),
                        Mode::Text(text) | Mode::Html(text) => format!("{label}:{text}"),
                    })
                    .collect::<Vec<_>>()
                    .join(",")
            }}
        </p>
    }
}

#[story(tabs = vec![("Shell", Mode::Text("cargo test".into()))])]
fn pair_list_untracked(tabs: Signal<Vec<(&'static str, Mode)>>) -> impl IntoView {
    move || view! { <Wrap>{tabs.get().len()}</Wrap> }
}

#[test]
fn a_list_of_pairs_sweeps_add_and_both_elements_of_each_pair() {
    assert_eq!(
        Stories::from(vec![pair_list_tracked()]).sweep_controls(),
        []
    );
    assert_eq!(
        Stories::from(vec![pair_list_untracked()]).sweep_controls(),
        [
            Unchanged {
                story: "pair_list_untracked",
                path: "tabs".into(),
            },
            Unchanged {
                story: "pair_list_untracked",
                path: "tabs[0].0".into(),
            },
            Unchanged {
                story: "pair_list_untracked",
                path: "tabs[0].1".into(),
            },
            Unchanged {
                story: "pair_list_untracked",
                path: "tabs[0].1.Text.0".into(),
            },
            Unchanged {
                story: "pair_list_untracked",
                path: "tabs[0].1.Html.0".into(),
            },
        ]
    );
}
