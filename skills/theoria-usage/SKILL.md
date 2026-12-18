---
name: theoria-usage
description: Use when designing or building a Leptos component in a crate that has theoria stories, or when writing or reviewing theoria stories for Leptos components (`theoria::Story`, the `#[story]` attribute, a crate's `stories` feature and aggregator function), when setting up or debugging a `theoria.toml` and the `theoria serve` or `theoria build` gallery, or when deciding whether a check belongs in a story, a leptotes test, or a playwright-rust browser test.
license: MIT OR Apache-2.0
metadata:
  version: "0.1.44"
---

# theoria-usage

<!-- Bump `metadata.version` on every content change. -->

## When to use

A Leptos component needs to be looked at in isolation, with its args
changed live, before or instead of wiring it into the app.

## How it works

A crate writes stories: `Story::new(name, || view! { ... })`, or a
function under `#[story(...)]` whose typed parameters (`bool`, `f64`,
`String`, `Bounded`, `Color`, `Choice<T>`, a struct or enum that derives
`StoryArg`, a pair `(A, B)`, an `Option` or a `Vec` of one, or a `Signal` of one) become
controls and whose doc comment becomes the description. It collects them in a
function returning `theoria::Stories`, behind a `stories` feature. `theoria.toml`
names that crate and function, and the `theoria` CLI generates a Trunk
app under `target/theoria/gallery` that calls `.mount()` on the
function's value, so the app and the stories share one theoria (and one
Leptos) wherever it comes from.

A story is for looking. A claim about the rendered HTML belongs in a
leptotes test, and a claim about behavior in the browser (clicks,
persistence, layout) in a playwright-rust test against a built gallery.
Such a test opens a story by its URL (`?story=<full name>`) in two cases:
a sweep that finds every story in the sidebar and checks each one renders
(theoria's own `crates/theoria-e2e/tests/gallery.rs`), and a check of a
state a person would look at in that story. A story written only for a
test to drive does not belong in the gallery. Whether each control's edit
reaches the stage needs no browser: the control sweep
(`Stories::sweep_controls()`) checks each control of every story, a
group's fields, a switch, and a list's Add included, in a native test,
within the limits `references/usage.md` gives.

- [`references/usage.md`](references/usage.md): the API and CLI surface.
- [`references/components.md`](references/components.md): the steps for
  building a component with its tests and stories, and the mistakes they
  catch.

The design terms (stage, panel, swatch, switch, and the rest) are defined
in the Terms section of `references/usage.md`.
