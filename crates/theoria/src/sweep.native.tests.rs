use leptos::prelude::*;

use crate::{ArgControl, Choice, Stories, Story, Unchanged, story};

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

fn sweep(stories: Vec<Story>) -> Vec<Unchanged> {
    Stories::from(stories).sweep_controls()
}

fn unchanged(story: &'static str, arg: &str) -> Unchanged {
    Unchanged {
        story,
        arg: arg.to_owned(),
    }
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

mod edit {
    use leptos::prelude::*;

    use super::super::edit;
    use crate::{Arg, ArgControl, Bounded, Choice, Color, Story, story};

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
    fn a_group_has_no_edit() {
        Owner::new().with(|| {
            let ink = Arg::new("ink", "Color", RwSignal::new(Color::from("#243832")));
            let theme = Arg::group("theme", "Theme", vec![ink]);

            assert!(!edit(theme.control()));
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
            ];
            for (kind, control) in controls {
                assert!(edit(control), "{kind} had no edit");
            }
        });
    }
}
