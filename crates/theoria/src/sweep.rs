//! The control sweep: each control of each story set to a value other than
//! its own, and the story's stage read again.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

use leptos::prelude::*;

use crate::{Arg, ArgControl, Bounded, Color, Stories, Story, VariantControl};

/// A control whose edit did not redraw its story's stage in
/// [`Stories::sweep_controls`], which is what a story shows when it reads the
/// arg where nothing tracks it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unchanged {
    /// The story's full name.
    pub story: &'static str,
    /// The control's path: the arg's name, with each field's after its
    /// group's (`theme.corner.radius`). A switch and a list go by their arg's
    /// name, and a list item's fields by its place (`tabs[0].label`).
    pub path: String,
}

impl Stories {
    /// The control sweep: set each control to a value other than its own,
    /// one at a time, and list each one whose edit did not redraw its
    /// story's stage, with every other control at its default or with one of
    /// them edited first. A site runs it in a native test, beside its leptotes
    /// tests of what each story draws. Each field of a group is edited, a
    /// switch is flipped, and a list gets an item.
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
    ///     [Unchanged { story: "untracked", path: "words".into() }],
    /// );
    /// ```
    ///
    /// # Panics
    ///
    /// Without Leptos's `ssr` feature, which leptotes turns on, since the
    /// sweep draws each stage as HTML; and when a story panics at a value the
    /// sweep gives one of its controls, naming the story and the control's
    /// path.
    #[must_use]
    pub fn sweep_controls(self) -> Vec<Unchanged> {
        self.0.into_iter().flat_map(sweep_story).collect()
    }
}

/// Each control of `story` whose edit did not redraw its stage.
fn sweep_story(story: Story) -> Vec<Unchanged> {
    let name = story.name();
    Owner::new().with(|| {
        let mut targets = Vec::new();
        for arg in story.args() {
            targets_of(*arg, "", &[], &[], &mut targets);
        }
        // The stage draws the story in a reactive closure. A memo that
        // renders it reruns for the same reads, and its value counts the
        // runs, since a tracked read can draw the same HTML.
        let draws = Memo::new(move |draws: Option<&usize>| {
            drop(story.view().to_html());
            draws.map_or(0, |draws| draws + 1)
        });
        let stage = Stage { story: name, draws };
        stage.count(|| format!("drew {name:?} with every control at its start"));
        (0..targets.len())
            .filter(|index| !stage.is_reached_by(&targets, *index))
            .map(|index| Unchanged {
                story: name,
                path: targets[index].path.clone(),
            })
            .collect()
    })
}

/// A control the sweep edits, at its path: an arg with a value of its own,
/// a switch, a list's Add, or an enum's variant menu.
struct Target {
    path: String,
    arg: Arg,
    /// The switches of the groups that hold it.
    switches: Vec<RwSignal<bool>>,
    /// The enclosing enum variants that must be selected for this target to
    /// be read.
    variants: Vec<(VariantControl, usize)>,
}

