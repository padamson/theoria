//! A component explorer (gallery) for Leptos: Storybook in miniature.
//!
//! `theoria` (Greek θεωρία, "viewing") shows a crate's components one at a
//! time, each as a story: a named preview with a live control for each of
//! its args, its source, and its doc comment as Markdown.
//!
//! ```
//! use leptos::prelude::*;
//! use theoria::{Stories, Story, story};
//!
//! /// A button, as the app draws it.
//! #[story(name = "Buttons/Primary", label = "Save")]
//! fn primary(label: String) -> impl IntoView {
//!     view! { <button>{label}</button> }
//! }
//!
//! pub fn all_stories() -> Stories {
//!     vec![
//!         primary(),
//!         Story::new("Buttons/Plain", || view! { <button>"Cancel"</button> }),
//!     ]
//!     .into()
//! }
//! ```
//!
//! A crate keeps its stories behind a `stories` feature, and a `theoria.toml`
//! names the function that collects them. The `theoria` CLI, from the
//! `theoria-cli` crate, generates a Trunk app that calls `Stories::mount` on
//! what that function returns, and serves it. The
//! [README](https://github.com/padamson/theoria#readme) walks through the
//! setup.
//!
//! # Features
//!
//! - `csr`: the browser runtime, with `Stories::mount` and the URL and
//!   `localStorage` that keep the open story and the columns' widths across
//!   reloads. A stories crate's own `csr` enables it.
//! - `ssr`, `hydrate`: passed through to Leptos.
//! - `stories`: theoria's own stories, which its browser tests open.

// `must_use_candidate` is a false positive for Leptos `#[component]` fns — the
// framework consumes the returned view.
#![allow(clippy::must_use_candidate)]

// So the `#[story]` macro's `theoria::…` paths (which are written for downstream
// crates) also resolve when theoria uses the macro on itself (e.g. in tests).
extern crate self as theoria;

use leptos::prelude::*;

mod components;
mod highlight;
mod sweep;
pub mod testing;

#[cfg(feature = "stories")]
pub use components::stories;
pub use components::{Gallery, StoryNav};
pub use sweep::Unchanged;
/// `#[derive(StoryArg)]`, which makes a struct a `#[story]` arg (see
/// [`StoryArg`](trait@StoryArg)).
pub use theoria_macros::StoryArg;
pub use theoria_macros::story;

/// The control that edits an arg in the gallery's panel (Storybook's
/// "knob"): a checkbox, a box to type in, a box of several lines, a
/// slider, a swatch, or a menu.
/// Each variant holds the signal the control reads and writes and the
/// story's view reads.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub enum ArgControl {
    /// A `bool`, drawn as a checkbox.
    Bool(RwSignal<bool>),
    /// An `f64`, drawn as a number input.
    Num(RwSignal<f64>),
    /// A `String` or `&'static str`, drawn as a text box, or as a box of
    /// several lines for an arg with [`Arg::rows`].
    Text(RwSignal<String>),
    /// A [`Bounded`], drawn as a number input, with a slider when it has both
    /// bounds.
    Bounded(RwSignal<Bounded>),
    /// A [`Color`], drawn as a swatch beside a text field.
    Color(RwSignal<Color>),
    /// A [`Choice`], drawn as a menu.
    Choice(ChoiceControl),
    /// A struct that derives [`StoryArg`](trait@StoryArg), or a pair `(A, B)`,
    /// drawn as one control per field under the arg's name.
    Group(GroupControl),
    /// A `Vec` of a struct or enum that derives [`StoryArg`](trait@StoryArg),
    /// or of a pair `(A, B)`, drawn as a list: one group per item, each with
    /// a Remove button, and an Add button after them.
    List(ListControl),
    /// An enum that derives [`StoryArg`](trait@StoryArg), drawn as a menu of
    /// its variants followed by the selected variant's fields.
    Variant(VariantControl),
}

/// An enum arg's variants and selection: a menu of variant names, and the
/// args of each variant's fields.
#[derive(Clone, Copy)]
pub struct VariantControl {
    variants: StoredValue<Vec<(&'static str, Vec<Arg>)>>,
    selected: RwSignal<usize>,
}

impl VariantControl {
    /// Each variant's name, in order.
    #[must_use]
    pub fn labels(&self) -> Vec<&'static str> {
        self.variants
            .with_value(|variants| variants.iter().map(|(name, _)| *name).collect())
    }

    /// The selected variant's index, tracked like a signal's `get`.
    #[must_use]
    pub fn selected(&self) -> usize {
        self.selected.get()
    }

    /// Select the variant at `index`, carrying field values across when the
    /// old and new variants have matching field shapes (except `Vec` list
    /// fields). An index past the last variant is ignored.
    pub fn select(&self, index: usize) {
        let previous = self.selected.get_untracked();
        let changed = self.variants.with_value(|variants| {
            let Some((_, dst)) = variants.get(index) else {
                return false;
            };
            if index == previous {
                return false;
            }
            let src = &variants[previous].1;
            if can_carry_args(src, dst) {
                carry_args(src, dst);
            }
            true
        });
        if changed {
            self.selected.set(index);
        }
    }

    /// Select `index` without carrying field values from the previous variant.
    pub(crate) fn select_raw(&self, index: usize) {
        self.selected.maybe_update(|current| {
            let changed = index != *current;
            if changed {
                *current = index;
            }
            changed
        });
    }

    /// The selected variant's args, in order (empty for a unit variant),
    /// tracked like a signal's `get`.
    #[must_use]
    pub fn args(&self) -> Vec<Arg> {
        let index = self.selected.get();
        self.variants
            .with_value(|variants| variants[index].1.clone())
    }

    /// The selected variant's arg called `name`, if it has one.
    #[must_use]
    pub fn arg(&self, name: &str) -> Option<Arg> {
        let index = self.selected.get();
        self.variants
            .with_value(|variants| find_arg(&variants[index].1, name))
    }

    /// Every variant's name and args, in order.
    pub(crate) fn variants(&self) -> Vec<(&'static str, Vec<Arg>)> {
        self.variants.get_value()
    }
}

fn can_carry_args(src: &[Arg], dst: &[Arg]) -> bool {
    src.len() == dst.len() && src.iter().zip(dst).all(|(a, b)| can_carry(a, b))
}

fn can_carry(src: &Arg, dst: &Arg) -> bool {
    if src.name() != dst.name() || src.switch().is_some() != dst.switch().is_some() {
        return false;
    }
    match (src.control(), dst.control()) {
        (ArgControl::Bool(_), ArgControl::Bool(_))
        | (ArgControl::Num(_), ArgControl::Num(_))
        | (ArgControl::Text(_), ArgControl::Text(_))
        | (ArgControl::Bounded(_), ArgControl::Bounded(_))
        | (ArgControl::Color(_), ArgControl::Color(_)) => true,
        (ArgControl::Group(a), ArgControl::Group(b)) => can_carry_args(&a.args(), &b.args()),
        (ArgControl::Variant(a), ArgControl::Variant(b)) => a.variants.with_value(|av| {
            b.variants.with_value(|bv| {
                av.len() == bv.len()
                    && av
                        .iter()
                        .zip(bv.iter())
                        .all(|((al, aa), (bl, ba))| al == bl && can_carry_args(aa, ba))
            })
        }),
        _ => false,
    }
}

fn carry_args(src: &[Arg], dst: &[Arg]) {
    for (a, b) in src.iter().zip(dst) {
        carry_arg(a, b);
    }
}

fn carry_arg(src: &Arg, dst: &Arg) {
    if let (Some(a), Some(b)) = (src.switch(), dst.switch()) {
        b.set(a.get_untracked());
    }
    match (src.control(), dst.control()) {
        (ArgControl::Bool(a), ArgControl::Bool(b)) => b.set(a.get_untracked()),
        (ArgControl::Num(a), ArgControl::Num(b)) => b.set(a.get_untracked()),
        (ArgControl::Text(a), ArgControl::Text(b)) => b.set(a.get_untracked()),
        (ArgControl::Bounded(a), ArgControl::Bounded(b)) => {
            let from = a.get_untracked();
            b.maybe_update(|to| {
                let carries = from.same_range(*to) || from.unbounded() || to.unbounded();
                carries && to.set(from.value)
            });
        }
        (ArgControl::Color(a), ArgControl::Color(b)) => b.set(a.get_untracked()),
        (ArgControl::Group(a), ArgControl::Group(b)) => carry_args(&a.args(), &b.args()),
        (ArgControl::Variant(a), ArgControl::Variant(b)) => {
            let index = a.selected.get_untracked();
            b.select_raw(index);
            a.variants.with_value(|av| {
                b.variants
                    .with_value(|bv| carry_args(&av[index].1, &bv[index].1));
            });
        }
        _ => {}
    }
}

/// The args of a group, such as one per field of a struct that derives
/// [`StoryArg`](trait@StoryArg).
#[derive(Clone, Copy)]
pub struct GroupControl {
    args: StoredValue<Vec<Arg>>,
}

impl GroupControl {
    /// The group's args, in order.
    #[must_use]
    pub fn args(&self) -> Vec<Arg> {
        self.args.get_value()
    }

    /// The arg called `name`, if the group has one.
    #[must_use]
    pub fn arg(&self, name: &str) -> Option<Arg> {
        self.args.with_value(|args| find_arg(args, name))
    }
}

/// A list's items and the buttons that add and remove them, whatever the
/// `Vec`'s item type. A list is the controls of a `Vec` arg: one group per
/// item, named by its place (`tabs[0]`).
#[derive(Clone, Copy)]
pub struct ListControl {
    items: Signal<Vec<Arg>>,
    add: Callback<()>,
    remove: Callback<usize>,
}

impl ListControl {
    /// One group per item, in order, each named by its place (`tabs[0]`),
    /// tracked like a signal's `get`.
    #[must_use]
    pub fn items(&self) -> Vec<Arg> {
        self.items.get()
    }

    /// Append an item at the struct's seed.
    pub fn add(&self) {
        self.add.run(());
    }

    /// Take out the item at `index`. An index past the last item is ignored.
    pub fn remove(&self, index: usize) {
        self.remove.run(index);
    }
}

/// A choice control's options and selection, whatever the [`Choice`]'s `T`.
#[derive(Clone, Copy)]
pub struct ChoiceControl {
    labels: StoredValue<Vec<String>>,
    selected: Signal<usize>,
    select: Callback<usize>,
}

impl ChoiceControl {
    /// Each option's label, in order.
    #[must_use]
    pub fn labels(&self) -> Vec<String> {
        self.labels.get_value()
    }

    /// The selected option's index, tracked like a signal's `get`.
    #[must_use]
    pub fn selected(&self) -> usize {
        self.selected.get()
    }

    /// Select the option at `index`. An index past the last option is
    /// ignored.
    pub fn select(&self, index: usize) {
        self.select.run(index);
    }
}

/// One of a fixed list of labelled values, drawn as a `<select>`. The story
/// attribute gives the list, and the first option starts selected.
///
/// ```
/// use leptos::prelude::*;
/// use theoria::{Choice, story};
///
/// #[story(
///     build = Choice::new(["dev", "0.13.0", "0.14.0"]).selected("0.14.0"),
///     font = Choice::labelled([("Serif", "Georgia, serif"), ("Sans", "system-ui, sans-serif")]),
/// )]
/// fn bar(build: Signal<Choice<&'static str>>, font: Choice<&'static str>) -> impl IntoView {
///     view! { <p style:font-family=font.value()>{move || build.get().value()}</p> }
/// }
/// ```
///
/// A `Choice` arg with no list in the attribute does not compile.
///
/// A struct arg's code shows a `Choice` field as its selected value's
/// `Debug`. Where that is not the code a site writes, as a `fn`'s address or
/// a derived enum's bare variant is not, build the list with
/// [`Choice::coded`], whose labels are that code:
///
/// ```
/// use theoria::Choice;
///
/// fn html() {}
/// fn text() {}
/// let passed_as = Choice::coded([("Code::html", html as fn()), ("Code::text", text)]);
/// assert_eq!(format!("{passed_as:?}"), "Code::html");
/// ```
#[derive(Clone, PartialEq)]
pub struct Choice<T> {
    options: Vec<(String, T)>,
    selected: usize,
    /// Whether each label is the code a site writes its value as.
    coded: bool,
}

impl<T> Choice<T> {
    /// Values that are their own labels.
    ///
    /// # Panics
    ///
    /// If `values` is empty.
    #[must_use]
    pub fn new(values: impl IntoIterator<Item = T>) -> Self
    where
        T: ToString,
    {
        Self::labelled(values.into_iter().map(|value| (value.to_string(), value)))
    }

    /// Values under labels of their own, as `(label, value)`.
    ///
    /// # Panics
    ///
    /// If `options` is empty.
    #[must_use]
    pub fn labelled<L: Into<String>>(options: impl IntoIterator<Item = (L, T)>) -> Self {
        let options: Vec<_> = options
            .into_iter()
            .map(|(label, value)| (label.into(), value))
            .collect();
        assert!(!options.is_empty(), "a Choice needs at least one option");
        Self {
            options,
            selected: 0,
            coded: false,
        }
    }

    /// Values under labels that are the code a site writes them as, as
    /// `(code, value)`, for values whose `Debug` is not that code. A struct
    /// arg's code shows the selected label.
    ///
    /// # Panics
    ///
    /// If `options` is empty.
    #[must_use]
    pub fn coded<L: Into<String>>(options: impl IntoIterator<Item = (L, T)>) -> Self {
        Self {
            coded: true,
            ..Self::labelled(options)
        }
    }

    /// Start at the option labelled `label`, not the first.
    ///
    /// # Panics
    ///
    /// If no option has that label.
    #[must_use]
    pub fn selected(mut self, label: &str) -> Self {
        self.selected = self
            .options
            .iter()
            .position(|(l, _)| l == label)
            .unwrap_or_else(|| panic!("Choice has no option labelled {label:?}"));
        self
    }

    /// The selected option's value.
    #[must_use]
    pub fn value(&self) -> T
    where
        T: Clone,
    {
        self.options[self.selected].1.clone()
    }

    /// Whether selecting `index` changed the selection. An index past the
    /// last option changes nothing.
    fn select(&mut self, index: usize) -> bool {
        let changed = index < self.options.len() && index != self.selected;
        if changed {
            self.selected = index;
        }
        changed
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for Choice<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (label, value) = &self.options[self.selected];
        if self.coded {
            f.write_str(label)
        } else {
            value.fmt(f)
        }
    }
}

/// Any CSS color, as text, drawn as a text field beside a swatch, a small
/// patch filled with the color, which opens the browser's color picker.
///
/// ```
/// use leptos::prelude::*;
/// use theoria::{Color, story};
///
/// #[story(ink = "rgb(36 56 50 / 0.8)")]
/// fn ink(ink: Signal<Color>) -> impl IntoView {
///     view! { <p style:color=move || ink.get().to_string()>"Ink"</p> }
/// }
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Color(String);

impl Color {
    /// The color as written, such as `#243832` or `rgb(36 56 50 / 0.8)`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Color {
    fn from(text: &str) -> Self {
        Self(text.to_string())
    }
}

impl std::fmt::Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A number with optional bounds and step, drawn as a number input and,
/// with both bounds, a slider: a bar whose handle is dragged from one bound
/// to the other. The value stays within the bounds and on a step, counted
/// from the minimum.
///
/// ```
/// use leptos::prelude::*;
/// use theoria::{Bounded, story};
///
/// #[story(radius = Bounded::new(0.25).min(0.0).max(1.0).step(0.0625))]
/// fn corner(radius: Signal<Bounded>) -> impl IntoView {
///     view! { <div style:border-radius=move || format!("{}rem", radius.get().value()) /> }
/// }
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bounded {
    value: f64,
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
}

impl Bounded {
    /// A number with no bounds and no step, starting at `value`.
    #[must_use]
    pub fn new(value: f64) -> Self {
        Self {
            value,
            ..Self::default()
        }
    }

    /// Bound the number below by `min`, moving the value up to it if it is
    /// below.
    ///
    /// # Panics
    ///
    /// If `min` is not finite, or is above the maximum.
    #[must_use]
    pub fn min(self, min: f64) -> Self {
        Self {
            min: Some(min),
            ..self
        }
        .checked()
    }

    /// Bound the number above by `max`, moving the value down to it if it is
    /// above.
    ///
    /// # Panics
    ///
    /// If `max` is not finite, or is below the minimum.
    #[must_use]
    pub fn max(self, max: f64) -> Self {
        Self {
            max: Some(max),
            ..self
        }
        .checked()
    }

    fn checked(self) -> Self {
        if let Some(min) = self.min {
            assert!(min.is_finite(), "Bounded min {min} is not finite");
        }
        if let Some(max) = self.max {
            assert!(max.is_finite(), "Bounded max {max} is not finite");
        }
        if let (Some(min), Some(max)) = (self.min, self.max) {
            assert!(min <= max, "Bounded min {min} is above its max {max}");
        }
        self.with_value(self.value)
    }

    /// Keep the number on a step of `step`, counted from the minimum (or
    /// from zero, without one), moving the value to the nearest step within
    /// the bounds.
    ///
    /// # Panics
    ///
    /// If `step` is not a finite number above zero.
    #[must_use]
    pub fn step(self, step: f64) -> Self {
        assert!(
            step.is_finite() && step > 0.0,
            "Bounded step {step} is not above zero"
        );
        Self {
            step: Some(step),
            ..self
        }
        .checked()
    }

    /// The number, within the bounds and on a step.
    #[must_use]
    pub fn value(self) -> f64 {
        self.value
    }

    /// Whether moving to `value` changed the arg, so an edit that lands where
    /// it already is does not run the story again.
    fn set(&mut self, value: f64) -> bool {
        let next = self.with_value(value);
        let changed = next != *self;
        *self = next;
        changed
    }

    /// The same bounds and step at `value`, clamped and snapped as an edit
    /// in the control is.
    ///
    /// ```
    /// use theoria::Bounded;
    ///
    /// let radius = Bounded::new(1.0).min(0.0).max(2.0).step(0.125);
    /// assert_eq!(
    ///     radius.with_value(0.3),
    ///     Bounded::new(0.25).min(0.0).max(2.0).step(0.125),
    /// );
    /// assert_eq!(radius.with_value(5.0).value(), 2.0);
    /// ```
    #[must_use]
    pub fn with_value(self, value: f64) -> Self {
        Self {
            value: self.snap(self.clamp(value)),
            ..self
        }
    }

    /// `value` must already be within the bounds.
    fn snap(self, value: f64) -> f64 {
        let Some(step) = self.step else {
            return value;
        };
        let base = self.min.unwrap_or(0.0);
        let places = decimals(step).max(decimals(base));
        // Adding zero turns the `-0.0` a sum can round to into `0.0`.
        let at = |steps: f64| round_to(base + steps * step, places) + 0.0;
        let steps = ((value - base) / step).round();
        let nearest = at(steps);
        match self.max {
            Some(max) if nearest > max + self.noise(max) => at(steps - 1.0),
            Some(max) => nearest.min(max),
            None => nearest,
        }
    }

    /// How far float noise can put the step at `value` from it: nothing when
    /// the step and the minimum are whole, since their sums are exact.
    fn noise(self, value: f64) -> f64 {
        let base = self.min.unwrap_or(0.0);
        match self.step {
            Some(step) if step.fract() != 0.0 || base.fract() != 0.0 => {
                4.0 * f64::EPSILON * value.abs().max(base.abs())
            }
            _ => 0.0,
        }
    }

    /// Whether `self` and `other` have the same bounds and step.
    fn same_range(self, other: Self) -> bool {
        (self.min, self.max, self.step) == (other.min, other.max, other.step)
    }

    fn unbounded(self) -> bool {
        self.same_range(Self::new(0.0))
    }

    fn clamp(self, value: f64) -> f64 {
        let value = self.min.map_or(value, |min| value.max(min));
        self.max.map_or(value, |max| value.min(max))
    }
}

/// The digits `value` prints after its decimal point.
fn decimals(value: f64) -> usize {
    let text = value.to_string();
    text.find('.').map_or(0, |point| text.len() - point - 1)
}

/// `value` to `places` decimals, which takes the float noise off a sum of
/// decimal steps. Past what an `f64` holds there is nothing to take off.
fn round_to(value: f64, places: usize) -> f64 {
    match i32::try_from(places) {
        Ok(places) if places <= 15 => {
            let scale = 10f64.powi(places);
            (value * scale).round() / scale
        }
        _ => value,
    }
}

/// `description`, for the `kind` called `name`, which must have none yet.
fn described(
    kind: &str,
    name: &str,
    current: Option<&'static str>,
    description: &'static str,
) -> &'static str {
    assert!(
        current.is_none(),
        "{kind} {name:?} already has a description"
    );
    assert!(
        !description.trim().is_empty(),
        "{kind} {name:?} has a blank description"
    );
    description
}

/// The arg called `name` among `args`.
fn find_arg(args: &[Arg], name: &str) -> Option<Arg> {
    args.iter().find(|arg| arg.name == name).copied()
}

/// One arg of a story, an input to it that a person can change in the
/// gallery: its name, its type as the story wrote it, and its control.
#[derive(Clone, Copy)]
pub struct Arg {
    name: &'static str,
    ty: &'static str,
    control: ArgControl,
    reset: Callback<()>,
    /// `None` for a group or a list, whose args each have their own.
    resets: Option<Trigger>,
    description: Option<&'static str>,
    label: Option<&'static str>,
    switch: Option<RwSignal<bool>>,
    code: Option<Signal<String>>,
    rows: Option<u16>,
}

impl Arg {
    /// An arg over `signal`, with the control its type picks. The value the
    /// signal holds now is the arg's default, which [`Arg::reset`] puts back.
    ///
    /// ```
    /// use leptos::prelude::*;
    /// use theoria::{Arg, ArgControl};
    ///
    /// # Owner::new().with(|| {
    /// let width = RwSignal::new(12.0);
    /// let arg = Arg::new("width", "f64", width);
    /// assert!(matches!(arg.control(), ArgControl::Num(_)));
    /// # });
    /// ```
    #[must_use]
    pub fn new<V: __private::Leaf>(
        name: &'static str,
        ty: &'static str,
        signal: RwSignal<V>,
    ) -> Self {
        let start = signal.get_untracked();
        let resets = Trigger::new();
        let reset = Callback::new(move |()| {
            signal.maybe_update(|value| {
                let edited = !value.same(&start);
                if edited {
                    *value = start.clone();
                }
                edited
            });
            resets.notify();
        });
        Self {
            name,
            ty,
            control: V::control(signal),
            reset,
            resets: Some(resets),
            description: None,
            label: None,
            switch: None,
            code: None,
            rows: None,
        }
    }

    /// A group: an arg over `args`, drawn as their controls together under
    /// its name, whose reset puts each of them back.
    ///
    /// ```
    /// use leptos::prelude::*;
    /// use theoria::{Arg, ArgControl};
    ///
    /// # Owner::new().with(|| {
    /// let size = Arg::group("size", "Size", vec![
    ///     Arg::new("width", "f64", RwSignal::new(12.0)),
    ///     Arg::new("depth", "f64", RwSignal::new(30.0)),
    /// ]);
    /// let ArgControl::Group(fields) = size.control() else { unreachable!() };
    /// let names: Vec<_> = fields.args().iter().map(Arg::name).collect();
    /// assert_eq!(names, ["width", "depth"]);
    /// # });
    /// ```
    ///
    /// # Panics
    ///
    /// If `args` is empty, or two of them share a name.
    #[must_use]
    pub fn group(name: &'static str, ty: &'static str, args: Vec<Arg>) -> Self {
        assert!(!args.is_empty(), "arg group {name:?} has no args");
        for (i, arg) in args.iter().enumerate() {
            assert!(
                args[..i].iter().all(|earlier| earlier.name != arg.name),
                "arg group {name:?} has two args named {:?}",
                arg.name
            );
        }
        let args = StoredValue::new(args);
        let reset = Callback::new(move |()| {
            args.with_value(|args| args.iter().for_each(Arg::reset));
        });
        Self::of_args(name, ty, ArgControl::Group(GroupControl { args }), reset)
    }

    /// An arg over other args, which `reset` puts back.
    fn of_args(
        name: &'static str,
        ty: &'static str,
        control: ArgControl,
        reset: Callback<()>,
    ) -> Self {
        Self {
            name,
            ty,
            control,
            reset,
            resets: None,
            description: None,
            label: None,
            switch: None,
            code: None,
            rows: None,
        }
    }

    /// The arg, with `on` as its switch, whose value now is the one a
    /// reset puts back.
    pub(crate) fn switched(mut self, on: RwSignal<bool>) -> Self {
        let switch = Arg::new(self.name, "bool", on);
        let rest = self.reset;
        self.switch = Some(on);
        self.reset = Callback::new(move |()| {
            switch.reset();
            rest.run(());
        });
        self
    }

