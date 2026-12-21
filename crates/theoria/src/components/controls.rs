//! The controls (Storybook's "knobs"), in the gallery's panel: a row per
//! story arg, with its name and type over an editable widget as wide as the
//! panel. Editing a widget writes the arg's signal. A story that takes the arg as a value runs its body again; one
//! that takes it as a `Signal` redraws only what reads it. The args come from
//! the `#[story]` macro. The Reset button puts every arg back to its default.

use leptos::prelude::*;

use super::Markdown;
use crate::{Arg, ArgControl, Bounded, ChoiceControl, Color, ListControl, VariantControl};

/// A number input's starting `value`: the arg, or none for one that is not
/// finite, since the input rejects `NaN` and `inf` and would log a warning.
fn number_value(value: f64) -> Option<String> {
    value.is_finite().then(|| value.to_string())
}

fn parse<T: std::str::FromStr>(ev: &leptos::ev::Event) -> Option<T> {
    event_target_value(ev).parse().ok()
}

fn show(number: NodeRef<leptos::html::Input>, text: &str) {
    if let Some(input) = number.get_untracked() {
        input.set_value(text);
    }
}

/// The value is set when the box is drawn, not bound to the arg. Chromium
/// reports a typed `1.` as `1`, and writing even that back drops the `.` and
/// moves the caret to the start. A reset draws the rows again over the same
/// boxes, and only `prop:value` reaches a box that has been typed in; the
/// `value` attribute would not.
fn number_box(
    name: &'static str,
    number: NodeRef<leptos::html::Input>,
    start: f64,
    (min, max): (Option<f64>, Option<f64>),
    step: String,
    set: impl Fn(f64) + Copy + Send + Sync + 'static,
    current: impl Fn() -> f64 + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <input
            type="number"
            aria-label=name
            node_ref=number
            min=min
            max=max
            step=step
            value=number_value(start)
            prop:value=number_value(start).unwrap_or_default()
            on:input=move |ev| {
                if let Some(value) = parse(&ev) {
                    set(value);
                }
            }
            on:blur=move |_| show(number, &number_value(current()).unwrap_or_default())
        />
    }
}

fn number_widget(name: &'static str, s: RwSignal<f64>) -> impl IntoView {
    number_box(
        name,
        NodeRef::new(),
        s.get_untracked(),
        (None, None),
        "0.5".to_string(),
        move |value| s.set(value),
        move || s.get_untracked(),
    )
}

fn bounded_widget(name: &'static str, s: RwSignal<Bounded>) -> impl IntoView {
    let start = s.get_untracked();
    let step = start
        .step
        .map_or_else(|| "any".to_string(), |step| step.to_string());
    let number = NodeRef::<leptos::html::Input>::new();
    let set = move |value: f64| {
        s.maybe_update(|b| b.set(value));
    };
    let slider = start.min.zip(start.max).map(|(min, max)| {
        view! {
            <input
                type="range"
                aria-label=name
                min=min
                max=max
                step=step.clone()
                prop:value=move || s.get().value.to_string()
                on:input=move |ev| {
                    if let Some(value) = parse(&ev) {
                        set(value);
                        show(number, &event_target_value(&ev));
                    }
                }
            />
        }
    });
    view! {
        <span class="theoria-bounded">
            {number_box(
                name,
                number,
                start.value,
                (start.min, start.max),
                step,
                set,
                move || s.get_untracked().value,
            )}
            {slider}
        </span>
    }
}

fn text_box(
    name: &'static str,
    start: String,
    placeholder: Option<&'static str>,
    get: impl Fn() -> String + Send + Sync + 'static,
    set: impl Fn(String) + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <input
            type="text"
            aria-label=name
            autocomplete="off"
            placeholder=placeholder
            value=start
            prop:value=get
            on:input=move |ev| set(event_target_value(&ev))
        />
    }
}

