//! Test helpers for editing a [`Story`](crate::Story)'s controls and drawing
//! the view after.

use leptos::prelude::*;

use crate::{Arg, ArgControl, Bounded, Color, Story};

/// A handle to a [`Story`]'s controls inside [`Story::view_after`].
pub struct Controls<'a> {
    story: &'a Story,
}

impl<'a> Controls<'a> {
    pub(crate) fn new(story: &'a Story) -> Self {
        Self { story }
    }

    /// The control for the story's arg `name`.
    ///
    /// # Panics
    ///
    /// If the story has no arg called `name`.
    #[must_use]
    pub fn arg(&self, name: &str) -> Control {
        let arg = self.story.arg(name).unwrap_or_else(|| {
            let names: Vec<_> = self.story.args().iter().map(Arg::name).collect();
            panic!(
                "story {:?} has no arg `{name}`; args: {names:?}",
                self.story.name()
            )
        });
        Control {
            arg,
            path: name.to_string(),
        }
    }

    /// Reset every arg of the story back to its starting value.
    pub fn reset(&self) {
        self.story.args().iter().for_each(Arg::reset);
    }
}

/// One control of a [`Story`], carrying its full path (`tabs[0].1.0`) for
/// panic messages.
///
/// Walk to a nested control with [`field`](Self::field) and
/// [`item`](Self::item), then edit it (`set_*`, `select*`, `add`, `remove`,
/// `reset`) or read its current state (`bool`, `num`, `bounded`, `text`,
/// `color`, `selected`, `selected_label`, `switch`, `code`, `label`, `rows`,
/// `arg`).
///
/// ```
/// use leptos::prelude::*;
/// use theoria::{Bounded, story};
///
/// #[story(radius = Bounded::new(0.25).min(0.0).max(2.0).step(0.125))]
/// fn card(radius: Signal<Bounded>) -> impl IntoView {
///     view! { <p>{move || radius.get().value()}</p> }
/// }
///
/// Owner::new().with(|| {
///     let story = card();
///     let radius = story.controls().arg("radius");
///     assert_eq!(radius.bounded(), Bounded::new(0.25).min(0.0).max(2.0).step(0.125));
///     radius.set_num(0.5);
///     assert_eq!(radius.num(), 0.5);
/// });
/// ```
pub struct Control {
    arg: Arg,
    path: String,
}

impl Control {
    /// The field called `name` of a group or of the selected enum variant.
    ///
    /// # Panics
    ///
    /// If this control is not a group or enum variant, or has no field `name`.
    #[must_use]
    pub fn field(&self, name: &str) -> Self {
        let fields = match self.arg.control() {
            ArgControl::Group(group) => group.args(),
            ArgControl::Variant(variant) => untrack(|| variant.args()),
            _ => panic!("`{}` has no fields", self.path),
        };
        let arg = fields
            .iter()
            .find(|arg| arg.name() == name)
            .copied()
            .unwrap_or_else(|| {
                let names: Vec<_> = fields.iter().map(Arg::name).collect();
                panic!("`{}` has no field `{name}`; fields: {names:?}", self.path)
            });
        Self {
            arg,
            path: format!("{}.{name}", self.path),
        }
    }

    /// The item at `index` of a list control.
    ///
    /// # Panics
    ///
    /// If this control is not a list, or `index` is past the last item.
    #[must_use]
    pub fn item(&self, index: usize) -> Self {
        let ArgControl::List(list) = self.arg.control() else {
            panic!("`{}` is not a list", self.path);
        };
        let items = untrack(|| list.items());
        let len = items.len();
        assert!(
            index < len,
            "`{}` has {len} item(s), not index {index}",
            self.path
        );
        Self {
            arg: items[index],
            path: format!("{}[{index}]", self.path),
        }
    }

    /// Set a checkbox (`bool`) control.
    ///
    /// # Panics
    ///
    /// If this control is not a checkbox.
    pub fn set_bool(&self, value: bool) -> &Self {
        let ArgControl::Bool(signal) = self.arg.control() else {
            panic!("`{}` did not get a checkbox", self.path);
        };
        signal.set(value);
        self
    }

