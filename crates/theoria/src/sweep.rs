//! The control sweep: each control of each story set to a value other than
//! its own, and the story's stage read again.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

use leptos::prelude::*;

use crate::{Arg, ArgControl, Bounded, Color, Stories, Story};

/// A control whose edit did not redraw its story's stage in
/// [`Stories::sweep_controls`], which is what a story shows when it reads the
/// arg where nothing tracks it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unchanged {
    /// The story's full name.
    pub story: &'static str,
    /// The arg's name.
    pub arg: String,
}

impl Stories {
    /// The control sweep: set each control to a value other than its own,
    /// one at a time, and list each one whose edit did not redraw its
    /// story's stage, with every other arg at its default or with one of them
    /// edited first. A site runs it in a native test, beside its leptotes
    /// tests of what each story draws. A group, a switch, and a list are not
    /// edited.
    ///
    /// ```
    /// use leptos::prelude::*;
    /// use theoria::{Stories, Unchanged, story};
    ///
    /// #[component]
    /// fn Button(children: Children) -> impl IntoView {
    ///     view! { <button>{children()}</button> }
    /// }
    ///
    /// /// A `get()` in a component's children is read in its untracked body.
    /// #[story(words = "Get started")]
    /// fn untracked(words: Signal<String>) -> impl IntoView {
    ///     move || view! { <Button>{words.get()}</Button> }
    /// }
    ///
    /// /// Its own closure is tracked.
    /// #[story(words = "Get started")]
    /// fn tracked(words: Signal<String>) -> impl IntoView {
    ///     view! { <Button>{move || words.get()}</Button> }
    /// }
    ///
    /// let stories = Stories::from(vec![untracked(), tracked()]);
    /// assert_eq!(
    ///     stories.sweep_controls(),
    ///     [Unchanged { story: "untracked", arg: "words".into() }],
    /// );
    /// ```
    ///
    /// # Panics
    ///
    /// Without Leptos's `ssr` feature, which leptotes turns on, since the
    /// sweep draws each stage as HTML; and when a story panics at a value the
    /// sweep gives one of its args, naming the story and the arg.
    #[must_use]
    pub fn sweep_controls(self) -> Vec<Unchanged> {
        self.0.into_iter().flat_map(sweep_story).collect()
    }
}

/// Each control of `story` whose edit did not redraw its stage.
fn sweep_story(story: Story) -> Vec<Unchanged> {
    let name = story.name();
    let args = story.args().to_vec();
    Owner::new().with(|| {
        // The stage draws the story in a reactive closure. A memo that
        // renders it reruns for the same reads, and its value counts the
        // runs, since a tracked read can draw the same HTML.
        let draws = Memo::new(move |draws: Option<&usize>| {
            drop(story.view().to_html());
            draws.map_or(0, |draws| draws + 1)
        });
        let stage = Stage { story: name, draws };
        (0..args.len())
            .filter(|index| !stage.is_reached_by(&args, *index))
            .map(|index| Unchanged {
                story: name,
                arg: args[index].name().to_owned(),
            })
            .collect()
    })
}

/// A story drawn as the gallery's stage draws it.
struct Stage {
    story: &'static str,
    draws: Memo<usize>,
}

impl Stage {
    /// Whether an edit to `args[index]` redraws the stage, with every other
    /// arg at its default or with one of them edited first. `true` for an
    /// arg with no other value.
    fn is_reached_by(&self, args: &[Arg], index: usize) -> bool {
        let arg = &args[index];
        if self.redraws(arg) != Some(false) {
            return true;
        }
        args.iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .any(|(_, other)| {
                if !edit(other.control()) {
                    return false;
                }
                self.drawn(other);
                let redrawn = self.redraws(arg) == Some(true);
                other.reset();
                redrawn
            })
    }

    /// Whether an edit to `arg` redraws the stage, if it has another value.
    fn redraws(&self, arg: &Arg) -> Option<bool> {
        let before = self.drawn(arg);
        if !edit(arg.control()) {
            return None;
        }
        let redrawn = self.drawn(arg) != before;
        arg.reset();
        Some(redrawn)
    }

    /// How many times the story has been drawn, after it draws any edit to
    /// `arg` that is waiting.
    fn drawn(&self, arg: &Arg) -> usize {
        catch_unwind(AssertUnwindSafe(|| self.draws.get_untracked())).unwrap_or_else(|panic| {
            panic!(
                "the control sweep set `{}` of {:?} to another value, and the story panicked: {}",
                arg.name(),
                self.story,
                panic_message(&*panic),
            )
        })
    }
}

/// What a panic said, when it said it as text.
fn panic_message(panic: &(dyn Any + Send)) -> &str {
    panic
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("")
}

/// Set `control` to a value other than its own, if it has one.
fn edit(control: ArgControl) -> bool {
    match control {
        ArgControl::Bool(on) => on.update(|on| *on = !*on),
        ArgControl::Num(number) => match moved(Bounded::new(number.get_untracked())) {
            Some(moved) => number.set(moved.value),
            None => return false,
        },
        ArgControl::Text(text) => text.update(|text| text.push_str(" edited")),
        ArgControl::Bounded(number) => match moved(number.get_untracked()) {
            Some(moved) => number.set(moved),
            None => return false,
        },
        ArgControl::Color(color) => color.update(|color| *color = other_color(color)),
        ArgControl::Choice(choice) => {
            let options = choice.labels.with_value(Vec::len);
            if options < 2 {
                return false;
            }
            choice.select((choice.selected() + 1) % options);
        }
        ArgControl::Group(_) | ArgControl::List(_) => return false,
    }
    true
}

/// `number` at another value within its bounds, if it has one: a step
/// away, or else zero or a bound.
fn moved(number: Bounded) -> Option<Bounded> {
    let step = number.step.unwrap_or(1.0);
    [number.value + step, number.value - step, 0.0]
        .into_iter()
        .chain(number.min)
        .chain(number.max)
        .map(|value| number.with_value(value))
        .find(|moved| !moved.value.is_nan() && *moved != number)
}

/// A color that is not `color`.
fn other_color(color: &Color) -> Color {
    Color::from(if color.as_str() == "#ff00ff" {
        "#00ff00"
    } else {
        "#ff00ff"
    })
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "sweep.native.tests.rs"]
mod tests;