/// The swatch's `style`. The browser drops a color it cannot read, which
/// leaves the swatch empty. Text with a `;` would style more than the color.
fn paint(color: &Color) -> Option<String> {
    let text = color.as_str();
    (!text.contains(';')).then(|| format!("background-color:{text}"))
}

/// Where the picker opens, from the swatch's computed `background-color`.
/// The browser reports a pick only when it differs from the picker's value.
/// So unless the swatch shows an opaque `rgb(r, g, b)`, which the picker
/// holds exactly, it opens one step of blue off: picking the color shown,
/// or black for text that shows none, then still reaches the story.
pub(super) fn picker_start(computed: &str) -> String {
    let opaque = computed.starts_with("rgb(");
    let mut channels = computed
        .strip_prefix("rgba(")
        .or_else(|| computed.strip_prefix("rgb("))
        .unwrap_or_default()
        .split(',')
        .map(|channel| channel.trim().trim_end_matches(')').parse::<u8>());
    let (Some(Ok(r)), Some(Ok(g)), Some(Ok(b))) =
        (channels.next(), channels.next(), channels.next())
    else {
        return "#000001".to_string();
    };
    let b = if opaque { b } else { b ^ 1 };
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn computed_background(el: &leptos::web_sys::Element) -> Option<String> {
    let style = window().get_computed_style(el).ok()??;
    style.get_property_value("background-color").ok()
}

fn color_widget(name: &'static str, s: RwSignal<Color>) -> impl IntoView {
    let swatch = NodeRef::<leptos::html::Span>::new();
    let set = move |text: String| s.set(Color(text));
    view! {
        <span class="theoria-color">
            <span class="theoria-swatch">
                <span node_ref=swatch style=move || s.with(paint)></span>
                <input
                    type="color"
                    aria-label=name
                    on:click=move |ev| {
                        let shown = swatch
                            .get_untracked()
                            .and_then(|swatch| computed_background(&swatch))
                            .unwrap_or_default();
                        event_target::<leptos::web_sys::HtmlInputElement>(&ev)
                            .set_value(&picker_start(&shown));
                    }
                    on:input=move |ev| set(event_target_value(&ev))
                />
            </span>
            {text_box(
                name,
                s.with_untracked(|c| c.as_str().to_string()),
                Some("#rrggbb or any CSS color"),
                move || s.with(|c| c.as_str().to_string()),
                set,
            )}
        </span>
    }
}

fn choice_widget(name: &'static str, choice: ChoiceControl) -> impl IntoView {
    let start = choice.selected.get_untracked();
    let options = choice
        .labels()
        .into_iter()
        .enumerate()
        .map(|(index, label)| {
            view! {
                <option
                    value=index.to_string()
                    selected=index == start
                    prop:selected=move || choice.selected() == index
                >
                    {label}
                </option>
            }
        })
        .collect::<Vec<_>>();
    view! {
        <select aria-label=name on:change=move |ev| {
            if let Some(index) = parse(&ev) {
                choice.select(index);
            }
        }>{options}</select>
    }
}

#[component]
pub fn Controls(args: Vec<Arg>) -> impl IntoView {
    (!args.is_empty()).then(move || {
        let args = StoredValue::new(args);
        // A number box is written only when it is drawn, so a reset of any
        // arg draws the rows again, which patches each box in place.
        let rows = move || {
            args.with_value(|args| {
                args.iter().for_each(Arg::track_reset);
                args.iter().copied().map(row).collect::<Vec<_>>()
            })
        };
        let reset = move |_| args.with_value(|args| args.iter().for_each(Arg::reset));
        view! {
            <div class="theoria-controls">
                {rows}
                <button type="button" class="theoria-reset" on:click=reset>"Reset"</button>
            </div>
        }
    })
}

fn row(arg: Arg) -> AnyView {
    item_row(arg, None, None)
}

fn accessible_name(arg: Arg, parent: Option<&'static str>) -> &'static str {
    if let Some(label) = arg.label() {
        return label;
    }
    let name = arg.name();
    if let Some(parent) = parent
        && arg.switch().is_none()
        && name.starts_with(|c: char| c.is_ascii_digit())
    {
        return parent;
    }
    name
}

/// The arg's row, with a Remove button in its head for an item of a list,
/// and without a heading row when `parent` is `Some` and there is no switch.
fn item_row(arg: Arg, remove: Option<Callback<()>>, parent: Option<&'static str>) -> AnyView {
    let (ty, control, switch) = (arg.ty(), arg.control(), arg.switch());
    let label = accessible_name(arg, parent);
    let headed = parent.is_none();
    let rows = arg.rows();
    let group = matches!(
        control,
        ArgControl::Group(_) | ArgControl::List(_) | ArgControl::Variant(_)
    );
    let body = move || match control {
        ArgControl::Group(group) => {
            let rows = group.args().into_iter().map(row).collect::<Vec<_>>();
            view! { <div class="control-fields">{rows}</div> }.into_any()
        }
        ArgControl::List(list) => list_body(label, list).into_any(),
        ArgControl::Variant(variant) => variant_body(label, variant).into_any(),
        control => {
            view! { <div class="control-input">{widget(label, control, rows)}</div> }.into_any()
        }
    };
    let remove = remove.map(|remove| {
        view! {
            <button
                type="button"
                class="control-remove"
                aria-label=format!("Remove {label}")
                on:click=move |_| remove.run(())
            >
                "Remove"
            </button>
        }
    });
    let (head, body) = match switch {
        Some(on) => (
            Some(
                view! {
                    <label class="control-name control-switch">
                        {widget(label, ArgControl::Bool(on), None)}
                        {label}
                    </label>
                }
                .into_any(),
            ),
            (move || on.get().then(body)).into_any(),
        ),
        None => (
            headed.then(|| view! { <span class="control-name">{label}</span> }.into_any()),
            body(),
        ),
    };
    let head = head.map(|head| {
        view! {
            <div class="control-head">
                {head}
                <code class="control-type">{ty}</code>
                {remove}
            </div>
        }
    });
    view! {
        <div class="control-row" role=group.then_some("group") aria-label=group.then_some(label)>
            {head}
            {arg.description().map(|text| view! {
                <div class="control-description"><Markdown text=text /></div>
            })}
            {body}
            {arg.code().map(|code| code_block(label, code))}
        </div>
    }
    .into_any()
}

/// An enum's variant menu and the chosen variant's fields.
fn variant_body(name: &'static str, variant: VariantControl) -> impl IntoView {
    let start = variant.selected.get_untracked();
    let options = variant
        .labels()
        .into_iter()
        .enumerate()
        .map(|(index, label)| {
            view! {
                <option
                    value=index.to_string()
                    selected=index == start
                    prop:selected=move || variant.selected() == index
                >
                    {label}
                </option>
            }
        })
        .collect::<Vec<_>>();
    let fields = move || {
        let args = variant.args();
        (!args.is_empty()).then(|| {
            let parent = (args.len() == 1).then_some(name);
            let rows = args
                .into_iter()
                .map(|arg| item_row(arg, None, parent))
                .collect::<Vec<_>>();
            view! { <div class="control-fields">{rows}</div> }
        })
    };
    view! {
        <div class="control-input">
            <select
                aria-label=name
                on:change=move |ev| {
                    if let Some(index) = parse(&ev) {
                        variant.select(index);
                    }
                }
            >
                {options}
            </select>
        </div>
        {fields}
    }
}

/// A list's items, each a group with a Remove button, and an Add button.
fn list_body(name: &'static str, list: ListControl) -> impl IntoView {
    // A number box is written only when it is drawn, so a reset of an item
    // draws the items again, as `Controls` does for its rows.
    let items = move || {
        list.items()
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                item.track_reset();
                item_row(
                    item,
                    Some(Callback::new(move |()| list.remove(index))),
                    None,
                )
            })
            .collect::<Vec<_>>()
    };
    view! {
        <div class="control-fields control-items">{items}</div>
        <button
            type="button"
            class="control-add"
            aria-label=format!("Add to {name}")
            on:click=move |_| list.add()
        >
            "Add"
        </button>
    }
}