    /// Set a number (`f64`) or [`Bounded`](crate::Bounded) control, clamping
    /// and snapping a bounded value as the panel does.
    ///
    /// # Panics
    ///
    /// If this control is not a number or bounded control.
    pub fn set_num(&self, value: f64) -> &Self {
        match self.arg.control() {
            ArgControl::Num(signal) => signal.set(value),
            ArgControl::Bounded(signal) => signal.maybe_update(|bounded| bounded.set(value)),
            _ => panic!("`{}` did not get a number control", self.path),
        }
        self
    }

    /// Set a text (`String`, `&'static str`, or `lines`) control.
    ///
    /// # Panics
    ///
    /// If this control is not a text box.
    pub fn set_text(&self, value: impl Into<String>) -> &Self {
        let ArgControl::Text(signal) = self.arg.control() else {
            panic!("`{}` did not get a text box", self.path);
        };
        signal.set(value.into());
        self
    }

    /// Set a [`Color`] control.
    ///
    /// # Panics
    ///
    /// If this control is not a color control.
    pub fn set_color(&self, value: impl Into<String>) -> &Self {
        let ArgControl::Color(signal) = self.arg.control() else {
            panic!("`{}` did not get a color control", self.path);
        };
        signal.set(Color(value.into()));
        self
    }

    /// Select option or variant `index` of a [`Choice`](crate::Choice) or
    /// enum control.
    ///
    /// # Panics
    ///
    /// If this control is not a menu, or `index` is out of range.
    pub fn select(&self, index: usize) -> &Self {
        match self.arg.control() {
            ArgControl::Choice(choice) => {
                let len = choice.labels().len();
                assert!(
                    index < len,
                    "`{}` has {len} option(s), not index {index}",
                    self.path
                );
                choice.select(index);
            }
            ArgControl::Variant(variant) => {
                let len = variant.labels().len();
                assert!(
                    index < len,
                    "`{}` has {len} variant(s), not index {index}",
                    self.path
                );
                variant.select(index);
            }
            _ => panic!("`{}` did not get a menu", self.path),
        }
        self
    }

    /// Select the option or variant named `label` of a
    /// [`Choice`](crate::Choice) or enum control.
    ///
    /// # Panics
    ///
    /// If this control is not a menu, or no option or variant has that label.
    pub fn select_label(&self, label: &str) -> &Self {
        match self.arg.control() {
            ArgControl::Choice(choice) => {
                let labels = choice.labels();
                let index = labels
                    .iter()
                    .position(|candidate| candidate == label)
                    .unwrap_or_else(|| {
                        panic!(
                            "`{}` has no option labelled {label:?}; options: {labels:?}",
                            self.path
                        )
                    });
                choice.select(index);
            }
            ArgControl::Variant(variant) => {
                let labels = variant.labels();
                let index = labels
                    .iter()
                    .position(|candidate| *candidate == label)
                    .unwrap_or_else(|| {
                        panic!(
                            "`{}` has no variant named {label:?}; variants: {labels:?}",
                            self.path
                        )
                    });
                variant.select(index);
            }
            _ => panic!("`{}` did not get a menu", self.path),
        }
        self
    }

    /// Turn an `Option` arg's switch on or off.
    ///
    /// # Panics
    ///
    /// If this control has no switch.
    pub fn set_switch(&self, on: bool) -> &Self {
        let Some(switch) = self.arg.switch() else {
            panic!("`{}` has no switch", self.path);
        };
        switch.set(on);
        self
    }

    /// Append a seeded item to a list control.
    ///
    /// # Panics
    ///
    /// If this control is not a list.
    pub fn add(&self) -> &Self {
        let ArgControl::List(list) = self.arg.control() else {
            panic!("`{}` is not a list", self.path);
        };
        list.add();
        self
    }

    /// Remove the item at `index` from a list control.
    ///
    /// # Panics
    ///
    /// If this control is not a list, or `index` is past the last item.
    pub fn remove(&self, index: usize) -> &Self {
        let ArgControl::List(list) = self.arg.control() else {
            panic!("`{}` is not a list", self.path);
        };
        let len = untrack(|| list.items().len());
        assert!(
            index < len,
            "`{}` has {len} item(s), not index {index}",
            self.path
        );
        list.remove(index);
        self
    }

    /// Reset this control (and its nested controls) back to its default.
    pub fn reset(&self) -> &Self {
        self.arg.reset();
        self
    }