/// Push the controls of `arg`, its path after `prefix`, under `switches` and
/// `variants`, onto `targets`: a switch before its fields, a list's Add
/// before its items' fields, and a variant menu before each variant's fields.
fn targets_of(
    arg: Arg,
    prefix: &str,
    switches: &[RwSignal<bool>],
    variants: &[(VariantControl, usize)],
    targets: &mut Vec<Target>,
) {
    let path = format!("{prefix}{}", arg.name());
    let mut inner = switches.to_vec();
    if let Some(on) = arg.switch() {
        targets.push(Target {
            path: path.clone(),
            arg: Arg::new(arg.name(), "bool", on),
            switches: switches.to_vec(),
            variants: variants.to_vec(),
        });
        inner.push(on);
    }
    let control = arg.control();
    if !matches!(control, ArgControl::Group(_)) {
        targets.push(Target {
            path: path.clone(),
            arg,
            switches: inner.clone(),
            variants: variants.to_vec(),
        });
    }
    match control {
        ArgControl::Group(group) => {
            let prefix = format!("{path}.");
            for field in group.args() {
                targets_of(field, &prefix, &inner, variants, targets);
            }
        }
        // An item is named by its place in the list (`tabs[0]`).
        ArgControl::List(list) => {
            for item in untrack(|| list.items()) {
                targets_of(item, prefix, &inner, variants, targets);
            }
        }
        ArgControl::Variant(variant) => {
            for (index, (variant_name, fields)) in variant.variants().into_iter().enumerate() {
                let prefix = format!("{path}.{variant_name}.");
                let mut inner_variants = variants.to_vec();
                inner_variants.push((variant, index));
                for field in fields {
                    targets_of(field, &prefix, &inner, &inner_variants, targets);
                }
            }
        }
        ArgControl::Bool(_)
        | ArgControl::Num(_)
        | ArgControl::Text(_)
        | ArgControl::Bounded(_)
        | ArgControl::Color(_)
        | ArgControl::Choice(_) => {}
    }
}

/// A story drawn as the gallery's stage draws it.
struct Stage {
    story: &'static str,
    draws: Memo<usize>,
}

impl Stage {
    /// Whether an edit to `targets[index]` redraws the stage, with every
    /// other control at its default, with the switches that hold it on, or
    /// with one other control edited first. `true` for a control with no
    /// other value.
    fn is_reached_by(&self, targets: &[Target], index: usize) -> bool {
        let target = &targets[index];
        if self.redraws(target) != Some(false) || self.redraws_switched_on(target) {
            return true;
        }
        targets
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .any(|(_, other)| {
                if !edit(other.arg.control()) {
                    return false;
                }
                self.drawn(other);
                let redrawn = self.redraws(target) == Some(true);
                other.arg.reset();
                redrawn
            })
    }

    /// Whether an edit to `target` redraws the stage with each enclosing
    /// switch on and each enclosing enum variant selected.
    fn redraws_switched_on(&self, target: &Target) -> bool {
        let off: Vec<_> = target
            .switches
            .iter()
            .filter(|on| !on.get_untracked())
            .collect();
        for on in &off {
            on.set(true);
        }
        let mut switched_variants = Vec::new();
        for &(variant, index) in &target.variants {
            let previous = untrack(|| variant.selected());
            if previous != index {
                variant.select_raw(index);
                switched_variants.push((variant, previous));
            }
        }
        let redrawn = self.redraws(target) == Some(true);
        for (variant, previous) in switched_variants.into_iter().rev() {
            variant.select_raw(previous);
        }
        for on in &off {
            on.set(false);
        }
        redrawn
    }

    /// Whether an edit to `target` redraws the stage, if it has another
    /// value.
    fn redraws(&self, target: &Target) -> Option<bool> {
        let before = self.drawn(target);
        if !edit(target.arg.control()) {
            return None;
        }
        let redrawn = self.drawn(target) != before;
        target.arg.reset();
        Some(redrawn)
    }

    /// How many times the story has been drawn, after it draws any edit to
    /// `target` that is waiting.
    fn drawn(&self, target: &Target) -> usize {
        self.count(|| format!("set `{}` of {:?} to another value", target.path, self.story))
    }

    /// How many times the story has been drawn, after it draws any edit
    /// that is waiting, with what the sweep did last if the story panics.
    fn count(&self, did: impl FnOnce() -> String) -> usize {
        catch_unwind(AssertUnwindSafe(|| self.draws.get_untracked())).unwrap_or_else(|panic| {
            panic!(
                "the control sweep {}, and the story panicked: {}",
                did(),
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
        ArgControl::List(list) => list.add(),
        ArgControl::Variant(variant) => {
            let count = variant.variants.with_value(Vec::len);
            if count < 2 {
                return false;
            }
            variant.select((variant.selected() + 1) % count);
        }
        ArgControl::Group(_) => unreachable!("the sweep edits a group's fields"),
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