/// The arg's value as code, with a button that copies it, and reads whether
/// it did for a moment.
fn code_block(name: &'static str, code: Signal<String>) -> impl IntoView {
    let said = RwSignal::new("");
    let done = move |copied: bool| {
        said.try_set(copy_said(copied));
        set_timeout(
            move || {
                said.try_set("");
            },
            std::time::Duration::from_secs(2),
        );
    };
    view! {
        <div class="control-code">
            <pre><code>{code}</code></pre>
            <span class="control-copied" role="status">{said}</span>
            <button
                type="button"
                class="control-copy"
                aria-label=format!("Copy {name}")
                on:click=move |_| copy(&code.get_untracked(), done)
            >
                {move || match said.get() {
                    "" => "Copy",
                    said => said,
                }}
            </button>
        </div>
    }
}

/// What the Copy button reads once the write has landed or failed.
pub(super) fn copy_said(copied: bool) -> &'static str {
    if copied { "Copied" } else { "Failed" }
}

/// Put `text` on the clipboard, then call `done` with whether it is there
/// (no-op off the browser).
fn copy(text: &str, done: impl FnOnce(bool) + 'static) {
    #[cfg(feature = "csr")]
    {
        // web-sys types `clipboard` as always there, but a page that is not
        // a secure context has none.
        let Some(clipboard) = web_sys::window()
            .map(|window| window.navigator().clipboard())
            .filter(|clipboard| !clipboard.is_undefined())
        else {
            done(false);
            return;
        };
        let written = wasm_bindgen_futures::JsFuture::from(clipboard.write_text(text));
        leptos::task::spawn_local(async move { done(written.await.is_ok()) });
    }
    #[cfg(not(feature = "csr"))]
    {
        let _ = (text, done);
    }
}