    /// The underlying [`Arg`] this control wraps.
    #[must_use]
    pub fn arg(&self) -> Arg {
        self.arg
    }

    /// The display name for this control, if set via
    /// `#[story_arg(name = ...)]`, `fields = (...)`, or [`Arg::with_label`].
    #[must_use]
    pub fn label(&self) -> Option<&'static str> {
        self.arg.label()
    }

    /// The starting row count of a multi-line text control, or `None` for a
    /// single-line or non-text control.
    #[must_use]
    pub fn rows(&self) -> Option<u16> {
        self.arg.rows()
    }

    /// The current value of a checkbox (`bool`) control.
    ///
    /// # Panics
    ///
    /// If this control is not a checkbox.
    #[must_use]
    pub fn bool(&self) -> bool {
        let ArgControl::Bool(signal) = self.arg.control() else {
            panic!("`{}` did not get a checkbox", self.path);
        };
        signal.get_untracked()
    }

    /// The current value of a number (`f64`) or [`Bounded`] control.
    ///
    /// # Panics
    ///
    /// If this control is not a number or bounded control.
    #[must_use]
    pub fn num(&self) -> f64 {
        match self.arg.control() {
            ArgControl::Num(signal) => signal.get_untracked(),
            ArgControl::Bounded(signal) => signal.get_untracked().value(),
            _ => panic!("`{}` did not get a number control", self.path),
        }
    }

    /// The current value, bounds, and step of a [`Bounded`] control.
    ///
    /// # Panics
    ///
    /// If this control is not a bounded control.
    #[must_use]
    pub fn bounded(&self) -> Bounded {
        let ArgControl::Bounded(signal) = self.arg.control() else {
            panic!("`{}` did not get a bounded control", self.path);
        };
        signal.get_untracked()
    }

    /// The current value of a text (`String`, `&'static str`, or `lines`)
    /// control.
    ///
    /// # Panics
    ///
    /// If this control is not a text box.
    #[must_use]
    pub fn text(&self) -> String {
        let ArgControl::Text(signal) = self.arg.control() else {
            panic!("`{}` did not get a text box", self.path);
        };
        signal.get_untracked()
    }

    /// The current value of a [`Color`] control.
    ///
    /// # Panics
    ///
    /// If this control is not a color control.
    #[must_use]
    pub fn color(&self) -> Color {
        let ArgControl::Color(signal) = self.arg.control() else {
            panic!("`{}` did not get a color control", self.path);
        };
        signal.get_untracked()
    }

    /// The selected option or variant index of a [`Choice`](crate::Choice) or
    /// enum control.
    ///
    /// # Panics
    ///
    /// If this control is not a menu.
    #[must_use]
    pub fn selected(&self) -> usize {
        match self.arg.control() {
            ArgControl::Choice(choice) => untrack(|| choice.selected()),
            ArgControl::Variant(variant) => untrack(|| variant.selected()),
            _ => panic!("`{}` did not get a menu", self.path),
        }
    }

    /// The selected option or variant label of a [`Choice`](crate::Choice) or
    /// enum control.
    ///
    /// # Panics
    ///
    /// If this control is not a menu.
    #[must_use]
    pub fn selected_label(&self) -> String {
        match self.arg.control() {
            ArgControl::Choice(choice) => {
                let index = untrack(|| choice.selected());
                choice.labels()[index].clone()
            }
            ArgControl::Variant(variant) => {
                let index = untrack(|| variant.selected());
                variant.labels()[index].to_string()
            }
            _ => panic!("`{}` did not get a menu", self.path),
        }
    }

    /// Whether an `Option` arg's switch is currently on.
    ///
    /// # Panics
    ///
    /// If this control has no switch.
    #[must_use]
    pub fn switch(&self) -> bool {
        let Some(switch) = self.arg.switch() else {
            panic!("`{}` has no switch", self.path);
        };
        switch.get_untracked()
    }

    /// The text the panel's Copy button puts on the clipboard for this arg.
    ///
    /// # Panics
    ///
    /// If this control has no Copy box (leaf args and nested fields do not).
    #[must_use]
    pub fn code(&self) -> String {
        let Some(code) = self.arg.code() else {
            panic!("`{}` has no Copy box", self.path);
        };
        code.get_untracked()
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "testing.native.tests.rs"]
mod tests;