    /// Give the arg a Markdown description, shown with its control.
    ///
    /// # Panics
    ///
    /// If the arg already has a description, or if `description` is blank.
    #[must_use]
    pub fn with_description(mut self, description: &'static str) -> Self {
        self.description = Some(described("arg", self.name, self.description, description));
        self
    }

    /// Give the arg a display name shown in place of [`Arg::name`] in the
    /// panel while keeping [`Arg::name`] unchanged.
    ///
    /// ```
    /// use leptos::prelude::*;
    /// use theoria::Arg;
    ///
    /// # Owner::new().with(|| {
    /// let arg = Arg::new("0", "String", RwSignal::new(String::new())).with_label("code");
    /// assert_eq!(arg.name(), "0");
    /// assert_eq!(arg.label(), Some("code"));
    /// # });
    /// ```
    ///
    /// # Panics
    ///
    /// If the arg already has a label, or if `label` is blank.
    #[must_use]
    pub fn with_label(mut self, label: &'static str) -> Self {
        assert!(
            self.label.is_none(),
            "arg {:?} already has a label",
            self.name
        );
        assert!(
            !label.trim().is_empty(),
            "arg {:?} has a blank label",
            self.name
        );
        self.label = Some(label);
        self
    }

    /// The display name shown in place of [`Arg::name`] in the panel, if any.
    #[must_use]
    pub fn label(&self) -> Option<&'static str> {
        self.label
    }

    /// The parameter's name (without `r#`), or the field's.
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// As the story wrote it (`Signal<f64>`), shown beside the arg's name.
    #[must_use]
    pub fn ty(&self) -> &'static str {
        self.ty
    }

    /// The control the arg's type picked, holding the signal it edits.
    #[must_use]
    pub fn control(&self) -> ArgControl {
        self.control
    }

    /// The arg's switch, the checkbox in its heading that turns it on and
    /// off, for an arg that can be off: an `Option` of a struct, which is
    /// `None` while it is off.
    #[must_use]
    pub fn switch(&self) -> Option<RwSignal<bool>> {
        self.switch
    }

    /// How many lines its box shows, for a text field marked
    /// `#[story_arg(lines)]`, which the panel draws as a box of several
    /// lines; `None` for a box of one.
    #[must_use]
    pub fn rows(&self) -> Option<u16> {
        self.rows
    }

    /// The arg, drawn as a box of `rows` lines.
    fn with_rows(mut self, rows: u16) -> Self {
        self.rows = Some(rows);
        self
    }

    /// The Markdown description, if any: a field's doc comment, for an arg
    /// that `#[derive(StoryArg)]` made.
    #[must_use]
    pub fn description(&self) -> Option<&'static str> {
        self.description
    }

    /// The arg, showing `value` as its [`__private::Code`] writes it.
    pub(crate) fn showing<T: __private::Code + Send + Sync + 'static>(
        mut self,
        value: Signal<T>,
    ) -> Self {
        self.code = Some(Signal::derive(move || {
            value.with(|value| format!("{:#?}", __private::AsCode(value)))
        }));
        self
    }

    /// The arg's value as code, for a struct arg that is not a field of
    /// another.
    pub(crate) fn code(&self) -> Option<Signal<String>> {
        self.code
    }

    /// Put the arg back to its default.
    pub fn reset(&self) {
        self.reset.run(());
    }

    /// Track the arg's resets, edited or not, for a control that is not
    /// bound to the arg's signal.
    pub(crate) fn track_reset(&self) {
        if let Some(resets) = self.resets {
            resets.track();
        }
        match self.control {
            ArgControl::Group(group) => group
                .args
                .with_value(|args| args.iter().for_each(Arg::track_reset)),
            ArgControl::Variant(variant) => variant.variants.with_value(|variants| {
                for (_, args) in variants {
                    args.iter().for_each(Arg::track_reset);
                }
            }),
            _ => {}
        }
    }
}

/// What `#[story]` and `#[derive(StoryArg)]` expand to. Not part of the
/// stable API.
#[doc(hidden)]
pub mod __private {
    use std::collections::HashSet;
    use std::ops::RangeInclusive;
    use std::sync::{LazyLock, Mutex, PoisonError};

    pub use leptos::prelude::Signal;
    use leptos::prelude::*;

    use super::{Arg, ArgControl, Bounded, Color};

    /// Logs panics to the browser console from the first story on, ahead of
    /// the hook the page already has, since every story is built before
    /// `Stories::mount` runs. `#[story]` calls it ahead of the args, whose
    /// values can panic.
    pub fn log_panics() {
        // Only on wasm, as in `Stories::mount`.
        #[cfg(all(feature = "csr", target_arch = "wasm32"))]
        {
            static LOGGING: std::sync::Once = std::sync::Once::new();
            // A panic JavaScript caught leaves the thread panicking, where
            // changing the hook panics.
            if !std::thread::panicking() {
                LOGGING.call_once(|| {
                    let earlier = std::panic::take_hook();
                    std::panic::set_hook(Box::new(move |info| {
                        super::log_to_console(info);
                        earlier(info);
                    }));
                });
            }
        }
    }

    pub trait Sealed {}

    /// A story arg that is its own value, which is what a `Signal` arg holds.
    /// The supertraits repeat `Value`'s bounds, which rustc does not carry
    /// over through `Value = Self`.
    #[diagnostic::on_unimplemented(
        message = "`Signal<{Self}>` cannot be a #[story] arg",
        label = "no control for a signal of this type",
        note = "a Signal arg holds a bool, f64, String, Bounded, Color, or Choice, a struct or enum that derives StoryArg, a pair `(A, B)`, or an `Option` or a `Vec` of one"
    )]
    pub trait Signalable: super::StoryArg<Value = Self> + Clone + Send + Sync + 'static {}

    /// A story arg that builds its controls without an explicit per-arg seed.
    pub trait Plain: Signalable {
        /// The arg's value, read from its controls, and the arg.
        fn arg(name: &'static str, ty: &'static str, start: Self) -> (Signal<Self>, Arg);

        /// Move each `range(..)` field within to the nearest number its slider
        /// holds.
        fn settle(&mut self) {}
    }

    /// A pair `(A, B)`, or an `Option` or `Vec` of one, whose tuple fields can
    /// carry display names given by `fields = ("first", "second")` in
    /// `#[story(...)]`.
    #[diagnostic::on_unimplemented(
        message = "`fields = (...)` is for a pair `(A, B)`, or an `Option` or a `Vec` of one, not `{Self}`",
        label = "not a pair, `Option` of a pair, or `Vec` of pairs"
    )]
    pub trait PairArg: Plain {
        fn arg_with_fields(
            name: &'static str,
            ty: &'static str,
            start: Self,
            fields: (&'static str, &'static str),
        ) -> (Signal<Self>, Arg);
    }

    /// An `Option<T>` or `Vec<T>` arg whose seed is given per arg via
    /// `seed = <expr>` in `#[story(...)]`, without requiring `T: Seeded`.
    #[diagnostic::on_unimplemented(
        message = "`seed = ...` is for an `Option` or a `Vec` arg, not `{Self}`",
        label = "not an `Option` or `Vec` of a StoryArg struct, enum, or pair"
    )]
    pub trait SeedArg: Signalable {
        type Seed: Clone + Send + Sync + 'static;

        fn arg_with_seed(
            name: &'static str,
            ty: &'static str,
            start: Self,
            seed: Self::Seed,
        ) -> (Signal<Self>, Arg);
    }

    /// An `Option<(A, B)>` or `Vec<(A, B)>` arg given both `seed = <expr>` and
    /// `fields = ("first", "second")` in `#[story(...)]`.
    #[diagnostic::on_unimplemented(
        message = "`seed = ...` with `fields = (...)` is for an `Option` or a `Vec` of pairs `(A, B)`, not `{Self}`",
        label = "not an `Option` or `Vec` of pairs"
    )]
    pub trait SeedPairArg: SeedArg {
        fn arg_with_seed_and_fields(
            name: &'static str,
            ty: &'static str,
            start: Self,
            seed: Self::Seed,
            fields: (&'static str, &'static str),
        ) -> (Signal<Self>, Arg);
    }

    /// A value one control edits.
    pub trait Leaf: Clone + Send + Sync + 'static {
        fn control(signal: RwSignal<Self>) -> ArgControl;

        /// Whether the control would show `self` and `other` the same.
        fn same(&self, other: &Self) -> bool;
    }

    /// The arg over one signal and its control.
    pub fn leaf<T: Leaf>(name: &'static str, ty: &'static str, start: T) -> (Signal<T>, Arg) {
        let signal = RwSignal::new(start);
        (signal.into(), Arg::new(name, ty, signal))
    }

    /// A type a field of a struct that derives `StoryArg` can have.
    #[diagnostic::on_unimplemented(
        message = "a field of type `{Self}` has no control",
        label = "no control for this field's type",
        note = "a StoryArg field is a bool, f64, String, &'static str, Bounded, Color, or Choice, a struct or enum that derives StoryArg, a pair `(A, B)`, or an `Option` or a `Vec` of one with a seed, or an integer with `#[story_arg(range(..))]`; `#[story_arg(skip)]` keeps its value"
    )]
    pub trait Field: Sized + Send + Sync + 'static {
        fn field(name: &'static str, ty: &'static str, start: Self) -> (Signal<Self>, Arg);

        /// [`Plain::settle`], for a type that has it.
        fn settle(&mut self) {}
    }

    impl<T: Plain> Field for T {
        fn field(name: &'static str, ty: &'static str, start: Self) -> (Signal<Self>, Arg) {
            let (value, arg) = T::arg(name, ty, start);
            (value, Arg { code: None, ..arg })
        }

        fn settle(&mut self) {
            Plain::settle(self);
        }
    }

    impl Field for &'static str {
        fn field(name: &'static str, ty: &'static str, start: Self) -> (Signal<Self>, Arg) {
            let text = RwSignal::new(start.to_string());
            (interned(text, String::as_str), Arg::new(name, ty, text))
        }
    }

    /// A field `#[story_arg(color)]` draws as a color.
    #[diagnostic::on_unimplemented(
        message = "`#[story_arg(color)]` is for a `&'static str` field, not `{Self}`",
        label = "not a `&'static str`",
        note = "a `Color` field is drawn as a color without the option"
    )]
    pub trait ColorField: Sized + Send + Sync + 'static {
        fn color_field(name: &'static str, ty: &'static str, start: Self) -> (Signal<Self>, Arg);
    }

    impl ColorField for &'static str {
        fn color_field(name: &'static str, ty: &'static str, start: Self) -> (Signal<Self>, Arg) {
            let color = RwSignal::new(Color::from(start));
            (interned(color, Color::as_str), Arg::new(name, ty, color))
        }
    }

    /// A field `#[story_arg(length(..))]` draws as a number in a unit.
    #[diagnostic::on_unimplemented(
        message = "`#[story_arg(length(..))]` is for a `&'static str` field, not `{Self}`",
        label = "not a `&'static str`",
        note = "a `Bounded` field is drawn as a number without the option"
    )]
    pub trait LengthField: Sized + Send + Sync + 'static {
        /// `bounds` is the number's bounds and step, at any value.
        fn length_field(
            name: &'static str,
            ty: &'static str,
            start: Self,
            bounds: Bounded,
            unit: &'static str,
        ) -> (Signal<Self>, Arg);
    }

    impl LengthField for &'static str {
        fn length_field(
            name: &'static str,
            ty: &'static str,
            start: Self,
            bounds: Bounded,
            unit: &'static str,
        ) -> (Signal<Self>, Arg) {
            let Some(first) = start
                .strip_suffix(unit)
                .and_then(|number| number.parse::<f64>().ok())
                .filter(|number| number.is_finite())
                .map(|number| (number, bounds.with_value(number)))
                .filter(|(number, first)| first.value().total_cmp(number).is_eq())
                .map(|(_, first)| first)
            else {
                return <&'static str as Field>::field(name, ty, start);
            };
            let number = RwSignal::new(first);
            let text = Memo::new(move |_| {
                let now = number.get();
                if now == first {
                    start
                } else {
                    intern(&format!("{}{unit}", now.value()))
                }
            });
            (text.into(), Arg::new(name, ty, number))
        }
    }

    /// A number `#[story_arg(range(..))]` draws as a slider, which holds an
    /// `f64`.
    #[diagnostic::on_unimplemented(
        message = "`#[story_arg(range(..))]` is for an `f64` or integer field, not `{Self}`",
        label = "not an `f64` or an integer",
        note = "a `Bounded` field takes its range from its value"
    )]
    pub trait Number: Code + Copy + Send + Sync + 'static {
        /// The least step between two values, if there is one.
        const STEP: Option<f64>;

        fn to_f64(self) -> f64;

        /// `value` as this type, which for an integer is a whole number.
        fn from_f64(value: f64) -> Self;

        /// The field `range` bounds, which has to hold `start`.
        fn range_field(
            name: &'static str,
            ty: &'static str,
            start: Self,
            range: RangeInclusive<Self>,
            step: Option<Self>,
        ) -> (Signal<Self>, Arg) {
            // Adding zero turns `-0.0` into `0.0`.
            let value = start.to_f64() + 0.0;
            let held = slider(name, &range, step).with_value(value);
            let holds = (held.value - value).abs() <= held.noise(value);
            assert!(
                holds,
                "`{name}` starts at {value}, which a slider over {}..={}{} cannot hold",
                range.start().to_f64(),
                range.end().to_f64(),
                step.map(|step| format!(" in steps of {}", step.to_f64()))
                    .unwrap_or_default(),
            );
            let number = RwSignal::new(Bounded { value, ..held });
            (
                Signal::derive(move || Self::from_f64(number.get().value())),
                Arg::new(name, ty, number),
            )
        }

        /// Move to the nearest number its slider holds.
        fn range_settle(&mut self, name: &str, range: RangeInclusive<Self>, step: Option<Self>) {
            let held = slider(name, &range, step).with_value((*self).to_f64());
            *self = Self::from_f64(held.value());
        }
    }

    impl Number for f64 {
        const STEP: Option<f64> = None;

        fn to_f64(self) -> f64 {
            self
        }

        fn from_f64(value: f64) -> Self {
            value
        }
    }

    macro_rules! whole_number {
        ($($ty:ty),*) => {$(
            impl Code for $ty {
                fn fmt_code(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    std::fmt::Debug::fmt(self, f)
                }
            }

            #[allow(
                clippy::cast_lossless,
                clippy::cast_possible_truncation,
                clippy::cast_precision_loss,
                clippy::cast_sign_loss,
                reason = "one body for every integer, whose slider keeps it in a range of its own"
            )]
            impl Number for $ty {
                const STEP: Option<f64> = Some(1.0);

                fn to_f64(self) -> f64 {
                    self as f64
                }

                fn from_f64(value: f64) -> Self {
                    value as Self
                }
            }
        )*};
    }

    whole_number!(
        u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize
    );

    /// 2^53: an `f64` holds every whole number below it, and not the one after.
    const WHOLE: f64 = 9_007_199_254_740_992.0;

    /// The number a slider over `range` holds, at the one nearest zero.
    fn slider<T: Number>(name: &str, range: &RangeInclusive<T>, step: Option<T>) -> Bounded {
        let (min, max) = (range.start().to_f64(), range.end().to_f64());
        assert!(min <= max, "`{name}`'s range {min}..={max} is empty");
        assert!(
            min.is_finite() && max.is_finite(),
            "`{name}`'s range {min}..={max} has no end"
        );
        assert!(
            T::STEP.is_none() || min.abs().max(max.abs()).max(max - min) < WHOLE,
            "`{name}`'s range reaches or spans 2^53, where a slider starts to skip whole numbers"
        );
        let bounds = Bounded::new(0.0).min(min).max(max);
        match step.map(T::to_f64).or(T::STEP) {
            Some(step) => {
                assert!(
                    step.is_finite(),
                    "`{name}`'s step {step} is not a finite number"
                );
                assert!(step > 0.0, "`{name}`'s step {step} is not above zero");
                bounds.step(step)
            }
            None => bounds,
        }
    }

    /// A field `#[story_arg(lines)]` draws as a box of several lines.
    #[diagnostic::on_unimplemented(
        message = "`#[story_arg(lines)]` is for a `String` or `&'static str` field, not `{Self}`",
        label = "not a `String` or `&'static str`"
    )]
    pub trait LinesField {}

    impl LinesField for String {}
    impl LinesField for &'static str {}

    /// The text field `T` makes, drawn as a box of `rows` lines.
    pub fn lines_field<T: Field + LinesField>(
        name: &'static str,
        ty: &'static str,
        start: T,
        rows: u16,
    ) -> (Signal<T>, Arg) {
        let (value, arg) = T::field(name, ty, start);
        (value, arg.with_rows(rows))
    }

    /// The text `signal` holds, interned once per edit.
    fn interned<L: Send + Sync + 'static>(
        signal: RwSignal<L>,
        text: fn(&L) -> &str,
    ) -> Signal<&'static str> {
        Memo::new(move |_| signal.with(|value| intern(text(value)))).into()
    }

    /// The struct's value, read from its fields' signals, and the group of
    /// their args.
    pub fn group<T: Struct + Send + Sync + 'static>(
        name: &'static str,
        ty: &'static str,
        args: Vec<Arg>,
        value: impl Fn() -> T + Send + Sync + 'static,
    ) -> (Signal<T>, Arg) {
        let value = Signal::derive(value);
        (value, Arg::group(name, ty, args).showing(value))
    }

    /// The enum's value, read from the selected variant and its fields'
    /// signals, and the variant control over them.
    pub fn variant<T: Struct + Send + Sync + 'static>(
        name: &'static str,
        ty: &'static str,
        start: usize,
        variants: Vec<(&'static str, Vec<Arg>)>,
        value: impl Fn(usize) -> T + Send + Sync + 'static,
    ) -> (Signal<T>, Arg) {
        let selected = RwSignal::new(start);
        let stored = StoredValue::new(variants);
        let control = super::VariantControl {
            variants: stored,
            selected,
        };
        let reset = Callback::new(move |()| {
            control.select_raw(start);
            stored.with_value(|variants| {
                for (_, args) in variants {
                    args.iter().for_each(Arg::reset);
                }
            });
        });
        let value = Signal::derive(move || value(selected.get()));
        let arg = Arg::of_args(name, ty, ArgControl::Variant(control), reset);
        (value, arg.showing(value))
    }

    /// How a value is shown in the panel's Copy box. Matches `{:#?}` for most
    /// leaves, structs, and `Option`, formats `String` as
    /// `String::from("...")` and `Vec` as `vec![...]`, and lets derived enums
    /// qualify their variant names without touching the user's `Debug`.
    pub trait Code {
        fn fmt_code(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result;
    }

    /// Formats a [`Code`] value through [`std::fmt::Debug`], so `debug_struct`,
    /// `debug_tuple`, and `debug_list` format nested values through `Code`
    /// with standard `{:#?}` indentation.
    pub struct AsCode<'a, T: Code + ?Sized>(pub &'a T);

    impl<T: Code + ?Sized> std::fmt::Debug for AsCode<'_, T> {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            self.0.fmt_code(f)
        }
    }

    impl Code for &'static str {
        fn fmt_code(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            std::fmt::Debug::fmt(self, f)
        }
    }

    impl<T: Code> Code for Option<T> {
        fn fmt_code(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Some(value) => f.debug_tuple("Some").field(&AsCode(value)).finish(),
                None => f.write_str("None"),
            }
        }
    }

    impl<T: Code> Code for Vec<T> {
        fn fmt_code(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("vec!")?;
            f.debug_list().entries(self.iter().map(AsCode)).finish()
        }
    }

    impl<A: Code, B: Code> Code for (A, B) {
        fn fmt_code(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_tuple("")
                .field(&AsCode(&self.0))
                .field(&AsCode(&self.1))
                .finish()
        }
    }

    /// Strips module paths from `std::any::type_name` so generated field and
    /// list-item type labels read like source types (`(&str, Code)`).
    pub(super) fn short_type_name(full: &str) -> String {
        let mut out = String::with_capacity(full.len());
        let mut path_start = None;
        for (i, ch) in full.char_indices() {
            if ch.is_alphanumeric() || ch == '_' || ch == ':' {
                path_start.get_or_insert(i);
            } else {
                if let Some(start) = path_start.take() {
                    let segment = &full[start..i];
                    out.push_str(segment.rsplit("::").next().unwrap_or(segment));
                }
                out.push(ch);
            }
        }
        if let Some(start) = path_start {
            let segment = &full[start..];
            out.push_str(segment.rsplit("::").next().unwrap_or(segment));
        }
        out
    }

    pub(super) fn type_label<T>() -> &'static str {
        intern(&short_type_name(std::any::type_name::<T>()))
    }

    /// A struct or enum that derives `StoryArg`, or a pair `(A, B)`, which an
    /// `Option` or a `Vec` can hold, and whose value the panel shows as
    /// [`Code`] writes it.
    #[diagnostic::on_unimplemented(
        message = "an `Option` or a `Vec` of `{Self}` has no control",
        label = "not a struct or enum that derives StoryArg, or a pair",
        note = "an `Option` or a `Vec` arg or field holds a struct or enum that derives StoryArg, or a pair `(A, B)`"
    )]
    pub trait Struct: std::fmt::Debug + Code {
        /// The type's name, which each item of a list of it shows as its type.
        fn label() -> &'static str;
    }

    /// A struct or enum with `#[story_arg(seed = ...)]`, which an `Option` of
    /// it starts its fields at when it starts at `None`, and a `Vec` of it
    /// starts an item it adds at.
    #[diagnostic::on_unimplemented(
        message = "an `Option` or a `Vec` of `{Self}` needs a seed for its fields",
        label = "`{Self}` has no seed",
        note = "give the type #[story_arg(seed = ...)], or pass `seed = ...` on the arg in #[story(...)]"
    )]
    pub trait Seeded: Sized {
        fn seed() -> Self;
    }

    impl Seeded for &'static str {
        fn seed() -> Self {
            Default::default()
        }
    }

    impl<T: Struct + Seeded + Plain> Seeded for Option<T> {
        #[allow(
            clippy::default_trait_access,
            reason = "matches cargo-mutants' Default::default() replacement"
        )]
        fn seed() -> Self {
            Default::default()
        }
    }

    impl<T: Struct + Seeded + Plain> Seeded for Vec<T> {
        #[allow(
            clippy::default_trait_access,
            reason = "matches cargo-mutants' Default::default() replacement"
        )]
        fn seed() -> Self {
            Default::default()
        }
    }

    impl<A: Seeded, B: Seeded> Seeded for (A, B) {
        fn seed() -> Self {
            (A::seed(), B::seed())
        }
    }

    pub fn read<T: Clone + Send + Sync + 'static>(signal: Signal<T>) -> T {
        signal.get()
    }

    /// `text`, kept for good the first time it is seen, so a field edited
    /// back and forth leaks each text once.
    pub fn intern(text: &str) -> &'static str {
        static TEXTS: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(Mutex::default);
        let mut texts = TEXTS.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(kept) = texts.get(text) {
            return kept;
        }
        let kept: &'static str = Box::leak(text.into());
        texts.insert(kept);
        kept
    }
}