/// The text box of `rows` lines, which keeps the newlines typed or pasted
/// into it.
fn lines_box(name: &'static str, text: RwSignal<String>, rows: u16) -> impl IntoView {
    view! {
        <textarea
            aria-label=name
            autocomplete="off"
            rows=rows
            prop:value=move || text.get()
            on:input=move |ev| text.set(event_target_value(&ev))
        >
            // An HTML parser drops a newline straight after `<textarea>`.
            {text.with_untracked(|text| format!("\n{text}"))}
        </textarea>
    }
}

/// The editable widget for a control that is not a group, as a box of
/// `rows` lines for text with rows.
fn widget(name: &'static str, control: ArgControl, rows: Option<u16>) -> AnyView {
    match control {
        ArgControl::Bool(s) => view! {
            <input
                type="checkbox"
                aria-label=name
                checked=s.get_untracked()
                prop:checked=move || s.get()
                on:change=move |ev| s.set(event_target_checked(&ev))
            />
        }
        .into_any(),
        ArgControl::Num(s) => number_widget(name, s).into_any(),
        ArgControl::Text(s) => match rows {
            Some(rows) => lines_box(name, s, rows).into_any(),
            None => text_box(
                name,
                s.get_untracked(),
                None,
                move || s.get(),
                move |text| s.set(text),
            )
            .into_any(),
        },
        ArgControl::Bounded(s) => bounded_widget(name, s).into_any(),
        ArgControl::Color(s) => color_widget(name, s).into_any(),
        ArgControl::Choice(choice) => choice_widget(name, choice).into_any(),
        ArgControl::Group(_) | ArgControl::List(_) | ArgControl::Variant(_) => {
            unreachable!("`row` draws a group's args, a list's items, and a variant's menu")
        }
    }
}