/// A type a `#[story]` parameter can have: `bool`, `f64`, `String`,
/// [`Bounded`], [`Color`], [`Choice`], a struct or enum that derives
/// `StoryArg`, a pair `(A, B)` of field types, an `Option` or a `Vec` of one
/// with a seed, or a `Signal` of one, which hands the body the arg's signal,
/// not its value.
///
/// ```
/// use leptos::prelude::*;
/// use theoria::story;
///
/// #[story(label = "Ink", size = 12.0)]
/// fn swatch(label: Signal<String>, bold: bool, size: leptos::prelude::Signal<f64>) -> impl IntoView {
///     view! { <b class:bold=bold data-size=move || size.get()>{move || label.get()}</b> }
/// }
/// ```
///
/// Any other type is a compile error at the parameter.
///
/// A struct that derives `StoryArg` (and `Clone` and `Debug`) is one arg with
/// a control per field, picked by the field's type as a parameter's is, with
/// `&'static str` a text box. Each field's doc comment is shown with its
/// control, and the arg's value is shown under them as `{:#?}` writes it
/// (a [`Choice`] field as its selected option), with a button that copies it. `#[story_arg(color)]` makes a `&'static str` field a color, and
/// on the struct makes every field written `&'static str` one.
/// `#[story_arg(length(min = 0, max = 2, step = 0.125, unit = "rem"))]`
/// makes a `&'static str` field a number in that unit, a slider when it has
/// both bounds, and gives the story the number with the unit after it
/// (`"0.5rem"`); every key but `unit` is optional. The story gets its start
/// text as written until the number is edited. A field that starts in
/// another unit (`"4px"`), or at a number the slider cannot hold (outside
/// the bounds or off the step), is a text box.
/// `#[story_arg(range(2.0..=6.0, step = 0.25))]` makes an `f64` or integer
/// field a slider over that range, which can be any `RangeInclusive` of the
/// field's type, such as a `const` of the struct's own (`Self::POST`). The
/// step is optional, and 1 for an integer.
/// `#[story_arg(lines)]` makes a `String` or `&'static str` field a box four
/// lines tall, or as many as `#[story_arg(lines = 8)]` says, that keeps the
/// newlines typed or pasted into it. An edited
/// `&'static str` is leaked once per distinct text. A field whose type
/// derives `StoryArg` too is a group of its own fields, under the field's
/// name. An `Option` of such a struct, as a field or a parameter, is the
/// same group with a switch: off is `None`, and on again brings back the
/// fields as they were left. The struct needs `#[story_arg(seed = ...)]`
/// too, which is where the fields start when the arg starts at `None`.
///
/// ```
/// use leptos::prelude::*;
/// use theoria::{StoryArg, story};
///
/// #[derive(Clone, Debug, StoryArg)]
/// #[story_arg(color, seed = Palette { paper: "#0d1117", ink: "#e6edf3" })]
/// struct Palette {
///     paper: &'static str,
///     ink: &'static str,
/// }
///
/// #[story(dark = None)]
/// fn page(dark: Signal<Option<Palette>>) -> impl IntoView {
///     view! { <main style:background=move || dark.get().map(|dark| dark.paper)>"Hello"</main> }
/// }
/// ```
///
/// A struct without `Debug`, a seed whose type does not match the struct, an
/// `Option` of a struct with no seed, or an `Option` of a non-struct type does
/// not compile.
///
/// A `Vec` of such a struct, as a field or a parameter, is a list: a group
/// of its fields per item, named by its place (`tabs[0]`), each with a
/// Remove button, and an Add button that appends an item at the struct's
/// seed. A reset puts back the items the list started with.
///
/// ```
/// use leptos::prelude::*;
/// use theoria::{StoryArg, story};
///
/// #[derive(Clone, Debug, StoryArg)]
/// #[story_arg(seed = Tab { label: "New", code: "" })]
/// struct Tab {
///     label: &'static str,
///     #[story_arg(lines)]
///     code: &'static str,
/// }
///
/// #[story(tabs = vec![Tab { label: "Rust", code: "fn main() {\n}" }])]
/// fn code_tabs(tabs: Signal<Vec<Tab>>) -> impl IntoView {
///     view! { <p>{move || tabs.get().len()}</p> }
/// }
/// ```
///
/// A `Vec` of a struct with no seed or of an unsupported element type does not
/// compile.
///
/// An enum that derives `StoryArg` (and `Clone` and `Debug`) is a menu of
/// its variants followed by the chosen variant's fields, with unit, tuple,
/// and struct variants supported. Fields of any variant other than the
/// start one begin at `Default::default()`, with each `range(..)` field in
/// them, nested ones too, at the number nearest that its slider holds.
/// Switching between variants
/// whose fields match in name, switch presence, and control kind carries
/// the old variant's values across (except `Vec` list fields, and a number
/// with other bounds or another step, so each keeps its own), while
/// switching across different shapes leaves each variant's fields in place.
/// The Copy text qualifies each variant with the enum's name (`Code::Html(..)`).
///
/// ```
/// use leptos::prelude::*;
/// use theoria::{StoryArg, story};
///
/// #[derive(Clone, Debug, StoryArg)]
/// #[story_arg(seed = Code::Plain)]
/// enum Code {
///     Plain,
///     Text(#[story_arg(lines)] String),
///     Html(String),
/// }
///
/// #[story(code = Code::Text("cargo test".into()))]
/// fn snippet(code: Signal<Code>) -> impl IntoView {
///     view! { <pre>{move || format!("{:?}", code.get())}</pre> }
/// }
/// ```
///
/// An enum variant whose field type does not implement `Default` does not
/// compile.
///
/// ```
/// use leptos::prelude::*;
/// use theoria::{StoryArg, story};
///
/// /// One axis of a variable font.
/// #[derive(Clone, Debug, StoryArg)]
/// enum Axis {
///     Weight(#[story_arg(range(100..=900))] u16),
///     Slant(#[story_arg(range(-15.0..=0.0, step = 0.5))] f64),
/// }
///
/// #[story(axis = Axis::Weight(450))]
/// fn wordmark(axis: Signal<Axis>) -> impl IntoView {
///     let settings = move || match axis.get() {
///         Axis::Weight(weight) => format!("'wght' {weight}"),
///         Axis::Slant(slant) => format!("'slnt' {slant}"),
///     };
///     view! { <b style:font-variation-settings=settings>"pyle"</b> }
/// }
/// ```
///
/// # Panics
///
/// A story whose arg has a `range(..)` field panics when it is built if the
/// field starts at a number the slider cannot hold (outside the range or off
/// the step), or if the range is empty or unbounded, an integer's range
/// reaches or spans 2^53, or the step is not finite and above zero. The
/// message names the field. An item a `Vec` arg's Add makes from its seed is
/// checked when Add is clicked.
///
/// A pair `(A, B)` of field types (such as `(&'static str, Code)`) is a group
/// of two controls named `"0"` and `"1"`, as a parameter or a field, and its
/// Copy text formats as a tuple. Pass `fields = ("label", "code")` on the arg
/// in `#[story(...)]` to show display names in place of those indices (`label`, `code`)
/// while keeping `"0"` and `"1"` as the fields' names; tuple enum variant
/// fields take `#[story_arg(name = "code")]` for the same display name. An
/// `Option` or `Vec` arg can also take `seed = <value>` in `#[story(...)]` to
/// supply its own seed (what Add appends, or where an `Option` starts from
/// `None`) without requiring `#[story_arg(seed = ...)]` on the element type:
///
/// ```
/// use leptos::prelude::*;
/// use theoria::{StoryArg, story};
///
/// #[derive(Clone, Debug, StoryArg)]
/// enum Code {
///     Plain,
///     Text(#[story_arg(name = "code", lines)] String),
/// }
///
/// #[story(
///     tabs(
///         default = vec![("Shell", Code::Text("cargo test".into()))],
///         seed = ("New tab", Code::Text("fn main() {}".into())),
///         fields = ("label", "code"),
///     )
/// )]
/// fn code_tabs(tabs: Signal<Vec<(&'static str, Code)>>) -> impl IntoView {
///     view! { <p>{move || tabs.get().len()}</p> }
/// }
/// ```
///
/// Passing `fields = (...)` on a non-pair, `seed = ...` on a non-collection or
/// with the wrong type, or omitting a seed on a `Vec` of pairs does not
/// compile.
///
/// ```
/// use leptos::prelude::*;
/// use theoria::{StoryArg, story};
///
/// #[derive(Clone, Debug, StoryArg)]
/// struct Theme {
///     /// The page's background.
///     #[story_arg(color)]
///     paper: &'static str,
///     font: &'static str,
///     #[story_arg(length(min = 0, max = 2, step = 0.125, unit = "rem"))]
///     radius: &'static str,
///     #[story_arg(skip)]
///     version: u32,
/// }
///
/// const THEME: Theme = Theme {
///     paper: "#f6f1e7",
///     font: "Georgia, serif",
///     radius: "0.25rem",
///     version: 2,
/// };
///
/// #[story(theme = THEME)]
/// fn page(theme: Signal<Theme>) -> impl IntoView {
///     view! { <main style:background=move || theme.get().paper>"Hello"</main> }
/// }
/// ```
///
/// `#[story_arg(skip)]` keeps a field at its default with no control; an
/// unsupported field type without it, `length(..)` or `color` on a non-`&'static
/// str` field, or `lines` on a non-text field is a compile error at the field.
///
/// `#[story_arg(copy = path)]` on a derived struct or enum replaces the default
/// `{:#?}` Copy text with a `fn(&Self) -> String` formatter (and composes when
/// the type sits inside a tuple, `Option`, `Vec`, or outer struct). Return an
/// expression a trailing `,` can follow (use `/* ... */` rather than a trailing
/// `//` line comment so outer lists, tuples, and structs stay valid Rust):
///
/// ```
/// use leptos::prelude::*;
/// use theoria::{StoryArg, story};
///
/// #[derive(Clone, Debug, StoryArg)]
/// #[story_arg(copy = format_snippet)]
/// struct Snippet {
///     #[story_arg(lines)]
///     code: String,
/// }
///
/// fn format_snippet(snippet: &Snippet) -> String {
///     format!("Code::text({:?})", snippet.code)
/// }
///
/// #[story(snippet = Snippet { code: "cargo test".into() })]
/// fn preview(snippet: Signal<Snippet>) -> impl IntoView {
///     view! { <pre>{move || snippet.get().code}</pre> }
/// }
///
/// Owner::new().with(|| {
///     let story = preview();
///     assert_eq!(story.controls().arg("snippet").code(), "Code::text(\"cargo test\")");
/// });
/// ```
///
/// A formatter whose signature is not `fn(&Self) -> String` does not compile.
///
/// Implement it outside theoria with the derive. The traits the derive
/// implements are hidden and not stable API, and the trait's method is the
/// `#[story]` macro's to call.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be a #[story] arg",
    label = "no control for this type",
    note = "a #[story] arg is a bool, f64, String, Bounded, Color, or Choice, a struct or enum that derives StoryArg, a pair `(A, B)`, an `Option` or a `Vec` of one with a seed, or a `Signal` of one (not an `RwSignal`)"
)]
pub trait StoryArg: Sized + __private::Sealed {
    /// What the arg's control edits.
    type Value: Clone + Send + Sync + 'static;

    /// What a default in the story attribute is written as.
    type Init: Into<Self::Value>;

    #[doc(hidden)]
    fn bind(signal: Signal<Self::Value>) -> Self;
}

macro_rules! value_arg {
    ($ty:ty, init: $init:ty, control: $variant:ident) => {
        impl __private::Code for $ty {
            fn fmt_code(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                std::fmt::Debug::fmt(self, f)
            }
        }
        value_arg!(@common $ty, init: $init, control: $variant);
    };
    (@common $ty:ty, init: $init:ty, control: $variant:ident) => {
        impl __private::Sealed for $ty {}

        impl __private::Leaf for $ty {
            fn control(signal: RwSignal<$ty>) -> ArgControl {
                ArgControl::$variant(signal)
            }

            #[allow(
                clippy::float_cmp,
                reason = "a reset asks whether the arg still holds its exact default"
            )]
            fn same(&self, other: &Self) -> bool {
                self == other
            }
        }

        impl __private::Seeded for $ty {
            fn seed() -> Self {
                Self::default()
            }
        }

        impl __private::Signalable for $ty {}

        impl __private::Plain for $ty {
            fn arg(name: &'static str, ty: &'static str, start: Self) -> (Signal<Self>, Arg) {
                __private::leaf(name, ty, start)
            }
        }

        impl StoryArg for $ty {
            type Value = $ty;
            type Init = $init;

            fn bind(signal: Signal<$ty>) -> Self {
                signal.get()
            }
        }
    };
}

value_arg!(bool, init: bool, control: Bool);
value_arg!(f64, init: f64, control: Num);
impl __private::Code for String {
    fn fmt_code(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "String::from({self:?})")
    }
}
value_arg!(@common String, init: &'static str, control: Text);
value_arg!(Bounded, init: Bounded, control: Bounded);
value_arg!(Color, init: &'static str, control: Color);

impl<T> __private::Sealed for Choice<T> {}
impl<T: std::fmt::Debug> __private::Code for Choice<T> {
    fn fmt_code(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self, f)
    }
}
impl<T: Clone + Send + Sync + 'static> __private::Leaf for Choice<T> {
    fn control(signal: RwSignal<Self>) -> ArgControl {
        let labels = signal.with_untracked(|choice| {
            choice
                .options
                .iter()
                .map(|(label, _)| label.clone())
                .collect()
        });
        ArgControl::Choice(ChoiceControl {
            labels: StoredValue::new(labels),
            selected: Signal::derive(move || signal.with(|choice| choice.selected)),
            select: Callback::new(move |index: usize| {
                signal.maybe_update(|choice| choice.select(index));
            }),
        })
    }

    /// The options never change, so the selection is all there is to show.
    fn same(&self, other: &Self) -> bool {
        self.selected == other.selected
    }
}

impl<T: Clone + Send + Sync + 'static> __private::Signalable for Choice<T> {}

impl<T: Clone + Send + Sync + 'static> __private::Plain for Choice<T> {
    fn arg(name: &'static str, ty: &'static str, start: Self) -> (Signal<Self>, Arg) {
        __private::leaf(name, ty, start)
    }
}

impl<T: Clone + Send + Sync + 'static> StoryArg for Choice<T> {
    type Value = Self;
    type Init = Self;

    fn bind(signal: Signal<Self>) -> Self {
        signal.get()
    }
}

fn option_arg<T: __private::Struct + Clone + Send + Sync + 'static>(
    name: &'static str,
    ty: &'static str,
    start: Option<T>,
    seed: impl FnOnce() -> T,
    build: impl FnOnce(&'static str, &'static str, T) -> (Signal<T>, Arg),
) -> (Signal<Option<T>>, Arg) {
    let on = RwSignal::new(start.is_some());
    let (fields, group) = build(name, ty, start.unwrap_or_else(seed));
    let value = Signal::derive(move || on.get().then(|| fields.get()));
    (value, group.switched(on).showing(value))
}

fn vec_arg<T: __private::Struct + Clone + Send + Sync + 'static>(
    name: &'static str,
    ty: &'static str,
    start: Vec<T>,
    seed: impl Fn() -> T + Send + Sync + 'static,
    build: impl Fn(&'static str, &'static str, T) -> (Signal<T>, Arg) + Send + Sync + 'static,
) -> (Signal<Vec<T>>, Arg) {
    // A click runs under the panel's owner, which a redraw disposes, so
    // an item is made under one the list keeps.
    let owner = Owner::new();
    let item = move |value: T| {
        owner.with(|| {
            let (value, arg) = build(name, T::label(), value);
            (value, Arg { code: None, ..arg })
        })
    };
    let first: Vec<_> = start.into_iter().map(&item).collect();
    let items = RwSignal::new(first.clone());
    let value = Signal::derive(move || {
        items.with(|items| items.iter().map(|(value, _)| value.get()).collect())
    });
    let control = ListControl {
        items: Signal::derive(move || {
            items.with(|items| {
                items
                    .iter()
                    .enumerate()
                    .map(|(index, (_, arg))| Arg {
                        name: __private::intern(&format!("{name}[{index}]")),
                        ..*arg
                    })
                    .collect()
            })
        }),
        add: Callback::new(move |()| {
            let next = item(seed());
            items.update(|items| items.push(next));
        }),
        remove: Callback::new(move |index: usize| {
            items.maybe_update(|items| {
                let there = index < items.len();
                if there {
                    items.remove(index);
                }
                there
            });
        }),
    };
    let reset = Callback::new(move |()| {
        items.maybe_update(|items| {
            let edited = items
                .iter()
                .map(|(now, _)| now)
                .ne(first.iter().map(|(was, _)| was));
            if edited {
                items.clone_from(&first);
            }
            edited
        });
        for (_, arg) in &first {
            arg.reset();
        }
    });
    let arg = Arg::of_args(name, ty, ArgControl::List(control), reset);
    (value, arg.showing(value))
}

fn pair_arg<A, B>(
    name: &'static str,
    ty: &'static str,
    start: (A, B),
    labels: Option<(&'static str, &'static str)>,
) -> (Signal<(A, B)>, Arg)
where
    A: __private::Field + std::fmt::Debug + __private::Code + Clone,
    B: __private::Field + std::fmt::Debug + __private::Code + Clone,
{
    let (first, mut first_arg) = A::field("0", __private::type_label::<A>(), start.0);
    let (second, mut second_arg) = B::field("1", __private::type_label::<B>(), start.1);
    if let Some((first_label, second_label)) = labels {
        first_arg = first_arg.with_label(first_label);
        second_arg = second_arg.with_label(second_label);
    }
    __private::group(name, ty, vec![first_arg, second_arg], move || {
        (first.get(), second.get())
    })
}

impl<T: __private::Struct + __private::Plain> __private::Sealed for Option<T> {}

impl<T: __private::Struct + __private::Plain> __private::Signalable for Option<T> {}

impl<T: __private::Struct + __private::Seeded + __private::Plain> __private::Plain for Option<T> {
    fn arg(name: &'static str, ty: &'static str, start: Self) -> (Signal<Self>, Arg) {
        option_arg(name, ty, start, T::seed, T::arg)
    }

    fn settle(&mut self) {
        if let Some(item) = self {
            __private::Plain::settle(item);
        }
    }
}

impl<T: __private::Struct + __private::Plain> __private::SeedArg for Option<T> {
    type Seed = T;

    fn arg_with_seed(
        name: &'static str,
        ty: &'static str,
        start: Self,
        seed: Self::Seed,
    ) -> (Signal<Self>, Arg) {
        option_arg(name, ty, start, move || seed, T::arg)
    }
}

impl<T: __private::Struct + __private::Plain> StoryArg for Option<T> {
    type Value = Self;
    type Init = Self;

    fn bind(signal: Signal<Self>) -> Self {
        signal.get()
    }
}

impl<T: __private::Struct + __private::Plain> __private::Sealed for Vec<T> {}

impl<T: __private::Struct + __private::Plain> __private::Signalable for Vec<T> {}

impl<T: __private::Struct + __private::Seeded + __private::Plain> __private::Plain for Vec<T> {
    fn arg(name: &'static str, ty: &'static str, start: Self) -> (Signal<Self>, Arg) {
        vec_arg(name, ty, start, T::seed, T::arg)
    }

    fn settle(&mut self) {
        for item in self {
            __private::Plain::settle(item);
        }
    }
}

impl<T: __private::Struct + __private::Plain> __private::SeedArg for Vec<T> {
    type Seed = T;

    fn arg_with_seed(
        name: &'static str,
        ty: &'static str,
        start: Self,
        seed: Self::Seed,
    ) -> (Signal<Self>, Arg) {
        vec_arg(name, ty, start, move || seed.clone(), T::arg)
    }
}

impl<T: __private::Struct + __private::Plain> StoryArg for Vec<T> {
    type Value = Self;
    type Init = Self;

    fn bind(signal: Signal<Self>) -> Self {
        signal.get()
    }
}

impl<A, B> __private::Sealed for (A, B)
where
    A: __private::Field + std::fmt::Debug + __private::Code + Clone,
    B: __private::Field + std::fmt::Debug + __private::Code + Clone,
{
}

impl<A, B> __private::Signalable for (A, B)
where
    A: __private::Field + std::fmt::Debug + __private::Code + Clone,
    B: __private::Field + std::fmt::Debug + __private::Code + Clone,
{
}

impl<A, B> __private::Struct for (A, B)
where
    A: std::fmt::Debug + __private::Code,
    B: std::fmt::Debug + __private::Code,
{
    fn label() -> &'static str {
        __private::type_label::<Self>()
    }
}

impl<A, B> __private::Plain for (A, B)
where
    A: __private::Field + std::fmt::Debug + __private::Code + Clone,
    B: __private::Field + std::fmt::Debug + __private::Code + Clone,
{
    fn arg(name: &'static str, ty: &'static str, start: Self) -> (Signal<Self>, Arg) {
        pair_arg(name, ty, start, None)
    }

    fn settle(&mut self) {
        __private::Field::settle(&mut self.0);
        __private::Field::settle(&mut self.1);
    }
}

impl<A, B> StoryArg for (A, B)
where
    A: __private::Field + std::fmt::Debug + __private::Code + Clone,
    B: __private::Field + std::fmt::Debug + __private::Code + Clone,
{
    type Value = Self;
    type Init = Self;

    fn bind(signal: Signal<Self>) -> Self {
        signal.get()
    }
}

impl<A, B> __private::PairArg for (A, B)
where
    A: __private::Field + std::fmt::Debug + __private::Code + Clone,
    B: __private::Field + std::fmt::Debug + __private::Code + Clone,
{
    fn arg_with_fields(
        name: &'static str,
        ty: &'static str,
        start: Self,
        fields: (&'static str, &'static str),
    ) -> (Signal<Self>, Arg) {
        pair_arg(name, ty, start, Some(fields))
    }
}

impl<A, B> __private::PairArg for Option<(A, B)>
where
    (A, B): __private::Struct + __private::Seeded + __private::PairArg,
{
    fn arg_with_fields(
        name: &'static str,
        ty: &'static str,
        start: Self,
        fields: (&'static str, &'static str),
    ) -> (Signal<Self>, Arg) {
        option_arg(
            name,
            ty,
            start,
            <(A, B) as __private::Seeded>::seed,
            |n, t, v| <(A, B) as __private::PairArg>::arg_with_fields(n, t, v, fields),
        )
    }
}

impl<A, B> __private::PairArg for Vec<(A, B)>
where
    (A, B): __private::Struct + __private::Seeded + __private::PairArg,
{
    fn arg_with_fields(
        name: &'static str,
        ty: &'static str,
        start: Self,
        fields: (&'static str, &'static str),
    ) -> (Signal<Self>, Arg) {
        vec_arg(
            name,
            ty,
            start,
            <(A, B) as __private::Seeded>::seed,
            move |n, t, v| <(A, B) as __private::PairArg>::arg_with_fields(n, t, v, fields),
        )
    }
}

impl<A, B> __private::SeedPairArg for Option<(A, B)>
where
    (A, B): __private::Struct + __private::PairArg,
{
    fn arg_with_seed_and_fields(
        name: &'static str,
        ty: &'static str,
        start: Self,
        seed: Self::Seed,
        fields: (&'static str, &'static str),
    ) -> (Signal<Self>, Arg) {
        option_arg(
            name,
            ty,
            start,
            move || seed,
            |n, t, v| <(A, B) as __private::PairArg>::arg_with_fields(n, t, v, fields),
        )
    }
}

impl<A, B> __private::SeedPairArg for Vec<(A, B)>
where
    (A, B): __private::Struct + __private::PairArg,
{
    fn arg_with_seed_and_fields(
        name: &'static str,
        ty: &'static str,
        start: Self,
        seed: Self::Seed,
        fields: (&'static str, &'static str),
    ) -> (Signal<Self>, Arg) {
        vec_arg(
            name,
            ty,
            start,
            move || seed.clone(),
            move |n, t, v| <(A, B) as __private::PairArg>::arg_with_fields(n, t, v, fields),
        )
    }
}

impl<T: __private::Signalable> __private::Sealed for Signal<T> {}

impl<T: __private::Signalable> StoryArg for Signal<T> {
    type Value = T;
    type Init = T::Init;

    fn bind(signal: Signal<T>) -> Self {
        signal
    }
}

/// One named preview of a component in the gallery, with args a person
/// can change.
pub struct Story {
    name: &'static str,
    // `Send + Sync`: Leptos 0.8's reactive closures (the stage re-renders when
    // the selection changes) require their captures to be thread-safe.
    body: Box<dyn Fn() -> AnyView + Send + Sync>,
    /// Editable args ("knobs"), in declaration order. Empty for plain stories.
    args: Vec<Arg>,
    /// The story body source, which the gallery's panel shows.
    source: Option<&'static str>,
    /// A Markdown description, for the gallery's panel.
    description: Option<&'static str>,
}

impl Story {
    /// Build a plain story from a name and a closure that produces the view.
    ///
    /// ```
    /// use leptos::prelude::*;
    /// use theoria::Story;
    ///
    /// let story = Story::new("Buttons/Primary", || view! { <button>"Save"</button> });
    /// assert_eq!(story.name(), "Buttons/Primary");
    /// assert!(story.args().is_empty());
    /// assert_eq!(story.source(), None);
    /// ```
    pub fn new<F, V>(name: &'static str, view_fn: F) -> Self
    where
        F: Fn() -> V + Send + Sync + 'static,
        V: IntoView + 'static,
    {
        __private::log_panics();
        Self {
            name,
            body: Box::new(move || view_fn().into_any()),
            args: Vec::new(),
            source: None,
            description: None,
        }
    }

    /// Constructor used by the `#[story]` macro — carries args, source, and the
    /// description. Not part of the stable API.
    #[doc(hidden)]
    pub fn __from_macro<F>(
        name: &'static str,
        view_fn: F,
        args: Vec<Arg>,
        source: &'static str,
        description: Option<&'static str>,
    ) -> Self
    where
        F: Fn() -> AnyView + Send + Sync + 'static,
    {
        Self {
            name,
            body: Box::new(view_fn),
            args,
            source: Some(source),
            description,
        }
    }

    /// Give the story a Markdown description, for the gallery's panel.
    ///
    /// ```
    /// use theoria::Story;
    ///
    /// let story = Story::new("Version bar/Without the manifest", || "0.13.0")
    ///     .with_description("What the bar shows when the manifest is **missing**.");
    /// assert_eq!(
    ///     story.description(),
    ///     Some("What the bar shows when the manifest is **missing**.")
    /// );
    /// ```
    ///
    /// # Panics
    ///
    /// If the story already has a description (a `#[story]` function's doc
    /// comment is one), or if `description` is blank.
    #[must_use]
    pub fn with_description(mut self, description: &'static str) -> Self {
        self.description = Some(described("story", self.name, self.description, description));
        self
    }

    /// The story's display name (a `/`-delimited path; see the sidebar tree).
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The story's body, drawn with its args' current values. Call it inside
    /// a reactive `Owner`, such as the one a leptotes `dom` closure runs
    /// in. A test can set an arg and draw the story, to check what the arg
    /// feeds:
    ///
    /// ```
    /// use leptos::prelude::*;
    /// use theoria::{ArgControl, Color, story};
    ///
    /// #[story(ink = "#243832")]
    /// fn swatch(ink: Signal<Color>) -> impl IntoView {
    ///     view! { <p style:color=move || ink.get().to_string()>"Ink"</p> }
    /// }
    ///
    /// let dom = leptotes::dom(|| {
    ///     let story = swatch();
    ///     let ArgControl::Color(ink) = story.arg("ink").unwrap().control() else {
    ///         panic!("`ink` did not get the color control");
    ///     };
    ///     ink.set(Color::from("rebeccapurple"));
    ///     story.view()
    /// });
    /// assert_eq!(dom.find("p").attr("style"), Some("color:rebeccapurple;"));
    /// ```
    #[must_use]
    pub fn view(&self) -> AnyView {
        (self.body)()
    }

    /// A handle to the story's controls for tests that edit plain-value `T`
    /// args before calling [`Story::view`]. For `Signal<T>` args, prefer
    /// [`Story::view_after`], which takes the view before running the edits.
    #[must_use]
    pub fn controls(&self) -> testing::Controls<'_> {
        testing::Controls::new(self)
    }

    /// The story's body, drawn after `edits` edits its `Signal<T>` controls.
    /// Takes [`Story::view`] before running `edits`, so a story that reads a
    /// signal once at build time fails a wiring test instead of seeing the
    /// edited value. For a story with plain-value `T` parameters (which
    /// `view()` reads when the body runs), edit through [`Story::controls`]
    /// before calling [`Story::view`].
    ///
    /// ```
    /// use leptos::prelude::*;
    /// use theoria::{Color, story};
    ///
    /// #[story(ink = "#243832")]
    /// fn swatch(ink: Signal<Color>) -> impl IntoView {
    ///     view! { <p style:color=move || ink.get().to_string()>"Ink"</p> }
    /// }
    ///
    /// let dom = leptotes::dom(|| {
    ///     swatch().view_after(|c| {
    ///         c.arg("ink").set_color("rebeccapurple");
    ///     })
    /// });
    /// assert_eq!(dom.find("p").attr("style"), Some("color:rebeccapurple;"));
    /// ```
    #[must_use]
    pub fn view_after(&self, edits: impl FnOnce(&testing::Controls<'_>)) -> AnyView {
        let view = self.view();
        let controls = self.controls();
        edits(&controls);
        view
    }

    /// The editable args ("knobs"), in declaration order.
    #[must_use]
    pub fn args(&self) -> &[Arg] {
        &self.args
    }

    /// The arg called `name`, if the story has one.
    #[must_use]
    pub fn arg(&self, name: &str) -> Option<Arg> {
        find_arg(&self.args, name)
    }

    /// The captured body source, if any, which the gallery's panel shows.
    #[must_use]
    pub fn source(&self) -> Option<&'static str> {
        self.source
    }

    /// The Markdown description, if any, for the gallery's panel.
    #[must_use]
    pub fn description(&self) -> Option<&'static str> {
        self.description
    }
}

/// The stories a crate shows in its gallery, as its aggregator returns them.
///
/// The app `theoria serve` generates calls [`Stories::gallery`] on the
/// aggregator's value, so it mounts the `Gallery` of the same theoria the
/// stories were built with, wherever that theoria comes from.
///
/// ```
/// use theoria::{Stories, Story};
///
/// pub fn all_stories() -> Stories {
///     vec![Story::new("Greeting", || "hello")].into()
/// }
/// ```
#[derive(Default)]
pub struct Stories(Vec<Story>);

impl Stories {
    /// The gallery (sidebar, stage, and panel) over these stories.
    pub fn gallery(self) -> impl IntoView {
        view! { <Gallery stories=self.0 /> }
    }

    /// Mount the gallery on the page's `<body>`, declare its `theoria` layer
    /// ahead of the page's stylesheets ([`Gallery`] says why), and log any
    /// panic to the browser console. It is all the app `theoria serve`
    /// generates does.
    ///
    /// It is behind `csr` so that a stories crate whose `csr` feature does
    /// not enable theoria's fails to build, where it would otherwise run
    /// without the URL and `localStorage` code that keep the selected story.
    #[cfg(feature = "csr")]
    pub fn mount(self) {
        // Off wasm the JavaScript calls in the hook would panic inside it,
        // aborting with no message; the default hook prints to stderr there.
        #[cfg(target_arch = "wasm32")]
        {
            std::panic::set_hook(Box::new(log_to_console));
            declare_layer_first();
        }
        leptos::mount::mount_to_body(move || self.gallery());
    }
}

/// Puts `@layer theoria;` first in the page's `<head>`, so `theoria` is the
/// lowest layer whatever the page's stylesheets declare.
#[cfg(all(feature = "csr", target_arch = "wasm32"))]
fn declare_layer_first() {
    if let Some(head) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.head())
    {
        head.insert_adjacent_html("afterbegin", "<style>@layer theoria;</style>")
            .ok();
    }
}

/// Logs a panic to the browser console with the JavaScript stack that reached
/// it.
#[cfg(all(feature = "csr", target_arch = "wasm32"))]
fn log_to_console(info: &std::panic::PanicHookInfo) {
    let stack = stack_with_frames(100);
    // The trailing blank lines keep Safari's devtools from rewriting the
    // stack's Rust frames (console_error_panic_hook's issue #7).
    web_sys::console::error_1(&format!("{info}\n\nStack:\n\n{stack}\n\n").into());
}

/// The JavaScript stack here, keeping up to `frames` frames where the engine
/// limits them (V8 keeps 10 by default, which the panic machinery fills before
/// the story's own code).
///
/// The limit is read and written through `Reflect`, so an engine without it
/// is left alone and a frozen `Error` is not an exception.
#[cfg(all(feature = "csr", target_arch = "wasm32"))]
fn stack_with_frames(frames: u32) -> String {
    use js_sys::Reflect;
    let error_type = js_sys::Error::new("").constructor();
    let key = js_sys::JsString::from("stackTraceLimit");
    let limit = Reflect::get(&error_type, &key)
        .ok()
        .filter(|limit| limit.as_f64().is_some());
    if limit.is_some() {
        Reflect::set(&error_type, &key, &frames.into()).ok();
    }
    let error = js_sys::Error::new("");
    if let Some(limit) = &limit {
        Reflect::set(&error_type, &key, limit).ok();
    }
    // `js_sys::Error` has no `stack` getter.
    Reflect::get(&error, &"stack".into())
        .ok()
        .and_then(|stack| stack.as_string())
        .unwrap_or_default()
}

impl From<Vec<Story>> for Stories {
    fn from(stories: Vec<Story>) -> Self {
        Self(stories)
    }
}

impl FromIterator<Story> for Stories {
    fn from_iter<I: IntoIterator<Item = Story>>(stories: I) -> Self {
        Self(stories.into_iter().collect())
    }
}

/// So per-module aggregators combine: `a().into_iter().chain(b()).collect()`.
impl IntoIterator for Stories {
    type Item = Story;
    type IntoIter = std::vec::IntoIter<Story>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl Extend<Story> for Stories {
    fn extend<I: IntoIterator<Item = Story>>(&mut self, stories: I) {
        self.0.extend(stories);
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod test_controls {
    use super::*;

    pub(super) fn group_control(arg: Arg) -> GroupControl {
        let ArgControl::Group(group) = arg.control() else {
            panic!("`{}` did not get a group of controls", arg.name());
        };
        group
    }

    pub(super) fn text_control(arg: Arg) -> RwSignal<String> {
        let ArgControl::Text(text) = arg.control() else {
            panic!("`{}` did not get a text control", arg.name());
        };
        text
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod story_tests {
    use super::*;

    #[test]
    #[should_panic(expected = r#"story "A" already has a description"#)]
    fn a_second_description_panics() {
        let _ = Story::new("A", || "a")
            .with_description("first")
            .with_description("second");
    }

    #[test]
    #[should_panic(expected = r#"story "A" has a blank description"#)]
    fn a_blank_description_panics() {
        let _ = Story::new("A", || "a").with_description(" \n");
    }

    #[test]
    fn view_draws_the_story_body() {
        let dom = leptotes::dom(|| Story::new("A", || view! { <p>"hi"</p> }).view());
        assert_eq!(dom.find("p").text(), "hi", "{dom}");
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod story_macro_tests {
    use super::*;

    /// A demo widget for the macro test.
    #[story(name = "Demo/Widget", active = true, width = 12.0)]
    fn widget(active: bool, width: f64, label: String) -> impl IntoView {
        // Reference each arg so the body genuinely depends on them.
        view! { <div data-active=active data-width=width>{label}</div> }
    }

    #[test]
    #[should_panic(expected = r#"story "Demo/Widget" already has a description"#)]
    fn a_story_with_a_doc_comment_takes_no_second_description() {
        Owner::new().with(|| {
            let _ = widget().with_description("again");
        });
    }

    #[test]
    fn a_name_in_the_attribute_is_the_storys_name() {
        Owner::new().with(|| assert_eq!(widget().name(), "Demo/Widget"));
    }

    #[test]
    fn the_doc_comment_is_the_storys_description() {
        Owner::new().with(|| {
            assert_eq!(
                widget().description(),
                Some("A demo widget for the macro test.")
            );
        });
    }

    #[test]
    fn each_parameter_is_an_arg_named_for_it_in_order() {
        Owner::new().with(|| {
            let story = widget();
            let names: Vec<_> = story.args().iter().map(Arg::name).collect();
            assert_eq!(names, ["active", "width", "label"]);
        });
    }

    #[test]
    fn each_parameter_gets_the_control_its_type_picks() {
        Owner::new().with(|| {
            let story = widget();
            let control = |name| arg(&story, name).control();
            assert!(matches!(control("active"), ArgControl::Bool(_)), "bool");
            assert!(matches!(control("width"), ArgControl::Num(_)), "f64");
            assert!(matches!(control("label"), ArgControl::Text(_)), "String");
        });
    }

    #[test]
    fn a_default_in_the_attribute_is_the_args_starting_value() {
        Owner::new().with(|| {
            let story = widget();
            let ArgControl::Bool(active) = arg(&story, "active").control() else {
                panic!("`active: bool` did not get the toggle");
            };
            assert!(active.get_untracked(), "`active` started off");
            assert_eq!(width_control(&story).get_untracked(), 12.0);
        });
    }

    #[test]
    fn an_arg_without_a_default_starts_at_its_types_default() {
        Owner::new().with(|| {
            let ArgControl::Text(label) = arg(&widget(), "label").control() else {
                panic!("`label: String` did not get the text control");
            };
            assert_eq!(label.get_untracked(), "");
        });
    }

    #[test]
    fn a_storys_source_is_its_body_as_written() {
        Owner::new().with(|| {
            assert_eq!(
                bounded_radius().source(),
                Some("view! { <p>{radius.value()}</p> }")
            );
        });
    }

    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    // Each static belongs to one test, so its contents hold when `cargo test`
    // runs the tests on parallel threads in one process.
    static VALUE_BODY_RUNS: AtomicUsize = AtomicUsize::new(0);
    static SIGNAL_BODY_RUNS: AtomicUsize = AtomicUsize::new(0);
    static HANDED_OVER: Mutex<Option<Signal<f64>>> = Mutex::new(None);
    static HANDED_OVER_PER_RUN: Mutex<Vec<Signal<f64>>> = Mutex::new(Vec::new());

    #[story(width = 1.0)]
    fn width_as_value(width: f64) -> impl IntoView {
        VALUE_BODY_RUNS.fetch_add(1, Ordering::SeqCst);
        view! { <p>{width}</p> }
    }

    #[story(width = 1.0)]
    fn width_as_signal(width: Signal<f64>) -> impl IntoView {
        SIGNAL_BODY_RUNS.fetch_add(1, Ordering::SeqCst);
        view! { <p>{move || width.get()}</p> }
    }

    #[story(width = 1.0)]
    fn width_handed_over(width: Signal<f64>) -> impl IntoView {
        *HANDED_OVER.lock().unwrap() = Some(width);
        view! { <p>{move || width.get()}</p> }
    }

    #[story(width = 1.0)]
    fn width_handed_over_per_run(width: Signal<f64>) -> impl IntoView {
        HANDED_OVER_PER_RUN.lock().unwrap().push(width);
        view! { <p>{move || width.get()}</p> }
    }

    #[story(width = "3".parse().unwrap(), on = Default::default())]
    fn inferred_defaults(width: f64, on: bool) -> impl IntoView {
        view! { <p data-on=on>{width}</p> }
    }

    #[story(label = "hi")]
    fn shouts(mut label: String) -> impl IntoView {
        label.push('!');
        view! { <p>{label}</p> }
    }

    fn arg(story: &Story, name: &str) -> Arg {
        story.arg(name).unwrap_or_else(|| {
            let names: Vec<_> = story.args().iter().map(Arg::name).collect();
            panic!("no arg named `{name}`; args: {names:?}")
        })
    }

    fn width_control(story: &Story) -> RwSignal<f64> {
        let width = arg(story, "width");
        let ArgControl::Num(signal) = width.control() else {
            panic!("`width: {}` did not get the number control", width.ty());
        };
        signal
    }

    /// Run the story's view in a memo, the way the gallery's stage runs it in
    /// a reactive closure, edit `width`, and read the memo again, which reruns
    /// the view only if the view read the arg.
    fn edit_the_arg_on_a_live_stage(story: Story) {
        let width = width_control(&story);
        let stage = Memo::new(move |_| drop(story.view()));
        stage.get();
        width.set(2.0);
        stage.get();
    }

    #[test]
    fn an_edit_to_a_value_arg_reruns_the_story_body() {
        Owner::new().with(|| edit_the_arg_on_a_live_stage(width_as_value()));
        assert_eq!(VALUE_BODY_RUNS.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn an_edit_to_a_signal_arg_leaves_the_story_body_alone() {
        Owner::new().with(|| edit_the_arg_on_a_live_stage(width_as_signal()));
        assert_eq!(SIGNAL_BODY_RUNS.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_signal_arg_is_the_signal_its_control_writes() {
        Owner::new().with(|| {
            let story = width_handed_over();
            let width = width_control(&story);
            drop(story.view());
            width.set(2.0);
            let handed_over = HANDED_OVER.lock().unwrap().expect("the body ran");
            assert_eq!(handed_over.get_untracked(), 2.0);
        });
    }

    // A signal made on each run would be disposed with the run that made it,
    // under a copy the body had handed to a timer or a task.
    #[test]
    fn a_signal_arg_is_the_same_signal_on_every_run() {
        Owner::new().with(|| {
            let story = width_handed_over_per_run();
            drop(story.view());
            drop(story.view());
            let runs = HANDED_OVER_PER_RUN.lock().unwrap();
            assert_eq!(runs.len(), 2, "the body ran twice");
            assert!(runs[0] == runs[1], "each run got its own signal");
        });
    }

    #[story(radius = Bounded::new(0.25).min(0.0).max(1.0))]
    fn bounded_radius(radius: Bounded) -> impl IntoView {
        view! { <p>{radius.value()}</p> }
    }

    #[story(ink = "#243832")]
    fn ink(ink: Color) -> impl IntoView {
        view! { <p>{ink.as_str().to_string()}</p> }
    }

    #[story(build = Choice::new(["dev", "0.13.0", "0.14.0"]).selected("0.13.0"))]
    fn build(build: Choice<&'static str>) -> impl IntoView {
        view! { <p>{build.value()}</p> }
    }

    fn choice_control(story: &Story, name: &str) -> ChoiceControl {
        let arg = arg(story, name);
        let ArgControl::Choice(control) = arg.control() else {
            panic!("`{name}: {}` did not get the choice control", arg.ty());
        };
        control
    }

    /// What the `build` story draws, after its control selects `pick`.
    fn build_drawn_after(pick: Option<usize>) -> String {
        leptotes::dom(|| {
            let story = build();
            if let Some(pick) = pick {
                choice_control(&story, "build").select(pick);
            }
            story.view()
        })
        .find("p")
        .text()
    }

    #[test]
    fn a_choice_arg_starts_at_the_option_its_attribute_selects() {
        assert_eq!(build_drawn_after(None), "0.13.0");
    }

    #[test]
    fn selecting_an_option_gives_the_story_its_value() {
        assert_eq!(build_drawn_after(Some(2)), "0.14.0");
    }

    #[test]
    fn selecting_an_option_moves_the_controls_selection() {
        Owner::new().with(|| {
            let control = choice_control(&build(), "build");
            control.select(2);
            assert_eq!(control.selected(), 2);
        });
    }

    #[test]
    fn selecting_past_the_last_option_keeps_the_storys_value() {
        assert_eq!(build_drawn_after(Some(3)), "0.13.0");
    }

    static CHOICE_BODY_RUNS: AtomicUsize = AtomicUsize::new(0);

    #[story(build = Choice::new(["dev", "0.13.0"]))]
    fn build_counted(build: Choice<&'static str>) -> impl IntoView {
        CHOICE_BODY_RUNS.fetch_add(1, Ordering::SeqCst);
        view! { <p>{build.value()}</p> }
    }

    #[test]
    fn selecting_another_option_reruns_the_story_body() {
        Owner::new().with(|| {
            let story = build_counted();
            let control = choice_control(&story, "build");
            let stage = Memo::new(move |_| drop(story.view()));
            stage.get();
            control.select(1);
            stage.get();
        });
        assert_eq!(CHOICE_BODY_RUNS.load(Ordering::SeqCst), 2);
    }

    static SAME_CHOICE_BODY_RUNS: AtomicUsize = AtomicUsize::new(0);

    #[story(build = Choice::new(["dev", "0.13.0"]))]
    fn build_counted_again(build: Choice<&'static str>) -> impl IntoView {
        SAME_CHOICE_BODY_RUNS.fetch_add(1, Ordering::SeqCst);
        view! { <p>{build.value()}</p> }
    }

    #[test]
    fn selecting_the_selected_option_leaves_the_story_body_alone() {
        Owner::new().with(|| {
            let story = build_counted_again();
            let control = choice_control(&story, "build");
            let stage = Memo::new(move |_| drop(story.view()));
            stage.get();
            control.select(0);
            stage.get();
        });
        assert_eq!(SAME_CHOICE_BODY_RUNS.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_choice_control_lists_its_options_labels() {
        Owner::new().with(|| {
            let control = choice_control(&build(), "build");
            assert_eq!(control.labels(), ["dev", "0.13.0", "0.14.0"]);
        });
    }

    // What makes a `Choice` arg with no list in the attribute a compile
    // error: the macro falls back on `Default`.
    #[test]
    fn a_choice_has_no_default() {
        trait NoDefault<A> {
            fn check() {}
        }
        impl<T: ?Sized> NoDefault<()> for T {}
        #[allow(dead_code)]
        struct HasDefault;
        impl<T: Default> NoDefault<HasDefault> for T {}
        <Choice<&'static str> as NoDefault<_>>::check();
    }

    #[test]
    fn arg_finds_an_arg_by_its_name() {
        Owner::new().with(|| {
            assert_eq!(widget().arg("width").map(|arg| arg.ty()), Some("f64"));
        });
    }

    #[story(r#type = "button")]
    fn raw_named(r#type: String) -> impl IntoView {
        view! { <p>{r#type}</p> }
    }

    #[test]
    fn an_arg_written_as_a_raw_identifier_is_found_by_its_plain_name() {
        Owner::new().with(|| {
            assert_eq!(raw_named().arg("type").map(|arg| arg.ty()), Some("String"));
        });
    }

    #[test]
    fn a_default_keyed_by_a_raw_identifier_is_the_args_starting_value() {
        Owner::new().with(|| {
            let ArgControl::Text(text) = arg(&raw_named(), "type").control() else {
                panic!("`r#type: String` did not get the text control");
            };
            assert_eq!(text.get_untracked(), "button");
        });
    }

    #[test]
    fn without_a_name_in_the_attribute_a_story_is_named_for_its_fn() {
        Owner::new().with(|| assert_eq!(inferred_defaults().name(), "inferred_defaults"));
    }

    #[test]
    fn a_story_without_a_doc_comment_has_no_description() {
        Owner::new().with(|| assert_eq!(inferred_defaults().description(), None));
    }

    #[test]
    fn a_story_arg_resets_to_the_default_in_its_attribute() {
        Owner::new().with(|| {
            let story = widget();
            let width = story.arg("width").expect("`widget` has a `width` arg");
            let ArgControl::Num(s) = width.control() else {
                panic!("`width` did not get the number control");
            };
            s.set(40.0);
            width.reset();
            assert_eq!(s.get_untracked(), 12.0);
        });
    }

    #[test]
    fn arg_is_none_for_a_name_the_story_lacks() {
        Owner::new().with(|| {
            assert_eq!(widget().arg("height").map(|arg| arg.ty()), None);
        });
    }

    #[test]
    fn a_color_arg_gets_the_color_control_at_its_default() {
        Owner::new().with(|| {
            let ink = arg(&ink(), "ink");
            let ArgControl::Color(signal) = ink.control() else {
                panic!("`ink: {}` did not get the color control", ink.ty());
            };
            assert_eq!(signal.get_untracked().as_str(), "#243832");
        });
    }

    #[test]
    fn a_bounded_arg_gets_the_bounded_control_at_its_default() {
        Owner::new().with(|| {
            let radius = arg(&bounded_radius(), "radius");
            let ArgControl::Bounded(signal) = radius.control() else {
                panic!("`radius: {}` did not get the bounded control", radius.ty());
            };
            assert_eq!(signal.get_untracked(), Bounded::new(0.25).min(0.0).max(1.0));
        });
    }

    #[test]
    fn an_arg_keeps_its_type_as_the_story_wrote_it() {
        Owner::new().with(|| {
            assert_eq!(arg(&width_as_value(), "width").ty(), "f64");
            assert_eq!(arg(&width_as_signal(), "width").ty(), "Signal<f64>");
        });
    }

    #[test]
    fn a_default_takes_its_type_from_the_arg() {
        Owner::new().with(|| {
            let story = inferred_defaults();
            assert_eq!(width_control(&story).get_untracked(), 3.0);
        });
    }

    #[test]
    fn a_mut_parameter_is_mutable_in_the_body() {
        let dom = leptotes::dom(|| shouts().view());
        assert_eq!(dom.find("p").text(), "hi!", "{dom}");
    }

    /// Compiles only if the type has no `StoryArg` impl: with one, both impls
    /// of `NotAnArg` apply to it and the `_` is ambiguous.
    macro_rules! assert_not_a_story_arg {
        ($($ty:ty),+ $(,)?) => {$({
            trait NotAnArg<A> {
                fn check() {}
            }
            impl<T: ?Sized> NotAnArg<()> for T {}
            #[allow(dead_code)]
            struct IsAnArg;
            impl<T: StoryArg> NotAnArg<IsAnArg> for T {}
            <$ty as NotAnArg<_>>::check();
        })+};
    }

    #[test]
    fn only_plain_values_and_signals_of_them_are_story_args() {
        assert_not_a_story_arg!(
            i32,
            &'static str,
            RwSignal<bool>,
            Signal<i32>,
            Signal<Signal<f64>>,
        );
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod arg_tests {
    use super::*;

    #[test]
    fn reset_puts_a_number_back() {
        Owner::new().with(|| {
            let width = RwSignal::new(12.0);
            let arg = Arg::new("width", "f64", width);
            width.set(3.5);
            arg.reset();
            assert_eq!(width.get_untracked(), 12.0);
        });
    }

    /// How many times a panel that tracks `tracked`'s resets draws, once
    /// before `act` and once after.
    fn draws(tracked: Arg, act: impl FnOnce()) -> usize {
        let runs = StoredValue::new(0);
        let panel = Memo::new(move |_| {
            tracked.track_reset();
            runs.update_value(|n| *n += 1);
        });
        panel.get();
        act();
        panel.get();
        runs.get_value()
    }

    fn width() -> Arg {
        Arg::new("width", "f64", RwSignal::new(12.0))
    }

    #[test]
    fn a_reset_redraws_what_tracks_the_arg() {
        Owner::new().with(|| {
            let arg = width();
            assert_eq!(draws(arg, || arg.reset()), 2);
        });
    }

    #[test]
    fn a_group_reset_redraws_what_tracks_the_group() {
        Owner::new().with(|| {
            let group = Arg::group("size", "Size", vec![width()]);
            assert_eq!(draws(group, || group.reset()), 2);
        });
    }

    #[test]
    fn a_reset_of_one_arg_in_a_group_redraws_what_tracks_the_group() {
        Owner::new().with(|| {
            let width = width();
            let group = Arg::group("size", "Size", vec![width]);
            assert_eq!(draws(group, || width.reset()), 2);
        });
    }

    #[test]
    #[should_panic(expected = r#"arg group "size" has no args"#)]
    fn a_group_with_no_args_panics() {
        Owner::new().with(|| {
            let _ = Arg::group("size", "Size", Vec::new());
        });
    }

    #[test]
    #[should_panic(expected = r#"arg group "size" has two args named "width""#)]
    fn a_group_with_two_args_of_one_name_panics() {
        Owner::new().with(|| {
            let _ = Arg::group("size", "Size", vec![width(), width()]);
        });
    }

    #[test]
    fn group_arg_is_none_for_a_name_the_group_lacks() {
        Owner::new().with(|| {
            let ArgControl::Group(fields) = Arg::group("size", "Size", vec![width()]).control()
            else {
                panic!("a group did not get the group control");
            };
            assert_eq!(fields.arg("depth").map(|arg| arg.name()), None);
        });
    }

    #[test]
    #[should_panic(expected = r#"arg "width" already has a description"#)]
    fn a_second_arg_description_panics() {
        Owner::new().with(|| {
            let _ = width().with_description("first").with_description("second");
        });
    }

    #[test]
    #[should_panic(expected = r#"arg "width" has a blank description"#)]
    fn a_blank_arg_description_panics() {
        Owner::new().with(|| {
            let _ = width().with_description("  ");
        });
    }

    #[test]
    fn a_reset_of_an_unedited_number_writes_nothing() {
        Owner::new().with(|| {
            let width = RwSignal::new(12.0);
            let arg = Arg::new("width", "f64", width);
            let runs = StoredValue::new(0);
            let reader = Memo::new(move |_| {
                width.track();
                runs.update_value(|n| *n += 1);
            });
            reader.get();
            arg.reset();
            reader.get();
            assert_eq!(runs.get_value(), 1);
        });
    }

    #[test]
    fn a_reset_of_a_switch_left_as_it_started_writes_nothing() {
        Owner::new().with(|| {
            let on = RwSignal::new(true);
            let arg = Arg::group(
                "glow",
                "Option<Glow>",
                vec![Arg::new("depth", "f64", RwSignal::new(2.0))],
            )
            .switched(on);
            let runs = StoredValue::new(0);
            let reader = Memo::new(move |_| {
                on.track();
                runs.update_value(|n| *n += 1);
            });
            reader.get();
            arg.reset();
            reader.get();
            assert_eq!(runs.get_value(), 1);
        });
    }

    #[test]
    fn a_reset_of_a_switch_turned_off_redraws_what_reads_it() {
        Owner::new().with(|| {
            let on = RwSignal::new(true);
            let arg = Arg::group(
                "glow",
                "Option<Glow>",
                vec![Arg::new("depth", "f64", RwSignal::new(2.0))],
            )
            .switched(on);
            on.set(false);
            let runs = StoredValue::new(0);
            let reader = Memo::new(move |_| {
                on.track();
                runs.update_value(|n| *n += 1);
            });
            reader.get();
            arg.reset();
            reader.get();
            assert_eq!(runs.get_value(), 2);
        });
    }

    #[test]
    fn a_reset_of_an_unedited_choice_writes_nothing() {
        Owner::new().with(|| {
            let build = RwSignal::new(Choice::new(["dev", "0.13.0"]));
            let arg = Arg::new("build", "Choice<&str>", build);
            let runs = StoredValue::new(0);
            let reader = Memo::new(move |_| {
                build.track();
                runs.update_value(|n| *n += 1);
            });
            reader.get();
            arg.reset();
            reader.get();
            assert_eq!(runs.get_value(), 1);
        });
    }

    #[test]
    fn reset_puts_a_choice_back() {
        Owner::new().with(|| {
            let build = RwSignal::new(Choice::new(["dev", "0.13.0", "0.14.0"]).selected("0.13.0"));
            let arg = Arg::new("build", "Choice<&str>", build);
            let ArgControl::Choice(choice) = arg.control() else {
                panic!("`build` did not get the choice control");
            };
            choice.select(2);
            arg.reset();
            assert_eq!(build.get_untracked().value(), "0.13.0");
        });
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod bounded_tests {
    use super::{Bounded, decimals, round_to};

    fn unit() -> Bounded {
        Bounded::new(0.5).min(0.0).max(1.0)
    }

    #[test]
    fn a_value_below_the_minimum_clamps_to_it() {
        assert_eq!(unit().clamp(-2.0), 0.0);
    }

    #[test]
    fn a_value_above_the_maximum_clamps_to_it() {
        assert_eq!(unit().clamp(7.0), 1.0);
    }

    #[test]
    fn a_value_in_bounds_is_kept() {
        assert_eq!(unit().clamp(0.25), 0.25);
    }

    #[test]
    fn without_a_maximum_a_large_value_is_kept() {
        assert_eq!(Bounded::new(0.0).min(0.0).clamp(1e9), 1e9);
    }

    #[test]
    fn without_a_minimum_a_small_value_is_kept() {
        assert_eq!(Bounded::new(0.0).max(1.0).clamp(-1e9), -1e9);
    }

    #[test]
    fn a_starting_value_outside_the_bounds_is_clamped() {
        assert_eq!(Bounded::new(5.0).min(0.0).max(1.0).value(), 1.0);
    }

    #[test]
    #[should_panic(expected = "Bounded min 1 is above its max 0")]
    fn a_minimum_above_the_maximum_panics() {
        let _ = Bounded::new(0.5).min(1.0).max(0.0);
    }

    #[test]
    #[should_panic(expected = "Bounded max inf is not finite")]
    fn an_infinite_bound_panics() {
        let _ = Bounded::new(0.5).max(f64::INFINITY);
    }

    #[test]
    #[should_panic(expected = "Bounded min NaN is not finite")]
    fn a_nan_bound_panics() {
        let _ = Bounded::new(0.5).min(f64::NAN);
    }

    #[test]
    #[should_panic(expected = "Bounded step 0 is not above zero")]
    fn a_zero_step_panics() {
        let _ = Bounded::new(0.5).step(0.0);
    }

    #[test]
    #[should_panic(expected = "Bounded step NaN is not above zero")]
    fn a_nan_step_panics() {
        let _ = Bounded::new(0.5).step(f64::NAN);
    }

    fn quarters() -> Bounded {
        Bounded::new(0.0).min(0.0).max(1.0).step(0.25)
    }

    #[test]
    fn a_value_between_steps_snaps_to_the_nearest() {
        assert_eq!(quarters().with_value(0.3).value(), 0.25);
    }

    #[test]
    fn a_starting_value_between_steps_snaps_to_the_nearest() {
        assert_eq!(Bounded::new(0.3).min(0.0).max(1.0).step(0.25).value(), 0.25);
    }

    #[test]
    fn steps_count_from_the_minimum() {
        let from_a_tenth = Bounded::new(0.1).min(0.1).max(2.0).step(0.25);
        assert_eq!(from_a_tenth.with_value(0.3).value(), 0.35);
    }

    // 3 * 0.1 is 0.30000000000000004 in an f64.
    #[test]
    fn a_decimal_step_snaps_to_the_decimal_it_names() {
        let tenths = Bounded::new(0.0).min(0.0).max(1.0).step(0.1);
        assert_eq!(tenths.with_value(0.34).value(), 0.3);
    }

    #[test]
    fn a_maximum_between_steps_snaps_down_to_the_last_step() {
        let two_fifths = Bounded::new(0.0).min(0.0).max(1.0).step(0.4);
        assert_eq!(two_fifths.with_value(1.0).value(), 0.8);
    }

    #[test]
    fn a_decimal_maximum_on_a_step_is_reached_past_float_noise() {
        for max in [0.3, 0.6, 0.7, 1.2, 1.4] {
            let top = Bounded::new(max).min(0.0).max(max).step(0.1);
            assert_eq!(top.value(), max);
        }
    }

    #[test]
    fn a_maximum_on_a_step_no_decimal_names_is_reached() {
        for parts in 2..60 {
            for part in 1..=10 * parts {
                let (max, step) = (f64::from(part) / f64::from(parts), 1.0 / f64::from(parts));
                let top = Bounded::new(max).min(0.0).max(max).step(step).value();
                assert!((max - top).abs() < 1e-12, "{part}/{parts} reaches {top}");
                assert!(top <= max, "{part}/{parts} is passed at {top}");
            }
        }
    }

    #[test]
    fn a_maximum_a_whole_step_from_a_minimum_no_decimal_names_is_reached() {
        let max = 2.0 / 3.0;
        let top = Bounded::new(max).min(-1.0 / 3.0).max(max).step(1.0);
        assert_eq!(top.value(), max);
    }

    #[test]
    fn a_whole_step_short_of_a_large_maximum_is_kept_exactly() {
        let max = 4_503_599_627_370_498.0;
        let top = Bounded::new(max).min(0.0).max(max).step(5.0);
        assert_eq!(top.value(), 4_503_599_627_370_495.0);
    }

    #[test]
    fn a_step_on_zero_is_positive_zero() {
        let zero = Bounded::new(0.0).min(-0.9).max(0.9).step(0.15).value();
        assert_eq!(zero.to_string(), "0");
    }

    #[test]
    fn without_a_step_a_value_between_the_bounds_is_kept() {
        assert_eq!(unit().with_value(0.3).value(), 0.3);
    }

    #[test]
    fn moving_to_a_new_value_is_a_change() {
        let mut radius = Bounded::new(0.25).min(0.0).max(1.0);
        assert!(radius.set(0.5), "{radius:?}");
    }

    #[test]
    fn moving_stores_the_new_value() {
        let mut radius = Bounded::new(0.25).min(0.0).max(1.0);
        radius.set(0.5);
        assert_eq!(radius.value(), 0.5);
    }

    #[test]
    fn moving_past_a_bound_the_value_sits_on_is_no_change() {
        let mut radius = Bounded::new(1.0).min(0.0).max(1.0);
        assert!(!radius.set(5.0), "{radius:?}");
    }

    #[test]
    fn a_maximum_on_a_step_is_a_value_the_arg_can_take() {
        assert_eq!(quarters().with_value(1.0).value(), 1.0);
    }

    #[test]
    fn a_numbers_decimals_are_the_digits_after_its_point() {
        assert_eq!(decimals(0.0625), 4);
    }

    #[test]
    fn a_whole_number_has_no_decimals() {
        assert_eq!(decimals(3.0), 0);
    }

    // `1e-320` prints with 320 decimals, and `10f64.powi(320)` is infinite,
    // so scaling by it would make the value NaN.
    #[test]
    fn rounding_to_more_places_than_an_f64_holds_leaves_the_value() {
        assert_eq!(round_to(0.5, decimals(1e-320)), 0.5);
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod color_tests {
    use super::Color;

    #[test]
    fn a_color_displays_as_written() {
        assert_eq!(
            Color::from("rgb(36 56 50 / 0.8)").to_string(),
            "rgb(36 56 50 / 0.8)"
        );
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod choice_tests {
    use super::Choice;

    #[test]
    fn the_first_option_starts_selected() {
        assert_eq!(Choice::new(["dev", "0.13.0"]).value(), "dev");
    }

    #[test]
    fn a_labelled_option_gives_its_value_not_its_label() {
        let font = Choice::labelled([("Serif", "Georgia, serif")]);
        assert_eq!(font.value(), "Georgia, serif");
    }

    #[test]
    fn selected_starts_at_the_option_with_that_label() {
        let font = Choice::labelled([("Serif", "Georgia, serif"), ("Sans", "system-ui")]);
        assert_eq!(font.selected("Sans").value(), "system-ui");
    }

    #[test]
    fn selected_starts_at_the_first_option_with_that_label() {
        let twins = Choice::labelled([("A", 1), ("A", 2)]);
        assert_eq!(twins.selected("A").value(), 1);
    }

    #[test]
    #[should_panic(expected = "Choice has no option labelled \"1.0.0\"")]
    fn selected_with_a_label_no_option_has_panics() {
        let _ = Choice::new(["dev", "0.13.0"]).selected("1.0.0");
    }

    #[test]
    #[should_panic(expected = "a Choice needs at least one option")]
    fn a_choice_with_no_options_panics() {
        let _ = Choice::new(Vec::<&str>::new());
    }

    #[test]
    fn a_choice_of_values_debugs_as_the_selected_value() {
        let build = Choice::new(["dev", "0.14.0"]).selected("0.14.0");
        assert_eq!(format!("{build:?}"), "\"0.14.0\"");
    }

    #[test]
    fn a_labelled_choice_debugs_as_the_selected_value() {
        let font =
            Choice::labelled([("Serif", "Georgia, serif"), ("Sans", "system-ui")]).selected("Sans");
        assert_eq!(format!("{font:?}"), "\"system-ui\"");
    }

    #[test]
    fn a_coded_choice_debugs_as_the_selected_label() {
        fn html() {}
        fn text() {}
        let passed_as = Choice::coded([("Code::html", html as fn()), ("Code::text", text)])
            .selected("Code::text");
        assert_eq!(format!("{passed_as:#?}"), "Code::text");
    }

    #[test]
    fn a_coded_option_gives_its_value_not_its_label() {
        let size = Choice::coded([("Size::SMALL", 12.0), ("Size::LARGE", 20.0)]);
        assert_eq!(size.value(), 12.0);
    }

    #[test]
    fn a_choice_of_values_debugs_pretty_as_the_value_does() {
        #[derive(Clone, Debug)]
        struct Size {
            px: u32,
        }
        impl std::fmt::Display for Size {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}px", self.px)
            }
        }
        let sizes = Choice::new([Size { px: 4 }]);
        assert_eq!(format!("{sizes:#?}"), "Size {\n    px: 4,\n}");
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod derive_tests {
    use super::*;

    /// Every kind of field the derive draws.
    #[derive(Clone, Debug, StoryArg)]
    struct Fields {
        /// Whether the card is raised.
        raised: bool,
        width: f64,
        label: String,
        heading: &'static str,
        #[story_arg(color)]
        ink: &'static str,
        paper: Color,
        radius: Bounded,
        font: Choice<&'static str>,
        #[story_arg(skip)]
        version: u32,
    }

    fn fields() -> Fields {
        Fields {
            raised: true,
            width: 12.0,
            label: "Patio".to_string(),
            heading: "Yard",
            ink: "#243832",
            paper: Color::from("#f6f1e7"),
            radius: Bounded::new(0.5).min(0.0).max(1.0),
            font: Choice::labelled([("Serif", "Georgia, serif"), ("Sans", "system-ui")]),
            version: 7,
        }
    }

    #[story(card = fields())]
    fn card(card: Signal<Fields>) -> impl IntoView {
        view! {
            <p
                class:raised=move || card.get().raised
                style:color=move || card.get().ink
                data-version=move || card.get().version
            >
                {move || card.get().heading}
            </p>
        }
    }

    #[story(card = fields())]
    fn card_as_value(card: Fields) -> impl IntoView {
        view! { <p>{card.heading}</p> }
    }

    use super::test_controls::group_control as group;

    fn group_of(story: &Story, arg: &str) -> GroupControl {
        group(story.arg(arg).expect("the arg"))
    }

    /// The field of `group` called `name`.
    fn field_of(group: GroupControl, name: &str) -> Arg {
        group.arg(name).unwrap_or_else(|| {
            let names: Vec<_> = group.args().iter().map(Arg::name).collect();
            panic!("no field `{name}`; fields: {names:?}")
        })
    }

    /// The `card` arg's field called `name`.
    fn field(story: &Story, name: &str) -> Arg {
        field_of(group_of(story, "card"), name)
    }

    fn color(story: &Story, name: &str) -> RwSignal<Color> {
        let ArgControl::Color(color) = field(story, name).control() else {
            panic!("`{name}` did not get the color control");
        };
        color
    }

    fn text(story: &Story, name: &str) -> RwSignal<String> {
        let ArgControl::Text(text) = field(story, name).control() else {
            panic!("`{name}` did not get the text control");
        };
        text
    }

    #[derive(Clone, Debug, StoryArg)]
    struct Corner {
        #[story_arg(length(min = 0, max = 2, step = 0.125, unit = "rem"))]
        radius: &'static str,
    }

    fn corner_view(corner: Signal<Corner>) -> impl IntoView {
        view! { <p data-radius=move || corner.get().radius>"Patio"</p> }
    }

    #[story(corner = Corner { radius: "0.25rem" })]
    fn corner(corner: Signal<Corner>) -> impl IntoView {
        corner_view(corner)
    }

    #[story(corner = Corner { radius: "4px" })]
    fn corner_in_px(corner: Signal<Corner>) -> impl IntoView {
        corner_view(corner)
    }

    #[story(corner = Corner { radius: "3rem" })]
    fn corner_above_its_max(corner: Signal<Corner>) -> impl IntoView {
        corner_view(corner)
    }

    #[story(corner = Corner { radius: "0.3rem" })]
    fn corner_between_steps(corner: Signal<Corner>) -> impl IntoView {
        corner_view(corner)
    }

    #[story(corner = Corner { radius: "1.0rem" })]
    fn corner_with_a_trailing_zero(corner: Signal<Corner>) -> impl IntoView {
        corner_view(corner)
    }

    #[story(corner = Corner { radius: "NaNrem" })]
    fn corner_not_a_number(corner: Signal<Corner>) -> impl IntoView {
        corner_view(corner)
    }

    #[derive(Clone, Debug, StoryArg)]
    struct Indent {
        #[story_arg(length(unit = "px"))]
        width: &'static str,
    }

    #[story(indent = Indent { width: "4px" })]
    fn indent(indent: Signal<Indent>) -> impl IntoView {
        view! { <p data-width=move || indent.get().width>"Patio"</p> }
    }

    fn radius_control(story: &Story) -> ArgControl {
        field_of(group_of(story, "corner"), "radius").control()
    }

    fn radius(story: &Story) -> RwSignal<Bounded> {
        let ArgControl::Bounded(radius) = radius_control(story) else {
            panic!("`radius` did not get the number control");
        };
        radius
    }

    #[test]
    fn a_length_field_is_its_number_within_its_bounds_and_step() {
        Owner::new().with(|| {
            assert_eq!(
                radius(&corner()).get_untracked(),
                Bounded::new(0.25).min(0.0).max(2.0).step(0.125)
            );
        });
    }

    #[test]
    fn an_edit_to_a_length_field_gives_the_story_the_number_in_its_unit() {
        let dom = leptotes::dom(|| {
            let story = corner();
            radius(&story).update(|radius| {
                radius.set(0.5);
            });
            story.view()
        });
        assert_eq!(dom.find("p").attr("data-radius"), Some("0.5rem"), "{dom}");
    }

    #[test]
    fn a_length_field_that_starts_in_another_unit_is_a_text_box() {
        Owner::new().with(|| {
            assert!(matches!(
                radius_control(&corner_in_px()),
                ArgControl::Text(_)
            ));
        });
    }

    #[test]
    fn a_length_field_that_starts_above_its_max_is_a_text_box() {
        Owner::new().with(|| {
            assert!(matches!(
                radius_control(&corner_above_its_max()),
                ArgControl::Text(_)
            ));
        });
    }

    #[test]
    fn a_length_field_that_starts_between_steps_is_a_text_box() {
        Owner::new().with(|| {
            assert!(matches!(
                radius_control(&corner_between_steps()),
                ArgControl::Text(_)
            ));
        });
    }

    #[test]
    fn a_length_field_that_starts_at_a_number_that_is_not_finite_is_a_text_box() {
        Owner::new().with(|| {
            assert!(matches!(
                radius_control(&corner_not_a_number()),
                ArgControl::Text(_)
            ));
        });
    }

    #[test]
    fn a_length_field_with_no_bounds_is_its_number_unbounded() {
        Owner::new().with(|| {
            let ArgControl::Bounded(width) =
                field_of(group_of(&indent(), "indent"), "width").control()
            else {
                panic!("`width` did not get the number control");
            };
            assert_eq!(width.get_untracked(), Bounded::new(4.0));
        });
    }

    #[test]
    fn a_length_field_gives_the_story_its_start_text_as_written() {
        let dom = leptotes::dom(|| corner_with_a_trailing_zero().view());
        assert_eq!(dom.find("p").attr("data-radius"), Some("1.0rem"), "{dom}");
    }

    #[test]
    fn a_length_field_that_starts_in_another_unit_gives_the_story_its_text() {
        let dom = leptotes::dom(|| corner_in_px().view());
        assert_eq!(dom.find("p").attr("data-radius"), Some("4px"), "{dom}");
    }

    #[derive(Clone, Debug, StoryArg)]
    struct Gate {
        #[story_arg(range(Self::POST, step = 0.25))]
        post: f64,
        #[story_arg(range(0.0..=1.0))]
        arch: f64,
        #[story_arg(range(Gate::FLUTES))]
        flutes: u8,
        #[story_arg(range(-20..=20, step = 5))]
        tilt: i32,
    }

    impl Gate {
        const POST: std::ops::RangeInclusive<f64> = 2.0..=6.0;
        const FLUTES: std::ops::RangeInclusive<u8> = 0..=4;
        const MARK: Self = Self {
            post: 5.0,
            arch: 0.3,
            flutes: 3,
            tilt: -5,
        };
    }

    #[story(gate = Gate::MARK)]
    fn gate(gate: Signal<Gate>) -> impl IntoView {
        view! { <p>{move || format!("{:?}", gate.get())}</p> }
    }

    fn slider(arg: Arg) -> RwSignal<Bounded> {
        let ArgControl::Bounded(slider) = arg.control() else {
            panic!("`{}` did not get the number control", arg.name());
        };
        slider
    }

    #[test]
    fn a_range_field_is_its_number_within_its_range_and_step() {
        Owner::new().with(|| {
            let story = gate();
            let held = |name| slider(field_of(group_of(&story, "gate"), name)).get_untracked();
            assert_eq!(held("post"), Bounded::new(5.0).min(2.0).max(6.0).step(0.25));
            assert_eq!(held("arch"), Bounded::new(0.3).min(0.0).max(1.0));
            assert_eq!(
                held("flutes"),
                Bounded::new(3.0).min(0.0).max(4.0).step(1.0)
            );
            assert_eq!(
                held("tilt"),
                Bounded::new(-5.0).min(-20.0).max(20.0).step(5.0)
            );
        });
    }

    #[test]
    fn an_edit_to_a_range_field_reaches_the_story_as_the_fields_type() {
        let dom = leptotes::dom(|| {
            gate().view_after(|c| {
                c.arg("gate").field("post").set_num(4.25);
                c.arg("gate").field("flutes").set_num(2.0);
                c.arg("gate").field("tilt").set_num(-10.0);
            })
        });
        assert_eq!(
            dom.find("p").text(),
            "Gate { post: 4.25, arch: 0.3, flutes: 2, tilt: -10 }",
            "{dom}"
        );
    }

    #[test]
    fn a_range_fields_struct_copies_as_its_literal() {
        Owner::new().with(|| {
            assert_eq!(
                gate().controls().arg("gate").code(),
                "Gate {\n    post: 5.0,\n    arch: 0.3,\n    flutes: 3,\n    tilt: -5,\n}"
            );
        });
    }

    /// The panic of a field called `post` that starts at `start`.
    fn range_panic(start: f64, range: std::ops::RangeInclusive<f64>, step: Option<f64>) -> String {
        let panic = std::panic::catch_unwind(|| {
            Owner::new().with(|| __private::Number::range_field("post", "f64", start, range, step))
        })
        .err()
        .expect("the field is refused");
        *panic.downcast::<String>().expect("a formatted message")
    }

    #[test]
    fn a_range_field_that_starts_where_its_slider_cannot_be_panics_by_name() {
        for (start, step, message) in [
            (
                9.0,
                None,
                "`post` starts at 9, which a slider over 2..=6 cannot hold",
            ),
            (
                1.0,
                None,
                "`post` starts at 1, which a slider over 2..=6 cannot hold",
            ),
            (
                2.3,
                Some(0.25),
                "`post` starts at 2.3, which a slider over 2..=6 in steps of 0.25 cannot hold",
            ),
        ] {
            assert_eq!(range_panic(start, 2.0..=6.0, step), message);
        }
    }

    #[test]
    fn a_range_field_may_start_at_either_zero() {
        for start in [0.0, -0.0] {
            Owner::new().with(|| {
                let (tilt, _) =
                    __private::Number::range_field("tilt", "f64", start, -0.9..=0.9, Some(0.15));
                assert_eq!(tilt.get_untracked().to_string(), "0");
            });
        }
    }

    #[test]
    fn a_range_past_the_whole_numbers_a_slider_holds_panics_by_name() {
        const SKIPS: i64 = 1 << 53;
        for range in [0..=SKIPS, -SKIPS..=0, -SKIPS / 2..=SKIPS / 2] {
            let panic = std::panic::catch_unwind(|| {
                Owner::new().with(|| __private::Number::range_field("id", "i64", 0, range, None))
            })
            .err()
            .expect("the field is refused");
            assert_eq!(
                *panic.downcast::<String>().expect("a formatted message"),
                "`id`'s range reaches or spans 2^53, where a slider starts to skip whole numbers"
            );
        }
    }

    #[test]
    fn the_largest_whole_numbers_a_slider_holds_reach_the_story() {
        const LAST: i64 = (1 << 53) - 1;
        Owner::new().with(|| {
            for (start, range) in [
                (LAST, 0..=LAST),
                (-LAST, -LAST..=0),
                (2, -(LAST / 2)..=LAST / 2 + 1),
            ] {
                let (id, _) = __private::Number::range_field("id", "i64", start, range, None);
                assert_eq!(id.get_untracked(), start);
            }
        });
    }

    #[test]
    fn a_range_field_with_no_slider_to_draw_panics_by_name() {
        #[allow(clippy::reversed_empty_ranges, reason = "the mistake under test")]
        let empty = 6.0..=2.0;
        for (range, step, message) in [
            (empty, None, "`post`'s range 6..=2 is empty"),
            (
                2.0..=f64::INFINITY,
                None,
                "`post`'s range 2..=inf has no end",
            ),
            (
                f64::NEG_INFINITY..=2.0,
                None,
                "`post`'s range -inf..=2 has no end",
            ),
            (2.0..=6.0, Some(0.0), "`post`'s step 0 is not above zero"),
            (
                2.0..=6.0,
                Some(f64::INFINITY),
                "`post`'s step inf is not a finite number",
            ),
        ] {
            assert_eq!(range_panic(4.0, range, step), message);
        }
    }

    /// A variable font's axis, each with a range of its own.
    #[derive(Clone, Debug, StoryArg)]
    #[story_arg(seed = Axis::Weight(400.0))]
    enum Axis {
        Weight(#[story_arg(range(100.0..=900.0, step = 1.0))] f64),
        Flare(#[story_arg(range(0.0..=100.0, step = 1.0))] f64),
        Slant {
            #[story_arg(range(-15..=-5))]
            degrees: i32,
        },
    }

    #[story(axis = Axis::Flare(62.0))]
    fn axis(axis: Signal<Axis>) -> impl IntoView {
        view! { <p>{move || format!("{:?}", axis.get())}</p> }
    }

    #[test]
    fn a_variants_range_field_keeps_its_own_range_and_number() {
        Owner::new().with(|| {
            let story = axis();
            let ArgControl::Variant(axis) = story.arg("axis").unwrap().control() else {
                panic!("`axis` did not get the variant control");
            };
            let held = |name| slider(axis.arg(name).unwrap()).get_untracked();
            let weight = Bounded::new(100.0).min(100.0).max(900.0).step(1.0);

            axis.select(0);
            assert_eq!(held("0"), weight);
            slider(axis.arg("0").unwrap()).set(weight.with_value(450.0));
            axis.select(1);
            assert_eq!(held("0"), Bounded::new(62.0).min(0.0).max(100.0).step(1.0));
            axis.select(2);
            assert_eq!(
                held("degrees"),
                Bounded::new(-5.0).min(-15.0).max(-5.0).step(1.0)
            );
            axis.select(0);
            assert_eq!(held("0"), weight.with_value(450.0));
        });
    }

    #[derive(Clone, Debug, StoryArg)]
    enum Stroke {
        Solid {
            #[story_arg(range(0..=9))]
            width: u8,
        },
        Dashed {
            #[story_arg(range(0..=9))]
            width: u8,
        },
    }

    #[story(stroke = Stroke::Solid { width: 2 })]
    fn stroke(stroke: Signal<Stroke>) -> impl IntoView {
        view! { <p>{move || format!("{:?}", stroke.get())}</p> }
    }

    #[test]
    fn variants_with_the_same_range_share_the_number() {
        let dom = leptotes::dom(|| {
            stroke().view_after(|c| {
                c.arg("stroke").field("width").set_num(7.0);
                c.arg("stroke").select(1);
            })
        });
        assert_eq!(dom.find("p").text(), "Dashed { width: 7 }", "{dom}");
    }

    #[derive(Clone, Debug, StoryArg)]
    enum Rule {
        Solid { width: Bounded },
        Dashed { width: Bounded },
    }

    #[story(rule = Rule::Solid { width: Bounded::new(2.0).min(0.0).max(9.0) })]
    fn rule(rule: Signal<Rule>) -> impl IntoView {
        view! {
            <p>
                {move || match rule.get() {
                    Rule::Solid { width } => format!("solid {}", width.value()),
                    Rule::Dashed { width } => format!("dashed {}", width.value()),
                }}
            </p>
        }
    }

    #[test]
    fn a_number_carries_to_and_from_a_variant_with_no_bounds() {
        let drawn = |edit: fn(&testing::Controls)| {
            leptotes::dom(move || rule().view_after(edit))
                .find("p")
                .text()
        };
        assert_eq!(
            drawn(|c| {
                c.arg("rule").field("width").set_num(7.0);
                c.arg("rule").select(1);
            }),
            "dashed 7"
        );
        assert_eq!(
            drawn(|c| {
                c.arg("rule").select(1);
                c.arg("rule").field("width").set_num(12.0);
                c.arg("rule").select(0);
            }),
            "solid 9"
        );
    }

    #[test]
    fn a_range_field_starts_as_written_on_a_step_no_decimal_names() {
        Owner::new().with(|| {
            for (start, step) in [(5.0 / 6.0, 1.0 / 6.0), (1.0, 1.0 / 49.0), (1.0, 1.0 / 3.0)] {
                let (x, _) =
                    __private::Number::range_field("x", "f64", start, 0.0..=1.0, Some(step));
                assert_eq!(x.get_untracked(), start);
            }
        });
    }

    const fn start() -> u8 {
        1
    }

    const fn name() -> u8 {
        8
    }

    const fn ty() -> u8 {
        7
    }

    #[derive(Clone, Debug, StoryArg)]
    struct Named {
        #[story_arg(range(start()..=name(), step = ty()))]
        size: u8,
    }

    #[test]
    fn a_range_may_call_functions_with_the_expansions_own_names() {
        Owner::new().with(|| {
            let (_, arg) = <Named as __private::Plain>::arg("named", "Named", Named { size: 8 });
            let ArgControl::Group(named) = arg.control() else {
                panic!("`named` did not get a group");
            };
            assert_eq!(
                slider(named.arg("size").unwrap()).get_untracked(),
                Bounded::new(8.0).min(1.0).max(8.0).step(7.0)
            );
        });
    }

    /// Its `Default` is outside its range, as a derived one often is.
    #[derive(Clone, Debug, Default, StoryArg)]
    #[story_arg(seed = Post { height: 3.0 })]
    struct Post {
        #[story_arg(range(2.0..=6.0))]
        height: f64,
    }

    #[derive(Clone, Debug, StoryArg)]
    enum Frame {
        Bare,
        Fluted {
            post: Post,
            #[story_arg(range(1..=4))]
            flutes: u8,
        },
    }

    impl Default for Frame {
        fn default() -> Self {
            Self::Fluted {
                post: Post::default(),
                flutes: 0,
            }
        }
    }

    #[derive(Clone, Debug, StoryArg)]
    struct Row {
        first: Option<Post>,
        rest: Vec<Post>,
    }

    impl Default for Row {
        fn default() -> Self {
            Self {
                first: Some(Post::default()),
                rest: vec![Post::default()],
            }
        }
    }

    #[derive(Clone, Debug, StoryArg)]
    enum Shape {
        Empty,
        Single(Post),
        Framed(Frame),
        Pair((Post, Post)),
        Row(Row),
    }

    #[story(shape = Shape::Empty)]
    fn shape(shape: Signal<Shape>) -> impl IntoView {
        view! { <p>{move || format!("{:?}", shape.get())}</p> }
    }

    #[test]
    fn a_range_field_nested_in_an_unchosen_variant_starts_in_its_range() {
        for (variant, drawn) in [
            (1, "Single(Post { height: 2.0 })"),
            (
                2,
                "Framed(Fluted { post: Post { height: 2.0 }, flutes: 1 })",
            ),
            (3, "Pair((Post { height: 2.0 }, Post { height: 2.0 }))"),
            (
                4,
                "Row(Row { first: Some(Post { height: 2.0 }), rest: [Post { height: 2.0 }] })",
            ),
        ] {
            let dom = leptotes::dom(|| {
                shape().view_after(|c| {
                    c.arg("shape").select(variant);
                })
            });
            assert_eq!(dom.find("p").text(), drawn, "{dom}");
        }
    }

    #[derive(Clone, Debug, StoryArg)]
    enum Shift {
        Off,
        By(#[story_arg(range(-7..=7, step = 5))] i32),
    }

    #[story(shift = Shift::Off)]
    fn shift(shift: Signal<Shift>) -> impl IntoView {
        view! { <p>{move || format!("{:?}", shift.get())}</p> }
    }

    #[test]
    fn an_unchosen_variants_range_field_starts_on_the_step_nearest_zero() {
        Owner::new().with(|| {
            let story = shift();
            let ArgControl::Variant(shift) = story.arg("shift").unwrap().control() else {
                panic!("`shift` did not get the variant control");
            };
            shift.select(1);
            assert_eq!(
                slider(shift.arg("0").unwrap()).get_untracked(),
                Bounded::new(-2.0).min(-7.0).max(7.0).step(5.0)
            );
        });
    }

    #[test]
    fn a_struct_arg_has_a_control_per_field_but_a_skipped_one() {
        Owner::new().with(|| {
            let names: Vec<_> = group_of(&card(), "card")
                .args()
                .iter()
                .map(Arg::name)
                .collect();
            assert_eq!(
                names,
                [
                    "raised", "width", "label", "heading", "ink", "paper", "radius", "font"
                ]
            );
        });
    }

    #[test]
    fn each_field_gets_the_control_its_type_picks() {
        Owner::new().with(|| {
            let story = card();
            let control = |name| field(&story, name).control();
            assert!(matches!(control("raised"), ArgControl::Bool(_)), "bool");
            assert!(matches!(control("width"), ArgControl::Num(_)), "f64");
            assert!(matches!(control("label"), ArgControl::Text(_)), "String");
            assert!(matches!(control("heading"), ArgControl::Text(_)), "&str");
            assert!(matches!(control("paper"), ArgControl::Color(_)), "Color");
            assert!(
                matches!(control("radius"), ArgControl::Bounded(_)),
                "Bounded"
            );
            assert!(matches!(control("font"), ArgControl::Choice(_)), "Choice");
        });
    }

    #[test]
    fn a_str_field_marked_color_gets_the_color_control() {
        Owner::new().with(|| {
            let ink = color(&card(), "ink");
            assert_eq!(ink.get_untracked().as_str(), "#243832");
        });
    }

    #[derive(Clone, Debug, StoryArg)]
    #[story_arg(color)]
    struct Palette {
        ink: &'static str,
        paper: &'static str,
        label: String,
    }

    #[story(palette = Palette { ink: "#243832", paper: "#f6f1e7", label: "Day".to_string() })]
    fn palette(palette: Palette) -> impl IntoView {
        view! { <p style:color=palette.ink>{palette.label}</p> }
    }

    #[test]
    fn color_on_the_struct_makes_every_str_field_a_color() {
        Owner::new().with(|| {
            let colors: Vec<_> = group_of(&palette(), "palette")
                .args()
                .iter()
                .filter(|arg| matches!(arg.control(), ArgControl::Color(_)))
                .map(Arg::name)
                .collect();
            assert_eq!(colors, ["ink", "paper"]);
        });
    }

    #[test]
    fn a_struct_arg_starts_at_the_default_in_its_attribute() {
        let dom = leptotes::dom(|| card().view());
        assert_eq!(dom.find("p").text(), "Yard", "{dom}");
    }

    #[test]
    fn an_edit_to_a_field_reaches_a_story_that_takes_the_signal() {
        let dom = leptotes::dom(|| {
            let story = card();
            text(&story, "heading").set("Porch".to_string());
            story.view()
        });
        assert_eq!(dom.find("p").text(), "Porch", "{dom}");
    }

    #[test]
    fn an_edit_to_a_color_field_reaches_the_story() {
        let dom = leptotes::dom(|| {
            let story = card();
            let ink = color(&story, "ink");
            ink.set(Color::from("rebeccapurple"));
            story.view()
        });
        assert_eq!(dom.find("p").style("color"), Some("rebeccapurple"), "{dom}");
    }

    #[test]
    fn an_edit_to_a_field_reaches_a_story_that_takes_the_value() {
        let dom = leptotes::dom(|| {
            let story = card_as_value();
            text(&story, "heading").set("Porch".to_string());
            story.view()
        });
        assert_eq!(dom.find("p").text(), "Porch", "{dom}");
    }

    #[test]
    fn a_skipped_field_keeps_its_default() {
        let dom = leptotes::dom(|| card().view());
        assert_eq!(dom.find("p").attr("data-version"), Some("7"), "{dom}");
    }

    #[derive(Clone, Debug, StoryArg)]
    struct Snippet {
        #[story_arg(lines = 6)]
        code: String,
        #[story_arg(lines)]
        note: &'static str,
    }

    #[story(snippet = Snippet { code: "fn main() {}".to_string(), note: "Rust" })]
    fn snippet(snippet: Signal<Snippet>) -> impl IntoView {
        view! {
            <pre>{move || snippet.get().code}</pre>
            <p>{move || snippet.get().note}</p>
        }
    }

    /// The text and rows of the `snippet` arg's field called `name`.
    fn lines(story: &Story, name: &str) -> (RwSignal<String>, u16) {
        let field = field_of(group_of(story, "snippet"), name);
        let ArgControl::Text(text) = field.control() else {
            panic!("`{name}` did not get the text control");
        };
        let rows = field
            .rows()
            .unwrap_or_else(|| panic!("`{name}` has no rows"));
        (text, rows)
    }

    #[test]
    fn a_text_field_without_lines_has_no_rows() {
        Owner::new().with(|| assert_eq!(field(&card(), "heading").rows(), None));
    }

    #[test]
    fn a_lines_field_is_a_box_of_its_rows_at_its_start_text() {
        Owner::new().with(|| {
            let (text, rows) = lines(&snippet(), "code");
            assert_eq!((text.get_untracked().as_str(), rows), ("fn main() {}", 6));
        });
    }

    #[test]
    fn a_str_lines_field_is_a_box_at_its_start_text() {
        Owner::new().with(|| {
            let (text, rows) = lines(&snippet(), "note");
            assert_eq!((text.get_untracked().as_str(), rows), ("Rust", 4));
        });
    }

    #[test]
    fn a_lines_field_gives_the_story_its_text_with_its_newlines() {
        let dom = leptotes::dom(|| {
            let story = snippet();
            lines(&story, "code").0.set("fn main() {\n}".to_string());
            lines(&story, "note").0.set("one\ntwo".to_string());
            story.view()
        });
        assert_eq!(
            [dom.find("pre").text_content(), dom.find("p").text_content()],
            ["fn main() {\n}", "one\ntwo"],
            "{dom}"
        );
    }

    /// A struct that implements `Drop` refuses a move out of its fields.
    #[derive(Clone, Debug, StoryArg)]
    struct Dropped {
        label: String,
    }

    impl Drop for Dropped {
        fn drop(&mut self) {}
    }

    #[story(dropped = Dropped { label: "Patio".to_string() })]
    fn dropped(dropped: Dropped) -> impl IntoView {
        view! { <p>{dropped.label.clone()}</p> }
    }

    #[test]
    fn a_struct_that_implements_drop_starts_at_its_default() {
        let dom = leptotes::dom(|| dropped().view());
        assert_eq!(dom.find("p").text(), "Patio", "{dom}");
    }

    // Denied here so that a local the derive names after a field fails the
    // build rather than warning in a consumer's.
    #[deny(non_snake_case)]
    mod camel_case {
        use super::*;

        #[derive(Clone, Debug, StoryArg)]
        pub(super) struct Camel {
            #[allow(non_snake_case)]
            pub(super) inkColor: &'static str,
        }

        #[story(camel = Camel { inkColor: "Yard" })]
        pub(super) fn camel(camel: Signal<Camel>) -> impl IntoView {
            move || camel.get().inkColor
        }
    }

    #[test]
    fn a_camel_case_field_is_named_as_written() {
        Owner::new().with(|| {
            let names: Vec<_> = group_of(&camel_case::camel(), "camel")
                .args()
                .iter()
                .map(Arg::name)
                .collect();
            assert_eq!(names, ["inkColor"]);
        });
    }

    use std::sync::Mutex;

    // Each static belongs to one test, so its contents hold when `cargo test`
    // runs the tests on parallel threads in one process.
    static HEADINGS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    static INKS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    static NOTES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

    #[story(card = fields())]
    fn card_heading_kept(card: Signal<Fields>) -> impl IntoView {
        move || HEADINGS.lock().unwrap().push(card.get().heading)
    }

    #[story(card = fields())]
    fn card_ink_kept(card: Signal<Fields>) -> impl IntoView {
        move || INKS.lock().unwrap().push(card.get().ink)
    }

    #[story(snippet = Snippet { code: String::new(), note: "Rust" })]
    fn snippet_note_kept(snippet: Signal<Snippet>) -> impl IntoView {
        move || NOTES.lock().unwrap().push(snippet.get().note)
    }

    /// Draw `story` on a live stage, and run each edit in turn.
    fn edit_on_a_live_stage(story: Story, edits: &[&dyn Fn()]) {
        let stage = Memo::new(move |_| drop(story.view().to_html()));
        for edit in edits {
            edit();
            stage.get();
        }
    }

    /// Every `text` in `kept` is the one `&'static str`.
    fn assert_kept_once(kept: &[&'static str], text: &str) {
        let copies: Vec<_> = kept.iter().filter(|kept| **kept == text).collect();
        assert!(copies.len() >= 2, "{text:?} read once; kept: {kept:?}");
        let pointers: Vec<_> = copies.iter().map(|copy| copy.as_ptr()).collect();
        assert!(
            pointers.iter().all(|p| *p == pointers[0]),
            "{text:?} kept at {pointers:?}"
        );
    }

    #[test]
    fn a_str_field_edited_back_to_a_text_gets_the_same_str() {
        Owner::new().with(|| {
            let story = card_heading_kept();
            let heading = text(&story, "heading");
            let edits = ["Porch", "Deck", "Porch"].map(|t| move || heading.set(t.to_string()));
            edit_on_a_live_stage(story, &[&edits[0], &edits[1], &edits[2]]);
        });
        assert_kept_once(&HEADINGS.lock().unwrap(), "Porch");
    }

    #[test]
    fn a_color_field_edited_back_to_a_color_gets_the_same_str() {
        Owner::new().with(|| {
            let story = card_ink_kept();
            let ink = color(&story, "ink");
            let edits = ["red", "blue", "red"].map(|c| move || ink.set(Color::from(c)));
            edit_on_a_live_stage(story, &[&edits[0], &edits[1], &edits[2]]);
        });
        assert_kept_once(&INKS.lock().unwrap(), "red");
    }

    #[test]
    fn a_str_lines_field_edited_back_to_a_text_gets_the_same_str() {
        Owner::new().with(|| {
            let story = snippet_note_kept();
            let (note, _) = lines(&story, "note");
            let edits = ["one\ntwo", "three", "one\ntwo"].map(|t| move || note.set(t.to_string()));
            edit_on_a_live_stage(story, &[&edits[0], &edits[1], &edits[2]]);
        });
        assert_kept_once(&NOTES.lock().unwrap(), "one\ntwo");
    }

    #[test]
    fn a_fields_doc_comment_is_its_description() {
        Owner::new().with(|| {
            assert_eq!(
                field(&card(), "raised").description(),
                Some("Whether the card is raised.")
            );
        });
    }

    #[test]
    fn a_field_with_no_doc_comment_has_no_description() {
        Owner::new().with(|| {
            assert_eq!(field(&card(), "width").description(), None);
        });
    }

    #[test]
    fn a_reset_puts_every_field_back() {
        Owner::new().with(|| {
            let story = card();
            text(&story, "heading").set("Porch".to_string());
            text(&story, "label").set("Deck".to_string());
            story.arg("card").unwrap().reset();
            assert_eq!(
                [
                    text(&story, "heading").get_untracked(),
                    text(&story, "label").get_untracked()
                ],
                ["Yard", "Patio"]
            );
        });
    }

    #[test]
    fn a_struct_arg_keeps_its_type_as_the_story_wrote_it() {
        Owner::new().with(|| {
            assert_eq!(card().arg("card").unwrap().ty(), "Signal<Fields>");
        });
    }

    #[test]
    fn a_fields_type_is_as_the_struct_wrote_it() {
        Owner::new().with(|| {
            assert_eq!(field(&card(), "heading").ty(), "&'static str");
        });
    }

    /// The seed is not `Shade`'s values in any story, so a test can tell
    /// where the fields started.
    #[derive(Clone, Debug, StoryArg)]
    #[story_arg(seed = Shade { ink: "#111111", depth: 1.0 })]
    struct Shade {
        #[story_arg(color)]
        ink: &'static str,
        depth: f64,
    }

    #[derive(Clone, Debug, StoryArg)]
    struct Layered {
        label: String,
        /// The heading's look.
        shade: Shade,
    }

    fn layers() -> Layered {
        Layered {
            label: "Patio".to_string(),
            shade: Shade {
                ink: "#243832",
                depth: 2.0,
            },
        }
    }

    #[story(layered = layers())]
    fn layered(layered: Signal<Layered>) -> impl IntoView {
        view! {
            <p style:color=move || layered.get().shade.ink data-depth=move || layered.get().shade.depth>
                {move || layered.get().label}
            </p>
        }
    }

    /// The `shade` field of the `layered` arg, as a group.
    fn shade(story: &Story) -> GroupControl {
        group(field_of(group_of(story, "layered"), "shade"))
    }

    /// The `depth` field of `group`.
    fn depth_of(group: GroupControl) -> RwSignal<f64> {
        let ArgControl::Num(depth) = field_of(group, "depth").control() else {
            panic!("`depth` did not get the number control");
        };
        depth
    }

    fn depth(story: &Story) -> RwSignal<f64> {
        depth_of(shade(story))
    }

    #[test]
    fn a_field_that_derives_story_arg_is_a_group_of_its_fields() {
        Owner::new().with(|| {
            let names: Vec<_> = shade(&layered()).args().iter().map(Arg::name).collect();
            assert_eq!(names, ["ink", "depth"]);
        });
    }

    #[test]
    fn a_nested_structs_color_field_is_a_color() {
        Owner::new().with(|| {
            let ink = field_of(shade(&layered()), "ink");
            assert!(matches!(ink.control(), ArgControl::Color(_)));
        });
    }

    #[derive(Clone, Debug, StoryArg)]
    struct Caption {
        text: &'static str,
    }

    #[derive(Clone, Debug, StoryArg)]
    #[story_arg(color)]
    struct Inked {
        ink: &'static str,
        caption: Caption,
    }

    #[story(inked = Inked { ink: "#243832", caption: Caption { text: "Patio" } })]
    fn inked(inked: Inked) -> impl IntoView {
        view! { <p style:color=inked.ink>{inked.caption.text}</p> }
    }

    #[test]
    fn color_on_a_struct_does_not_reach_into_a_nested_one() {
        Owner::new().with(|| {
            let caption = group(field_of(group_of(&inked(), "inked"), "caption"));
            let text = field_of(caption, "text");
            assert!(matches!(text.control(), ArgControl::Text(_)));
        });
    }

    #[test]
    fn a_nested_group_starts_at_its_fields_defaults() {
        let dom = leptotes::dom(|| layered().view());
        assert_eq!(dom.find("p").attr("data-depth"), Some("2"), "{dom}");
    }

    #[test]
    fn an_edit_inside_a_nested_group_reaches_the_story() {
        let dom = leptotes::dom(|| {
            let story = layered();
            depth(&story).set(3.5);
            story.view()
        });
        assert_eq!(dom.find("p").attr("data-depth"), Some("3.5"), "{dom}");
    }

    #[test]
    fn a_reset_puts_a_nested_groups_fields_back() {
        Owner::new().with(|| {
            let story = layered();
            depth(&story).set(3.5);
            story.arg("layered").unwrap().reset();
            assert_eq!(depth(&story).get_untracked(), 2.0);
        });
    }

    #[test]
    fn a_nested_groups_doc_comment_is_its_description() {
        Owner::new().with(|| {
            assert_eq!(
                field_of(group_of(&layered(), "layered"), "shade").description(),
                Some("The heading's look.")
            );
        });
    }

    #[derive(Clone, Debug, StoryArg)]
    struct Lit {
        label: String,
        glow: Option<Shade>,
    }

    fn lit(glow: Option<Shade>) -> Lit {
        Lit {
            label: "Patio".to_string(),
            glow,
        }
    }

    fn lit_view(lit: Signal<Lit>) -> impl IntoView {
        view! { <p data-depth=move || lit.get().glow.map(|glow| glow.depth)>{move || lit.get().label}</p> }
    }

    #[story(lit = lit(Some(Shade { ink: "#243832", depth: 2.0 })))]
    fn lit_on(lit: Signal<Lit>) -> impl IntoView {
        lit_view(lit)
    }

    #[story(lit = lit(None))]
    fn lit_off(lit: Signal<Lit>) -> impl IntoView {
        lit_view(lit)
    }

    /// The `glow` field of the `lit` arg, as a group.
    fn glow(story: &Story) -> GroupControl {
        group(field_of(group_of(story, "lit"), "glow"))
    }

    fn switch(story: &Story) -> RwSignal<bool> {
        field_of(group_of(story, "lit"), "glow")
            .switch()
            .expect("`glow` has no switch")
    }

    fn glow_depth(story: &Story) -> RwSignal<f64> {
        depth_of(glow(story))
    }

    #[test]
    fn an_option_of_a_struct_is_a_group_of_the_structs_fields() {
        Owner::new().with(|| {
            let names: Vec<_> = glow(&lit_on()).args().iter().map(Arg::name).collect();
            assert_eq!(names, ["ink", "depth"]);
        });
    }

    #[test]
    fn a_some_start_switches_the_group_on() {
        Owner::new().with(|| assert!(switch(&lit_on()).get_untracked()));
    }

    #[test]
    fn a_none_start_switches_the_group_off() {
        Owner::new().with(|| assert!(!switch(&lit_off()).get_untracked()));
    }

    #[test]
    fn a_some_start_gives_the_story_its_value() {
        let dom = leptotes::dom(|| lit_on().view());
        assert_eq!(dom.find("p").attr("data-depth"), Some("2"), "{dom}");
    }

    #[test]
    fn switching_the_group_off_gives_the_story_none() {
        let dom = leptotes::dom(|| {
            let story = lit_on();
            switch(&story).set(false);
            story.view()
        });
        assert_eq!(dom.find("p").attr("data-depth"), None, "{dom}");
    }

    #[test]
    fn switching_on_again_brings_back_the_fields_as_they_were_left() {
        let dom = leptotes::dom(|| {
            let story = lit_on();
            glow_depth(&story).set(3.5);
            switch(&story).set(false);
            switch(&story).set(true);
            story.view()
        });
        assert_eq!(dom.find("p").attr("data-depth"), Some("3.5"), "{dom}");
    }

    #[test]
    fn switching_on_from_none_starts_the_fields_at_the_types_seed() {
        let dom = leptotes::dom(|| {
            let story = lit_off();
            switch(&story).set(true);
            story.view()
        });
        assert_eq!(dom.find("p").attr("data-depth"), Some("1"), "{dom}");
    }

    #[test]
    fn a_reset_puts_the_switch_back() {
        Owner::new().with(|| {
            let story = lit_on();
            switch(&story).set(false);
            story.arg("lit").unwrap().reset();
            assert!(switch(&story).get_untracked());
        });
    }

    #[test]
    fn a_reset_puts_an_option_groups_fields_back() {
        Owner::new().with(|| {
            let story = lit_on();
            glow_depth(&story).set(3.5);
            story.arg("lit").unwrap().reset();
            assert_eq!(glow_depth(&story).get_untracked(), 2.0);
        });
    }

    #[test]
    fn a_reset_of_an_arg_that_started_at_none_switches_it_off() {
        Owner::new().with(|| {
            let story = lit_off();
            switch(&story).set(true);
            story.arg("lit").unwrap().reset();
            assert!(!switch(&story).get_untracked());
        });
    }

    #[test]
    fn a_reset_of_an_arg_that_started_at_none_puts_the_fields_at_the_types_seed() {
        Owner::new().with(|| {
            let story = lit_off();
            switch(&story).set(true);
            glow_depth(&story).set(3.5);
            story.arg("lit").unwrap().reset();
            assert_eq!(glow_depth(&story).get_untracked(), 1.0);
        });
    }

    #[test]
    fn a_group_that_is_not_an_option_has_no_switch() {
        Owner::new().with(|| assert!(card().arg("card").unwrap().switch().is_none()));
    }

    fn glow_view(glow: Option<Shade>) -> impl IntoView {
        view! { <p data-depth=glow.map(|glow| glow.depth)>"Patio"</p> }
    }

    #[story]
    fn glowing(glow: Option<Shade>) -> impl IntoView {
        glow_view(glow)
    }

    #[story(glow = Some(Shade { ink: "#243832", depth: 2.0 }))]
    fn glowing_from_the_start(glow: Option<Shade>) -> impl IntoView {
        glow_view(glow)
    }

    #[test]
    fn an_option_parameter_gives_the_story_its_value() {
        let dom = leptotes::dom(|| glowing_from_the_start().view());
        assert_eq!(dom.find("p").attr("data-depth"), Some("2"), "{dom}");
    }

    #[test]
    fn an_option_parameter_with_no_default_starts_switched_off() {
        Owner::new().with(|| {
            let on = glowing().arg("glow").unwrap().switch().expect("a switch");
            assert!(!on.get_untracked());
        });
    }

    #[test]
    fn switching_an_option_parameter_on_from_none_starts_the_fields_at_the_types_seed() {
        let dom = leptotes::dom(|| {
            let story = glowing();
            story
                .arg("glow")
                .unwrap()
                .switch()
                .expect("a switch")
                .set(true);
            story.view()
        });
        assert_eq!(dom.find("p").attr("data-depth"), Some("1"), "{dom}");
    }

    /// The code the story's arg called `name` shows.
    fn code(story: &Story, name: &str) -> String {
        story
            .arg(name)
            .unwrap()
            .code()
            .unwrap_or_else(|| panic!("`{name}` shows no code"))
            .get_untracked()
    }

    #[test]
    fn a_struct_args_code_formats_its_fields() {
        Owner::new().with(|| {
            assert_eq!(
                code(&lit_on(), "lit"),
                "Lit {\n    label: String::from(\"Patio\"),\n    glow: Some(\n        Shade {\n            ink: \"#243832\",\n            depth: 2.0,\n        },\n    ),\n}"
            );
        });
    }

    #[test]
    fn a_struct_args_code_follows_an_edit_to_a_field() {
        Owner::new().with(|| {
            let story = lit_on();
            glow_depth(&story).set(3.5);
            assert_eq!(
                code(&story, "lit"),
                "Lit {\n    label: String::from(\"Patio\"),\n    glow: Some(\n        Shade {\n            ink: \"#243832\",\n            depth: 3.5,\n        },\n    ),\n}"
            );
        });
    }

    #[test]
    fn a_struct_that_is_a_field_of_a_struct_arg_has_no_code() {
        Owner::new().with(|| {
            let shade = field_of(group_of(&layered(), "layered"), "shade");
            assert!(shade.code().is_none(), "`shade` shows code");
        });
    }

    #[test]
    fn an_option_args_code_is_none_while_it_is_off() {
        Owner::new().with(|| assert_eq!(code(&glowing(), "glow"), "None"));
    }

    #[test]
    fn an_option_args_code_is_the_struct_in_some_while_it_is_on() {
        Owner::new().with(|| {
            assert_eq!(
                code(&glowing_from_the_start(), "glow"),
                "Some(\n    Shade {\n        ink: \"#243832\",\n        depth: 2.0,\n    },\n)"
            );
        });
    }

    #[derive(Clone, Debug, StoryArg)]
    struct Sample {
        on: bool,
        count: f64,
        title: String,
        tag: &'static str,
        size: Bounded,
        ink: Color,
        mode: Choice<&'static str>,
        #[story_arg(skip)]
        version: u32,
    }

    fn sample_value() -> Sample {
        Sample {
            on: true,
            count: 2.5,
            title: "Hello".into(),
            tag: "v1",
            size: Bounded::new(1.0).min(0.0).max(2.0),
            ink: Color::from("#243832"),
            mode: Choice::coded([("Mode::Fast", "fast"), ("Mode::Safe", "safe")]),
            version: 7,
        }
    }

    #[story(sample = sample_value())]
    fn sample_story(sample: Sample) -> impl IntoView {
        view! { <p>{sample.title}</p> }
    }

    #[test]
    fn a_struct_with_every_leaf_and_skipped_field_formats_code_with_string_from() {
        Owner::new().with(|| {
            assert_eq!(
                code(&sample_story(), "sample"),
                format!("{:#?}", sample_value()).replacen(
                    "title: \"Hello\"",
                    "title: String::from(\"Hello\")",
                    1
                ),
            );
        });
    }

    #[test]
    fn a_string_field_formats_as_string_from_while_str_stays_a_literal() {
        #[derive(Clone, Debug, StoryArg)]
        struct Entry {
            label: &'static str,
            body: String,
        }

        #[story(entry = Entry { label: "main.rs", body: "let x = \"hi\";\n".into() })]
        fn entry_story(entry: Entry) -> impl IntoView {
            view! { <p>{entry.label}{entry.body}</p> }
        }

        Owner::new().with(|| {
            assert_eq!(
                code(&entry_story(), "entry"),
                "Entry {\n    label: \"main.rs\",\n    body: String::from(\"let x = \\\"hi\\\";\\n\"),\n}"
            );
        });
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod list_tests {
    use super::*;

    #[derive(Clone, Debug, StoryArg)]
    #[story_arg(seed = Tab { label: "New", width: 1.0 })]
    struct Tab {
        label: &'static str,
        width: f64,
    }

    #[story(tabs = vec![Tab { label: "Rust", width: 2.0 }, Tab { label: "TOML", width: 3.0 }])]
    fn tabs(tabs: Signal<Vec<Tab>>) -> impl IntoView {
        view! {
            <ul>
                {move || {
                    tabs.get()
                        .into_iter()
                        .map(|tab| view! { <li data-width=tab.width>{tab.label}</li> })
                        .collect_view()
                }}
            </ul>
        }
    }

    fn list(story: &Story) -> ListControl {
        let ArgControl::List(list) = story.arg("tabs").expect("the arg").control() else {
            panic!("`tabs` did not get the list control");
        };
        list
    }

    #[test]
    fn adding_an_item_gives_the_story_one_more_at_the_seed() {
        let dom = leptotes::dom(|| {
            let story = tabs();
            list(&story).add();
            story.view()
        });
        assert_eq!(dom.texts("li"), ["Rust", "TOML", "New"], "{dom}");
    }

    #[test]
    fn a_list_arg_gives_the_story_its_start_items() {
        let dom = leptotes::dom(|| tabs().view());
        assert_eq!(dom.texts("li"), ["Rust", "TOML"], "{dom}");
    }

    #[story]
    fn no_tabs(tabs: Vec<Tab>) -> impl IntoView {
        view! { <p>{tabs.len()}</p> }
    }

    #[test]
    fn a_list_arg_with_no_default_starts_empty() {
        let dom = leptotes::dom(|| no_tabs().view());
        assert_eq!(dom.find("p").text(), "0", "{dom}");
    }

    #[test]
    fn removing_an_item_takes_it_out_of_the_story() {
        let dom = leptotes::dom(|| {
            let story = tabs();
            list(&story).remove(0);
            story.view()
        });
        assert_eq!(dom.texts("li"), ["TOML"], "{dom}");
    }

    #[test]
    fn removing_past_the_last_item_changes_nothing() {
        let dom = leptotes::dom(|| {
            let story = tabs();
            list(&story).remove(2);
            story.view()
        });
        assert_eq!(dom.texts("li"), ["Rust", "TOML"], "{dom}");
    }

    /// The field called `name` of the list's item at `index`.
    fn item_field(story: &Story, index: usize, name: &str) -> ArgControl {
        let item = list(story).items()[index];
        let ArgControl::Group(fields) = item.control() else {
            panic!("item {index} is not a group");
        };
        fields.arg(name).expect("the field").control()
    }

    fn width(story: &Story, index: usize) -> RwSignal<f64> {
        let ArgControl::Num(width) = item_field(story, index, "width") else {
            panic!("`width` did not get the number control");
        };
        width
    }

    #[test]
    fn an_edit_to_an_items_field_reaches_the_story() {
        let dom = leptotes::dom(|| {
            let story = tabs();
            width(&story, 1).set(5.0);
            story.view()
        });
        assert_eq!(
            dom.attrs("li", "data-width"),
            [Some("2"), Some("5")],
            "{dom}"
        );
    }

    #[test]
    fn an_added_item_has_controls_of_its_own() {
        let dom = leptotes::dom(|| {
            let story = tabs();
            list(&story).add();
            width(&story, 2).set(5.0);
            story.view()
        });
        assert_eq!(
            dom.attrs("li", "data-width"),
            [Some("2"), Some("3"), Some("5")],
            "{dom}"
        );
    }

    fn names(story: &Story) -> Vec<&'static str> {
        list(story).items().iter().map(Arg::name).collect()
    }

    #[test]
    fn each_item_is_named_by_its_place() {
        Owner::new().with(|| assert_eq!(names(&tabs()), ["tabs[0]", "tabs[1]"]));
    }

    #[test]
    fn an_item_after_one_removed_is_named_by_its_new_place() {
        Owner::new().with(|| {
            let story = tabs();
            list(&story).remove(0);
            assert_eq!(names(&story), ["tabs[0]"]);
        });
    }

    #[test]
    fn each_items_type_is_the_struct() {
        Owner::new().with(|| {
            let types: Vec<_> = list(&tabs()).items().iter().map(Arg::ty).collect();
            assert_eq!(types, ["Tab", "Tab"]);
        });
    }

    #[test]
    fn reset_puts_back_the_start_items_at_their_start_values() {
        let dom = leptotes::dom(|| {
            let story = tabs();
            width(&story, 0).set(5.0);
            list(&story).remove(1);
            list(&story).add();
            story.arg("tabs").unwrap().reset();
            story.view()
        });
        assert_eq!(
            dom.attrs("li", "data-width"),
            [Some("2"), Some("3")],
            "{dom}"
        );
    }

    #[test]
    fn reset_after_an_add_takes_the_added_item_out() {
        let dom = leptotes::dom(|| {
            let story = tabs();
            list(&story).add();
            story.arg("tabs").unwrap().reset();
            story.view()
        });
        assert_eq!(dom.texts("li"), ["Rust", "TOML"], "{dom}");
    }

    #[test]
    fn reset_after_every_item_is_replaced_puts_the_start_items_back() {
        let dom = leptotes::dom(|| {
            let story = tabs();
            let tabs = list(&story);
            tabs.remove(0);
            tabs.remove(0);
            tabs.add();
            tabs.add();
            story.arg("tabs").unwrap().reset();
            story.view()
        });
        assert_eq!(dom.texts("li"), ["Rust", "TOML"], "{dom}");
    }

    /// How many times a reader of `count` runs, once before `act` and once
    /// after.
    fn runs(count: impl Fn() + Send + Sync + 'static, act: impl FnOnce()) -> usize {
        let runs = StoredValue::new(0);
        let reader = Memo::new(move |_| {
            count();
            runs.update_value(|n| *n += 1);
        });
        reader.get();
        act();
        reader.get();
        runs.get_value()
    }

    #[test]
    fn a_reset_of_an_unedited_list_writes_nothing() {
        Owner::new().with(|| {
            let story = tabs();
            let tabs = list(&story);
            let arg = story.arg("tabs").unwrap();
            assert_eq!(runs(move || drop(tabs.items()), || arg.reset()), 1);
        });
    }

    #[test]
    fn an_add_redraws_what_reads_the_lists_items() {
        Owner::new().with(|| {
            let tabs = list(&tabs());
            assert_eq!(runs(move || drop(tabs.items()), || tabs.add()), 2);
        });
    }

    #[story(tabs = vec![Tab { label: "Rust", width: 2.0 }])]
    fn tab_count(tabs: Vec<Tab>) -> impl IntoView {
        view! { <p>{tabs.len()}</p> }
    }

    #[test]
    fn a_list_parameter_taken_as_a_value_gets_its_items() {
        let dom = leptotes::dom(|| tab_count().view());
        assert_eq!(dom.find("p").text(), "1", "{dom}");
    }

    #[test]
    fn a_list_args_code_writes_a_vec_macro_expression() {
        Owner::new().with(|| {
            let story = no_tabs();
            let code = story.arg("tabs").unwrap().code().expect("code");
            assert_eq!(code.get_untracked(), "vec![]");

            list(&story).add();
            assert_eq!(
                code.get_untracked(),
                "vec![\n    Tab {\n        label: \"New\",\n        width: 1.0,\n    },\n]"
            );
        });
    }

    #[derive(Clone, Debug, StoryArg)]
    struct Bar {
        tabs: Vec<Tab>,
    }

    #[story(bar = Bar { tabs: vec![Tab { label: "Rust", width: 2.0 }] })]
    fn bar(bar: Signal<Bar>) -> impl IntoView {
        view! { <p>{move || bar.get().tabs.len()}</p> }
    }

    fn bar_tabs(story: &Story) -> Arg {
        let ArgControl::Group(fields) = story.arg("bar").unwrap().control() else {
            panic!("`bar` is not a group");
        };
        fields.arg("tabs").expect("the field")
    }

    #[test]
    fn adding_to_a_list_field_reaches_the_story() {
        let dom = leptotes::dom(|| {
            let story = bar();
            let ArgControl::List(tabs) = bar_tabs(&story).control() else {
                panic!("`tabs` did not get the list control");
            };
            tabs.add();
            story.view()
        });
        assert_eq!(dom.find("p").text(), "2", "{dom}");
    }

    #[test]
    fn an_item_shows_no_code() {
        Owner::new().with(|| {
            let story = tabs();
            list(&story).add();
            let shown: Vec<_> = list(&story)
                .items()
                .iter()
                .map(|item| item.code().is_some())
                .collect();
            assert_eq!(shown, [false, false, false]);
        });
    }

    #[test]
    fn a_list_field_shows_no_code() {
        Owner::new().with(|| {
            let code = bar_tabs(&bar()).code().map(|code| code.get_untracked());
            assert_eq!(code, None);
        });
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod enum_tests {
    use super::*;

    #[derive(Clone, Debug, StoryArg)]
    #[story_arg(seed = Code::Plain)]
    enum Code {
        Plain,
        Text(
            /// Lines of plain text.
            #[story_arg(lines = 6)]
            String,
        ),
        Html(String),
        Custom {
            label: &'static str,
            #[story_arg(skip)]
            version: u32,
        },
    }

    #[story(code = Code::Text("cargo test".into()))]
    fn snippet(code: Signal<Code>) -> impl IntoView {
        view! {
            <p>
                {move || match code.get() {
                    Code::Plain => "plain".to_string(),
                    Code::Text(text) => format!("text:{text}"),
                    Code::Html(html) => format!("html:{html}"),
                    Code::Custom { label, version } => format!("custom:{label}:{version}"),
                }}
            </p>
        }
    }

    fn variant_of(story: &Story, name: &str) -> VariantControl {
        let ArgControl::Variant(variant) = story.arg(name).unwrap().control() else {
            panic!("`{name}` did not get the variant control");
        };
        variant
    }

    use super::test_controls::text_control as text_of;

    #[test]
    fn an_enum_arg_starts_at_its_given_variant_and_values() {
        let dom = leptotes::dom(|| {
            let story = snippet();
            let code = variant_of(&story, "code");
            assert_eq!(code.labels(), ["Plain", "Text", "Html", "Custom"]);
            assert_eq!(code.selected(), 1);
            assert_eq!(code.args().len(), 1);
            assert_eq!(code.arg("0").map(|arg| arg.name()), Some("0"));
            story.view()
        });
        assert_eq!(dom.find("p").text(), "text:cargo test", "{dom}");
    }

    #[test]
    fn a_variant_field_with_lines_and_doc_comment_keeps_rows_and_description() {
        Owner::new().with(|| {
            let story = snippet();
            let field = variant_of(&story, "code").arg("0").expect("tuple field 0");
            assert_eq!(field.rows(), Some(6));
            assert_eq!(field.description(), Some("Lines of plain text."));
        });
    }

    #[test]
    fn switching_variants_starts_another_variants_fields_at_default() {
        let dom = leptotes::dom(|| {
            let story = snippet();
            let code = variant_of(&story, "code");
            code.select(3);
            story.view()
        });
        assert_eq!(dom.find("p").text(), "custom::0", "{dom}");
    }

    #[test]
    fn switching_between_matching_variants_carries_field_values_across() {
        let dom = leptotes::dom(|| {
            let story = snippet();
            let code = variant_of(&story, "code");
            text_of(code.arg("0").unwrap()).set("<b>hi</b>".into());

            code.select(2);

            assert_eq!(text_of(code.arg("0").unwrap()).get_untracked(), "<b>hi</b>");
            story.view()
        });
        assert_eq!(dom.find("p").text(), "html:<b>hi</b>", "{dom}");
    }

    #[test]
    fn switching_between_variants_with_different_shapes_keeps_each_variants_edited_fields() {
        let dom = leptotes::dom(|| {
            let story = snippet();
            let code = variant_of(&story, "code");
            text_of(code.arg("0").unwrap()).set("edited text".into());
            code.select(3);
            text_of(code.arg("label").unwrap()).set("Shell".into());
            code.select(1);
            assert_eq!(
                text_of(code.arg("0").unwrap()).get_untracked(),
                "edited text"
            );
            code.select(3);
            story.view()
        });
        assert_eq!(dom.find("p").text(), "custom:Shell:0", "{dom}");
    }

    #[derive(Clone, Debug, PartialEq, StoryArg)]
    #[story_arg(seed = CarryLeaf { flag: false, count: 0.0, size: "0.5rem" })]
    struct CarryLeaf {
        flag: bool,
        count: f64,
        #[story_arg(length(min = 0, max = 1, step = 0.25, unit = "rem"))]
        size: &'static str,
    }

    impl Default for CarryLeaf {
        fn default() -> Self {
            Self {
                flag: false,
                count: 0.0,
                size: "0.5rem",
            }
        }
    }

    #[derive(Clone, Debug, PartialEq, StoryArg)]
    enum InnerPick {
        A(String),
        B(String),
    }

    impl Default for InnerPick {
        fn default() -> Self {
            Self::A(String::new())
        }
    }

    #[derive(Clone, Debug, StoryArg)]
    enum CarryControls {
        Left {
            flag: bool,
            num: f64,
            #[story_arg(color)]
            ink: &'static str,
            leaf: CarryLeaf,
            opt: Option<CarryLeaf>,
            inner: InnerPick,
        },
        Right {
            flag: bool,
            num: f64,
            #[story_arg(color)]
            ink: &'static str,
            leaf: CarryLeaf,
            opt: Option<CarryLeaf>,
            inner: InnerPick,
        },
        NoSwitch {
            flag: bool,
            num: f64,
            #[story_arg(color)]
            ink: &'static str,
            leaf: CarryLeaf,
            opt: CarryLeaf,
            inner: InnerPick,
        },
    }

    #[story(
        item = CarryControls::Left {
            flag: false,
            num: 1.0,
            ink: "#111",
            leaf: CarryLeaf { flag: false, count: 1.0, size: "0.5rem" },
            opt: None,
            inner: InnerPick::A("start".into()),
        }
    )]
    fn carry_controls_story(item: Signal<CarryControls>) -> impl IntoView {
        view! { <p>{move || format!("{:?}", item.get())}</p> }
    }

    #[test]
    fn switching_matching_variants_carries_every_supported_control_kind() {
        Owner::new().with(|| {
            let story = carry_controls_story();
            let controls = story.controls();
            let item = controls.arg("item");
            item.field("flag").set_bool(true);
            item.field("num").set_num(42.0);
            item.field("ink").set_color("#abc");
            item.field("leaf").field("flag").set_bool(true);
            item.field("leaf").field("count").set_num(7.0);
            item.field("leaf").field("size").set_num(0.75);
            item.field("opt").set_switch(true);
            item.field("opt").field("count").set_num(9.0);
            item.field("inner").select(1);
            item.field("inner").field("0").set_text("carried");

            item.select(1);

            assert!(item.field("flag").bool());
            assert_eq!(item.field("num").num(), 42.0);
            assert_eq!(item.field("ink").color().as_str(), "#abc");
            assert!(item.field("leaf").field("flag").bool());
            assert_eq!(item.field("leaf").field("count").num(), 7.0);
            assert_eq!(item.field("leaf").field("size").bounded().value, 0.75);
            assert!(item.field("opt").switch());
            assert_eq!(item.field("opt").field("count").num(), 9.0);
            assert_eq!(item.field("inner").selected(), 1);
            assert_eq!(item.field("inner").field("0").text(), "carried");
        });
    }

    #[test]
    fn switching_to_a_variant_with_a_mismatched_switch_does_not_carry_any_field() {
        Owner::new().with(|| {
            let story = carry_controls_story();
            let controls = story.controls();
            let item = controls.arg("item");
            item.field("flag").set_bool(true);
            item.field("num").set_num(42.0);

            item.select(2);

            assert!(!item.field("flag").bool());
            assert_eq!(item.field("num").num(), 0.0);
        });
    }

    #[derive(Clone, Debug, StoryArg)]
    enum KindMismatch {
        Color(#[story_arg(color)] &'static str),
        Plain(&'static str),
    }

    #[story(item = KindMismatch::Color("#fff"))]
    fn kind_mismatch_story(item: Signal<KindMismatch>) -> impl IntoView {
        view! { <p>{move || format!("{:?}", item.get())}</p> }
    }

    #[test]
    fn switching_variants_does_not_carry_between_different_control_kinds() {
        Owner::new().with(|| {
            let story = kind_mismatch_story();
            let controls = story.controls();
            let item = controls.arg("item");
            item.field("0").set_color("#123");

            item.select(1);

            assert_eq!(item.field("0").text(), "");
        });
    }

    #[derive(Clone, Debug, PartialEq, StoryArg)]
    enum OtherLabels {
        X(String),
        Y(String),
    }

    impl Default for OtherLabels {
        fn default() -> Self {
            Self::X(String::new())
        }
    }

    #[derive(Clone, Debug, PartialEq, StoryArg)]
    enum OtherFields {
        A(bool),
        B(bool),
    }

    impl Default for OtherFields {
        fn default() -> Self {
            Self::A(false)
        }
    }

    #[derive(Clone, Debug, PartialEq, StoryArg)]
    enum FewerVariants {
        A(String),
    }

    impl Default for FewerVariants {
        fn default() -> Self {
            Self::A(String::new())
        }
    }

    #[derive(Clone, Debug, StoryArg)]
    enum NestedVariantMismatch {
        One(InnerPick),
        DiffLabels(OtherLabels),
        DiffFields(OtherFields),
        DiffCount(FewerVariants),
    }

    #[story(item = NestedVariantMismatch::One(InnerPick::B("hi".into())))]
    fn nested_variant_mismatch_story(item: Signal<NestedVariantMismatch>) -> impl IntoView {
        view! { <p>{move || format!("{:?}", item.get())}</p> }
    }

    #[test]
    fn switching_variants_does_not_carry_nested_enums_with_different_labels_or_fields() {
        Owner::new().with(|| {
            let story = nested_variant_mismatch_story();
            let controls = story.controls();
            let item = controls.arg("item");

            // Different labels with the same field shape must not carry.
            item.select(1);
            assert_eq!(item.field("0").selected(), 0);
            assert_eq!(item.field("0").field("0").text(), "");

            // Same labels with different field shapes must not carry.
            item.select(0);
            item.select(2);
            assert_eq!(item.field("0").selected(), 0);

            // Matching prefix of variants with different variant count must not carry.
            item.select(0);
            item.field("0").select(0);
            item.field("0").field("0").set_text("hello");
            item.select(3);
            assert_eq!(item.field("0").field("0").text(), "");
        });
    }

    #[derive(Clone, Debug, StoryArg)]
    enum PrefixArity {
        One(String),
        Two(String, bool),
    }

    #[story(item = PrefixArity::One("hello".into()))]
    fn prefix_arity_story(item: Signal<PrefixArity>) -> impl IntoView {
        view! { <p>{move || format!("{:?}", item.get())}</p> }
    }

    #[test]
    fn switching_variants_with_different_arities_does_not_carry_a_matching_prefix() {
        Owner::new().with(|| {
            let story = prefix_arity_story();
            let controls = story.controls();
            let item = controls.arg("item");
            item.field("0").set_text("edited");

            item.select(1);

            assert_eq!(item.field("0").text(), "");
        });
    }

    #[derive(Clone, Debug, Default, StoryArg)]
    struct GroupA {
        label: String,
        count: f64,
    }

    #[derive(Clone, Debug, Default, StoryArg)]
    struct GroupB {
        label: String,
        active: bool,
    }

    #[derive(Clone, Debug, StoryArg)]
    enum MismatchedGroup {
        First { inner: GroupA },
        Second { inner: GroupB },
    }

    #[story(item = MismatchedGroup::First { inner: GroupA { label: "hi".into(), count: 2.0 } })]
    fn mismatched_group_story(item: Signal<MismatchedGroup>) -> impl IntoView {
        view! { <p>{move || format!("{:?}", item.get())}</p> }
    }

    #[test]
    fn switching_variants_does_not_carry_groups_with_different_inner_fields() {
        Owner::new().with(|| {
            let story = mismatched_group_story();
            let controls = story.controls();
            let item = controls.arg("item");
            item.field("inner").field("label").set_text("edited");

            item.select(1);

            assert_eq!(item.field("inner").field("label").text(), "");
        });
    }

    #[test]
    fn selecting_an_out_of_range_variant_is_ignored() {
        Owner::new().with(|| {
            let story = snippet();
            let code = variant_of(&story, "code");
            code.select(code.labels().len());
            assert_eq!(code.selected(), 1);
        });
    }

    #[test]
    fn resetting_an_enum_arg_triggers_track_reset() {
        Owner::new().with(|| {
            let story = snippet();
            let arg = story.arg("code").unwrap();
            let runs = StoredValue::new(0usize);
            let watcher = Memo::new(move |_| {
                arg.track_reset();
                runs.update_value(|count| *count += 1);
            });
            watcher.get();
            arg.reset();
            watcher.get();
            assert_eq!(runs.get_value(), 2);
        });
    }

    #[test]
    fn resetting_an_enum_arg_puts_back_the_start_variant_and_every_variants_fields() {
        Owner::new().with(|| {
            let story = snippet();
            let arg = story.arg("code").unwrap();
            let code = variant_of(&story, "code");
            text_of(code.arg("0").unwrap()).set("changed".into());
            code.select(2);
            text_of(code.arg("0").unwrap()).set("<b>x</b>".into());
            code.select(3);
            text_of(code.arg("label").unwrap()).set("Shell".into());

            arg.reset();

            assert_eq!(code.selected(), 1);
            assert_eq!(
                text_of(code.arg("0").unwrap()).get_untracked(),
                "cargo test"
            );
            // Switching via Plain (unit) avoids carrying Text's start value into Html.
            code.select(0);
            code.select(2);
            assert_eq!(text_of(code.arg("0").unwrap()).get_untracked(), "");
            code.select(3);
            assert_eq!(text_of(code.arg("label").unwrap()).get_untracked(), "");
        });
    }

    #[test]
    fn an_enum_args_copy_code_qualifies_each_variant_with_the_type_name() {
        Owner::new().with(|| {
            let story = snippet();
            let code_sig = story.arg("code").unwrap().code().expect("code");
            let code = variant_of(&story, "code");
            assert_eq!(
                code_sig.get_untracked(),
                "Code::Text(\n    String::from(\"cargo test\"),\n)"
            );

            code.select(0);
            assert_eq!(code_sig.get_untracked(), "Code::Plain");

            code.select(3);
            text_of(code.arg("label").unwrap()).set("Shell".into());
            assert_eq!(
                code_sig.get_untracked(),
                "Code::Custom {\n    label: \"Shell\",\n    version: 0,\n}"
            );
        });
    }

    #[derive(Clone, Debug, StoryArg)]
    struct Card {
        title: &'static str,
        code: Code,
    }

    #[story(card = Card { title: "Demo", code: Code::Html("<b>hi</b>".into()) })]
    fn card_story(card: Card) -> impl IntoView {
        view! { <p>{card.title}</p> }
    }

    #[test]
    fn an_enum_field_inside_a_struct_has_no_code_and_qualifies_in_the_structs_code() {
        Owner::new().with(|| {
            let story = card_story();
            let ArgControl::Group(fields) = story.arg("card").unwrap().control() else {
                panic!("`card` is not a group");
            };
            assert!(fields.arg("code").unwrap().code().is_none());
            assert_eq!(
                story.arg("card").unwrap().code().unwrap().get_untracked(),
                "Card {\n    title: \"Demo\",\n    code: Code::Html(\n        String::from(\"<b>hi</b>\"),\n    ),\n}"
            );
        });
    }

    #[story(maybe = None, items = vec![Code::Html("<b>a</b>".into())])]
    fn containers(maybe: Signal<Option<Code>>, items: Signal<Vec<Code>>) -> impl IntoView {
        view! { <p>{move || maybe.get().is_some()}{move || items.get().len()}</p> }
    }

    #[test]
    fn option_and_vec_of_a_seeded_enum_work_and_format_qualified_code() {
        Owner::new().with(|| {
            let story = containers();
            let maybe = story.arg("maybe").unwrap();
            assert_eq!(maybe.code().unwrap().get_untracked(), "None");
            maybe.switch().unwrap().set(true);
            assert_eq!(
                maybe.code().unwrap().get_untracked(),
                "Some(\n    Code::Plain,\n)"
            );

            let items_arg = story.arg("items").unwrap();
            let ArgControl::List(list) = items_arg.control() else {
                panic!("`items` is not a list");
            };
            list.add();
            assert_eq!(
                items_arg.code().unwrap().get_untracked(),
                "vec![\n    Code::Html(\n        String::from(\"<b>a</b>\"),\n    ),\n    Code::Plain,\n]"
            );
        });
    }

    #[story(code = Code::Custom { label: "Start", version: 7 })]
    fn custom_start(code: Code) -> impl IntoView {
        view! {
            <p>
                {match code {
                    Code::Custom { label, version } => format!("{label}:{version}"),
                    _ => String::new(),
                }}
            </p>
        }
    }

    #[test]
    fn a_start_variant_keeps_its_skipped_field_value() {
        let dom = leptotes::dom(|| {
            let story = custom_start();
            assert_eq!(
                story.arg("code").unwrap().code().unwrap().get_untracked(),
                "Code::Custom {\n    label: \"Start\",\n    version: 7,\n}"
            );
            story.view()
        });
        assert_eq!(dom.find("p").text(), "Start:7", "{dom}");
    }

    #[derive(Clone, Debug, StoryArg)]
    #[story_arg(color)]
    enum Accent {
        None,
        Tint(&'static str),
    }

    #[story(accent = Accent::Tint("#243832"))]
    fn accented(accent: Accent) -> impl IntoView {
        view! { <p>{format!("{accent:?}")}</p> }
    }

    #[test]
    fn a_color_enum_makes_its_str_fields_colors() {
        Owner::new().with(|| {
            let story = accented();
            let field = variant_of(&story, "accent").arg("0").expect("tuple field");
            assert!(matches!(field.control(), ArgControl::Color(_)));
        });
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod pair_tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq, StoryArg)]
    #[story_arg(seed = Code::Plain)]
    enum Code {
        Plain,
        Text(String),
    }

    #[story(tab = ("Shell", Code::Text("cargo test".into())))]
    fn tab_story(tab: Signal<(&'static str, Code)>) -> impl IntoView {
        view! {
            <p>
                {move || {
                    let (label, code) = tab.get();
                    match code {
                        Code::Plain => format!("{label}:plain"),
                        Code::Text(text) => format!("{label}:{text}"),
                    }
                }}
            </p>
        }
    }

    #[story(pair = ("Shell", 2.0))]
    fn value_pair(pair: (&'static str, f64)) -> impl IntoView {
        view! { <p>{format!("{}:{}", pair.0, pair.1)}</p> }
    }

    use super::test_controls::{group_control as group_of, text_control as text_of};

    #[test]
    fn a_pair_arg_is_a_group_of_two_controls_and_feeds_the_story() {
        let dom = leptotes::dom(|| {
            let story = tab_story();
            let group = group_of(story.arg("tab").unwrap());
            let names: Vec<_> = group.args().iter().map(Arg::name).collect();
            let types: Vec<_> = group.args().iter().map(Arg::ty).collect();
            assert_eq!(names, ["0", "1"]);
            assert_eq!(types, ["&str", "Code"]);

            text_of(group.arg("0").unwrap()).set("Rust".into());
            let ArgControl::Variant(code) = group.arg("1").unwrap().control() else {
                panic!("pair element 1 did not get a variant control");
            };
            text_of(code.arg("0").unwrap()).set("cargo clippy".into());
            story.view()
        });
        assert_eq!(dom.find("p").text(), "Rust:cargo clippy", "{dom}");
    }

    #[test]
    fn a_pair_arg_as_value_binds_to_the_story() {
        let dom = leptotes::dom(|| value_pair().view());
        assert_eq!(dom.find("p").text(), "Shell:2", "{dom}");
    }

    #[test]
    fn a_pair_args_copy_code_formats_a_tuple_with_qualified_enum_variants() {
        Owner::new().with(|| {
            let story = tab_story();
            assert_eq!(
                story.arg("tab").unwrap().code().unwrap().get_untracked(),
                "(\n    \"Shell\",\n    Code::Text(\n        String::from(\"cargo test\"),\n    ),\n)"
            );
        });
    }

    #[derive(Clone, Debug, StoryArg)]
    struct Panel {
        entry: (&'static str, Code),
    }

    #[story(panel = Panel { entry: ("Shell", Code::Plain) })]
    fn panel_story(panel: Panel) -> impl IntoView {
        view! { <p>{panel.entry.0}</p> }
    }

    #[test]
    fn a_pair_field_inside_a_struct_has_no_code_and_formats_in_the_structs_code() {
        Owner::new().with(|| {
            let story = panel_story();
            let fields = group_of(story.arg("panel").unwrap());
            assert!(fields.arg("entry").unwrap().code().is_none());
            assert_eq!(
                story.arg("panel").unwrap().code().unwrap().get_untracked(),
                "Panel {\n    entry: (\n        \"Shell\",\n        Code::Plain,\n    ),\n}"
            );
        });
    }

    #[story(tabs = vec![("Shell", Code::Text("cargo test".into()))])]
    fn code_tabs(tabs: Signal<Vec<(&'static str, Code)>>) -> impl IntoView {
        view! {
            <p>
                {move || {
                    tabs.get()
                        .into_iter()
                        .map(|(label, code)| format!("{label}={code:?}"))
                        .collect::<Vec<_>>()
                        .join(",")
                }}
            </p>
        }
    }

    #[test]
    fn a_vec_of_pairs_is_a_list_whose_add_seeds_both_elements() {
        let dom = leptotes::dom(|| {
            let story = code_tabs();
            let arg = story.arg("tabs").unwrap();
            let ArgControl::List(list) = arg.control() else {
                panic!("`tabs` did not get a list control");
            };
            let first = list.items()[0];
            assert_eq!(first.name(), "tabs[0]");
            assert_eq!(first.ty(), "(&str, Code)");
            assert!(first.code().is_none());

            list.add();
            assert_eq!(
                arg.code().unwrap().get_untracked(),
                "vec![\n    (\n        \"Shell\",\n        Code::Text(\n            String::from(\"cargo test\"),\n        ),\n    ),\n    (\n        \"\",\n        Code::Plain,\n    ),\n]"
            );
            story.view()
        });
        assert_eq!(
            dom.find("p").text(),
            "Shell=Text(\"cargo test\"),=Plain",
            "{dom}"
        );
    }

    #[story(maybe = None)]
    fn optional_pair(maybe: Signal<Option<(&'static str, Code)>>) -> impl IntoView {
        view! { <p>{move || format!("{:?}", maybe.get())}</p> }
    }

    #[test]
    fn an_option_of_a_pair_starts_none_and_switches_on_at_its_seed() {
        Owner::new().with(|| {
            let story = optional_pair();
            let arg = story.arg("maybe").unwrap();
            assert_eq!(arg.code().unwrap().get_untracked(), "None");

            arg.switch().unwrap().set(true);
            assert_eq!(
                arg.code().unwrap().get_untracked(),
                "Some(\n    (\n        \"\",\n        Code::Plain,\n    ),\n)"
            );
        });
    }

    #[test]
    fn a_tuple_variant_field_keeps_its_index_name_and_carries_its_label() {
        #[derive(Clone, Debug, StoryArg)]
        enum Snippet {
            Text(#[story_arg(name = "code", lines)] String),
        }

        #[story(snippet = Snippet::Text("hi".into()))]
        fn labelled_variant(snippet: Snippet) -> impl IntoView {
            view! { <p>{format!("{snippet:?}")}</p> }
        }

        Owner::new().with(|| {
            let story = labelled_variant();
            let ArgControl::Variant(variant) = story.arg("snippet").unwrap().control() else {
                panic!("`snippet` did not get a variant control");
            };
            let field = variant.arg("0").expect("tuple field");
            assert_eq!(field.name(), "0");
            assert_eq!(field.label(), Some("code"));
            assert_eq!(field.rows(), Some(4));
        });
    }

    #[test]
    fn pair_fields_label_pair_option_and_vec_items_including_added_ones() {
        #[story(
            tab(
                default = ("Shell", Code::Text("cargo test".into())),
                fields = ("label", "code"),
            ),
            maybe(fields = ("label", "code")),
            tabs(
                default = vec![("Shell", Code::Plain)],
                fields = ("label", "code"),
            ),
        )]
        fn labelled_pairs(
            tab: Signal<(&'static str, Code)>,
            maybe: Signal<Option<(&'static str, Code)>>,
            tabs: Signal<Vec<(&'static str, Code)>>,
        ) -> impl IntoView {
            view! { <p>{move || tab.get().0}{move || maybe.get().is_some()}{move || tabs.get().len()}</p> }
        }

        Owner::new().with(|| {
            let story = labelled_pairs();

            let pair = group_of(story.arg("tab").unwrap());
            assert_eq!(pair.arg("0").unwrap().label(), Some("label"));
            assert_eq!(pair.arg("1").unwrap().label(), Some("code"));

            let maybe = group_of(story.arg("maybe").unwrap());
            assert_eq!(maybe.arg("0").unwrap().label(), Some("label"));
            assert_eq!(maybe.arg("1").unwrap().label(), Some("code"));

            let ArgControl::List(list) = story.arg("tabs").unwrap().control() else {
                panic!("`tabs` did not get a list control");
            };
            list.add();
            for item in list.items() {
                assert!(item.code().is_none());
                let fields = group_of(item);
                assert_eq!(fields.arg("0").unwrap().label(), Some("label"));
                assert_eq!(fields.arg("1").unwrap().label(), Some("code"));
            }
        });
    }

    #[test]
    #[should_panic(expected = "already has a label")]
    fn a_second_label_on_an_arg_panics() {
        Owner::new().with(|| {
            let _ = Arg::new("0", "String", RwSignal::new(String::new()))
                .with_label("first")
                .with_label("second");
        });
    }

    #[test]
    #[should_panic(expected = "blank label")]
    fn a_blank_label_on_an_arg_panics() {
        Owner::new().with(|| {
            let _ = Arg::new("0", "String", RwSignal::new(String::new())).with_label("   ");
        });
    }

    #[derive(Clone, Debug, PartialEq, StoryArg)]
    enum UnseededCode {
        Text(#[story_arg(name = "code", lines)] String),
        Html(#[story_arg(name = "code", lines)] String),
    }

    #[test]
    fn per_arg_seed_works_for_option_and_vec_without_a_type_seed() {
        #[story(
            maybe(seed = UnseededCode::Text("from option".into())),
            items(
                default = vec![UnseededCode::Html("<b>a</b>".into())],
                seed = UnseededCode::Text("added".into()),
            ),
        )]
        fn unseeded_containers(
            maybe: Signal<Option<UnseededCode>>,
            items: Signal<Vec<UnseededCode>>,
        ) -> impl IntoView {
            view! { <p>{move || format!("{:?}|{:?}", maybe.get(), items.get())}</p> }
        }

        let dom = leptotes::dom(|| {
            let story = unseeded_containers();
            story.view_after(|c| {
                c.arg("maybe").set_switch(true);
                c.arg("items").add();
            })
        });
        assert_eq!(
            dom.find("p").text(),
            "Some(Text(\"from option\"))|[Html(\"<b>a</b>\"), Text(\"added\")]",
            "{dom}"
        );
    }

    #[test]
    fn per_arg_seed_and_fields_work_together_on_option_and_vec_of_unseeded_pairs() {
        #[story(
            maybe(
                seed = ("build.rs", UnseededCode::Text("fn main() {}".into())),
                fields = ("label", "code"),
            ),
            tabs(
                default = vec![("main.rs", UnseededCode::Html("<b>hi</b>".into()))],
                seed = ("New tab", UnseededCode::Text("fn main() {}".into())),
                fields = ("label", "code"),
            ),
        )]
        fn seeded_labelled_pairs(
            maybe: Signal<Option<(&'static str, UnseededCode)>>,
            tabs: Signal<Vec<(&'static str, UnseededCode)>>,
        ) -> impl IntoView {
            view! { <p>{move || format!("{:?}|{:?}", maybe.get(), tabs.get())}</p> }
        }

        let dom = leptotes::dom(|| {
            let story = seeded_labelled_pairs();
            let maybe = group_of(story.arg("maybe").unwrap());
            assert_eq!(maybe.arg("0").unwrap().label(), Some("label"));
            assert_eq!(maybe.arg("1").unwrap().label(), Some("code"));

            let ArgControl::List(list) = story.arg("tabs").unwrap().control() else {
                panic!("`tabs` did not get a list control");
            };
            list.add();
            for item in list.items() {
                let fields = group_of(item);
                assert_eq!(fields.arg("0").unwrap().label(), Some("label"));
                assert_eq!(fields.arg("1").unwrap().label(), Some("code"));
            }

            story.view_after(|c| {
                c.arg("maybe").set_switch(true);
            })
        });
        assert_eq!(
            dom.find("p").text(),
            "Some((\"build.rs\", Text(\"fn main() {}\")))|[(\"main.rs\", Html(\"<b>hi</b>\")), (\"New tab\", Text(\"fn main() {}\"))]",
            "{dom}"
        );
    }

    #[test]
    fn per_arg_seed_overrides_a_types_own_seed() {
        #[story(tabs(seed = ("Custom", Code::Text("cargo test".into()))))]
        fn overridden_seed(tabs: Signal<Vec<(&'static str, Code)>>) -> impl IntoView {
            view! { <p>{move || format!("{:?}", tabs.get())}</p> }
        }

        let dom = leptotes::dom(|| {
            overridden_seed().view_after(|c| {
                c.arg("tabs").add();
            })
        });
        assert_eq!(
            dom.find("p").text(),
            "[(\"Custom\", Text(\"cargo test\"))]",
            "{dom}"
        );
    }

    #[story(
        flags = Vec::new(),
        texts = Vec::new(),
        styles = Vec::new(),
        nested = Vec::new(),
    )]
    fn seeded_pairs(
        flags: Signal<Vec<(bool, f64)>>,
        texts: Signal<Vec<(String, &'static str)>>,
        styles: Signal<Vec<(Bounded, Color)>>,
        nested: Signal<Vec<(Option<Code>, Vec<Code>)>>,
    ) -> impl IntoView {
        view! {
            <p
                data-flags=move || format!("{:?}", flags.get())
                data-texts=move || format!("{:?}", texts.get())
                data-styles=move || format!("{:?}", styles.get())
                data-nested=move || format!("{:?}", nested.get())
            />
        }
    }

    #[test]
    fn vec_add_seeds_each_defaultable_field_type_at_its_default() {
        let dom = leptotes::dom(|| {
            let story = seeded_pairs();
            for name in ["flags", "texts", "styles", "nested"] {
                let ArgControl::List(list) = story.arg(name).unwrap().control() else {
                    panic!("`{name}` did not get a list control");
                };
                list.add();
            }
            story.view()
        });
        let p = dom.find("p");
        assert_eq!(p.attr("data-flags"), Some("[(false, 0.0)]"), "{dom}");
        assert_eq!(p.attr("data-texts"), Some("[(\"\", \"\")]"), "{dom}");
        assert_eq!(
            p.attr("data-styles"),
            Some(&format!("{:?}", [(Bounded::default(), Color::default())])[..]),
            "{dom}"
        );
        assert_eq!(p.attr("data-nested"), Some("[(None, [])]"), "{dom}");
    }

    #[test]
    fn short_type_name_strips_module_paths_across_delimiters() {
        use super::__private::short_type_name;

        assert_eq!(short_type_name("alloc::string::String"), "String");
        assert_eq!(short_type_name("&str"), "&str");
        assert_eq!(
            short_type_name("(&str, pyle::components::code_block::Code)"),
            "(&str, Code)"
        );
        assert_eq!(
            short_type_name("core::option::Option<my_crate::v2::Type_2>"),
            "Option<Type_2>"
        );
        assert_eq!(
            short_type_name("fn(alloc::string::String) -> my_crate::Code"),
            "fn(String) -> Code"
        );
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod intern_tests {
    use super::__private::intern;

    #[test]
    fn a_text_is_kept_once() {
        let (first, second) = (intern("Porch"), intern("Porch"));
        assert!(std::ptr::eq(first, second), "{first:p} and {second:p}");
    }

    #[test]
    fn interned_text_reads_as_the_text_given() {
        assert_eq!(intern("Deck"), "Deck");
    }
}
