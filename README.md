# theoria

A component explorer for [Leptos](https://leptos.dev): Storybook in
miniature. You write stories (named previews of your components, with
editable args), and the `theoria` CLI generates a small Trunk app that
shows them in a gallery with a sidebar, live controls, the story's source,
and its doc comment rendered as Markdown. The name is Greek θεωρία,
"viewing."

theoria is young, and its API will change from one minor version to the next.

## Writing stories

A story is a `theoria::Story`. Build one by hand:

```rust
use leptos::prelude::*;
use theoria::Story;

let story = Story::new("Buttons/Primary", || view! { <button>"Save"</button> });
```

or with `#[story]`, where each typed parameter becomes a control (`bool`
is a checkbox, `f64` a number, `String` a text box) and the attribute sets
the defaults:

```rust
use leptos::prelude::*;
use theoria::story;

/// The yard canvas, drawn to scale.
#[story(name = "Canvas/Yard", yard_w = 70.0, yard_d = 30.0)]
fn yard(yard_w: f64, yard_d: f64) -> impl IntoView {
    view! { <Yard yard_w=yard_w yard_d=yard_d /> }
}
```

The doc comment is the story's description, which the gallery's panel
shows as Markdown. A story built by hand gets one from
`.with_description("...")`.

A parameter typed `Signal<T>`, over any type an arg can have, gets the arg's
signal instead of its value, and an edit to it redraws only what reads the
signal. An edit to a plain parameter runs the whole body again, so a story
whose parameters are all signals runs its body once, and state it makes for
itself (an open menu, a count) survives every edit. Read a signal inside a
closure:

```rust
#[story(name = "Theme/Swatch", label = "Ink")]
fn swatch(label: Signal<String>) -> impl IntoView {
    view! { <Swatch label=move || label.get() /> }
}
```

A `get()` in a component's children is read in that component's body,
which Leptos runs untracked, so it never redraws, even under a closure
around the whole view. Give it a closure of its own:
`<Button>{move || words.get()}</Button>`. The control sweep,
`Stories::sweep_controls()`, finds the mistake in a native test. It sets
each control to another value in turn and lists each one whose edit did
not redraw its story's stage:

```rust
#[cfg(feature = "stories")]
#[test]
fn every_control_redraws_its_story() {
    assert_eq!(all_stories().sweep_controls(), []);
}
```

It draws each stage as HTML, so it needs Leptos's `ssr` feature, which a
leptotes dev-dependency turns on. A control whose value never reaches the
HTML (a `prop:` attribute, or what an `Effect` writes) is listed even
though the browser redraws it; put those in the expected list, each with
a comment saying why. A group's fields, a switch, and a list's Add are
controls too, listed by their path (`theme.corner.radius`, `tabs[0].label`).
`skills/theoria-usage/references/usage.md` has the rest of its limits.

A `theoria::Bounded` parameter is a number with optional bounds and step,
set in the attribute (`radius = Bounded::new(0.25).min(0.0).max(1.0)`);
with both bounds it gets a slider. A `theoria::Color` parameter is any CSS
color as text (`ink = "rgb(36 56 50 / 0.8)"`), with a swatch that shows it
and opens the browser's picker. A `theoria::Choice<T>` parameter is one of
a list of values given in the attribute
(`build = Choice::new(["dev", "0.13.0"])`), picked from a menu.

The `/` in a name nests the story in the sidebar. Your crate collects its
stories in a function returning `theoria::Stories`, usually behind a
`stories` feature so production builds leave them out:

```rust
#[cfg(feature = "stories")]
pub fn all_stories() -> theoria::Stories {
    vec![yard()].into()
}
```

The generated app calls `.mount()` on that value, so the gallery comes from
the same theoria (and the same Leptos) as your stories, whether that is a
path, git, or crates.io.

## Serving the gallery

Point a `theoria.toml` at that function:

```toml
[gallery]
crate = "my-components"            # the package name
path = "crates/my-components"      # relative to this file
aggregator = "my_components::all_stories"
features = ["stories"]
```

The gallery's page loads only its own styles, so a component that relies on
your site's stylesheet (a font's `@font-face`, say) draws without it. Name the
stylesheet, and the folders its `url()`s point into, in the same table. Both
are relative to `theoria.toml`. Trunk puts the stylesheet at the root of the
built gallery and copies each folder there under its own name, so a relative
`url()` that starts with that name resolves as it does on your site:

```toml
stylesheets = ["../../brand/wordmark.css"]
copy-dirs = ["../../brand/fonts"]   # wordmark.css loads fonts/cabin-latin.woff2
```

A story inherits the font and color your site gives the page (on `html` or
`body`), whether or not your CSS puts those rules in a layer. The sidebar,
the controls, and the panel keep the gallery's fonts, colors, and borders,
even under a reset such as Tailwind's preflight or a `color-scheme: dark` on
the page.

Then build the CLI in your own workspace, beside your stories, so that
`Cargo.lock` records it with the theoria they build on and an update moves
the two together. Add a package for it, say `tools/gallery`, whose one
dependency is `theoria-cli`, written the way you write `theoria` (the same
version, or the same `git` and `branch`, `tag`, or `rev`):

```toml
[package]
name = "gallery"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
theoria-cli = "0.1"
```

Its `src/main.rs` is the whole CLI:

```rust
fn main() -> std::process::ExitCode {
    theoria_cli::run(std::env::args_os())
}
```

and an alias in `.cargo/config.toml` names it:

```toml
[alias]
theoria = "run -q -p gallery --"
```

```bash
cargo theoria serve    # http://localhost:8081, rebuilt on every source edit
cargo theoria build    # a static gallery under target/theoria/gallery
```

The address bar names the story on screen: `?story=` and the story's full
name, form-encoded but with each `/` left as it is, so `Buttons/Primary
large` is `http://localhost:8081/?story=Buttons/Primary+large`. Each sidebar
entry links to its story, and the bare URL opens the story you had open
last. A browser test opens a story the same way, building the query with
`form_urlencoded::byte_serialize`; the gallery reads a `/` written as `%2F`
too, so that alone opens the story, and `.replace("%2F", "/")` after it
gives the exact `href` and address the gallery writes.

A browser test finds its way around the gallery by `.theoria-nav` (the
sidebar), `.theoria-stage` (what the story draws), and `.theoria-controls`,
where each control's `aria-label` is the name the panel shows for it. These
stay the same throughout 0.1.x, and the gallery's other classes may not.
[`Gallery`](crates/theoria/src/components/gallery.rs)'s docs have the full
list.

A package of its own, rather than an example in your components' crate,
builds none of your components natively just to start the CLI, and keeps
the CLI out of their test builds.

`cargo install --locked theoria-cli` puts a `theoria` on your PATH
instead, at the version it installs, which stays put when your stories
move to a newer theoria. A CLI older than the library fails the gallery
build or writes it in an old shape.

The generated app is its own workspace, so each run copies the `Cargo.lock`
of your crate's workspace into it, and the gallery builds on the versions
your crate does. A change to that lockfile needs a re-run of `serve`.

The generated app turns on your crate's `csr` feature, and that feature has
to pass `csr` on to theoria, the way any Leptos library forwards its runtime:

```toml
[dependencies]
theoria = { version = "0.1", optional = true }

[features]
stories = ["dep:theoria"]
csr = ["leptos/csr", "theoria?/csr"]   # "theoria/csr" if theoria is not optional
```

`mount()` is behind theoria's `csr`, so a crate that leaves this out fails
the gallery build with ``no method named `mount` ``. The app needs the
`wasm32-unknown-unknown` target and
[Trunk](https://trunkrs.dev).

## Terms

The design terms theoria's docs use, each linked to the type that draws it.

### Stories

| Term | Meaning |
|---|---|
| component explorer | A tool that shows a UI's components one at a time, outside the app that uses them ([`theoria`](crates/theoria/src/lib.rs)) |
| story | A named preview of a component, with args a person can change ([`Story`](crates/theoria/src/lib.rs)) |
| arg | An input to a story, which a person can change in the gallery while it shows the story ([`Arg`](crates/theoria/src/lib.rs)) |
| playground | A story with one control for each input of its component, for trying them in any combination |
| control sweep | A native test that sets each control of each story to another value in turn and lists each one whose edit did not redraw its story's stage ([`Stories::sweep_controls`](crates/theoria/src/sweep.rs)) |

### The gallery

| Term | Meaning |
|---|---|
| gallery | The app the CLI builds from a crate's stories: the sidebar, the stage, and the panel ([`Gallery`](crates/theoria/src/components/gallery.rs)) |
| sidebar | The list of story names down the left of the gallery, nested at each `/` in a name ([`StoryNav`](crates/theoria/src/components/story_nav.rs)) |
| stage | The middle of the gallery, where the selected story is drawn ([`Gallery`](crates/theoria/src/components/gallery.rs)) |
| panel | The column right of the stage, with the story's description, its controls, and its source ([`Gallery`](crates/theoria/src/components/gallery.rs)) |
| divider | The bar between the stage and the sidebar or the panel; drag it, or move it with the arrow keys, to set that column's width ([`Gallery`](crates/theoria/src/components/gallery.rs)) |

### Controls, in the panel

| Term | Meaning |
|---|---|
| control | The part of the panel that edits one arg: a checkbox, a box to type in, a box of several lines, a slider, a swatch, or a menu. Storybook calls it a knob ([`ArgControl`](crates/theoria/src/lib.rs)) |
| group | The controls of a struct arg's fields, drawn together under the arg's name ([`Arg::group`](crates/theoria/src/lib.rs)) |
| switch | A checkbox in a group's heading that turns an optional struct arg on and off ([`Arg::switch`](crates/theoria/src/lib.rs)) |
| list | The controls of a `Vec` arg: a group per item, named by its place (`tabs[0]`), each with a Remove button, and an Add button after them ([`ListControl`](crates/theoria/src/lib.rs)) |
| slider | A bar whose handle you drag from one bound to the other ([`Bounded`](crates/theoria/src/lib.rs)) |
| swatch | A small patch filled with a color, beside the color's text ([`Color`](crates/theoria/src/lib.rs)) |
| picker | The browser's own dialog for choosing a color, which a swatch opens ([`Color`](crates/theoria/src/lib.rs)) |

### Styling

| Term | Meaning |
|---|---|
| cascade layer | A named tier of CSS rules (`@layer`). A page's layers rank in the order it first names them, and a rule in no layer beats them all, short of `!important`; the gallery's rules for the page are in the lowest ([`Gallery`](crates/theoria/src/components/gallery.rs)) |
| reset | A stylesheet that clears the browser's default styles, such as Tailwind's preflight. (The panel's Reset button is another thing: it puts every arg back to its default.) |

A feature that brings in a new term defines it in its type's rustdoc and
adds it here and to the skill's list.

## Agent skill

`skills/theoria-usage/` is an agent skill for writing stories, setting up
`theoria.toml`, and testing components alongside them. Install it into a
project with

```bash
npx skills add padamson/theoria
```

## Development

See [CLAUDE.md](CLAUDE.md) for development commands.

### Prerequisites

- [Rust toolchain](https://rustup.rs/) (MSRV: 1.95)
- [prek](https://github.com/j178/prek) for pre-commit hooks: `cargo install prek && prek install --overwrite`
- For the gallery and its browser tests: `rustup target add wasm32-unknown-unknown`, `cargo install trunk`, and `cargo run --manifest-path crates/theoria-e2e/Cargo.toml --example install-browsers` for Chromium
- For the browser lane (`scripts/browser-tests.sh`): Chrome and Firefox; the script fetches the drivers

### Build and test

```bash
cargo build
cargo nextest run
scripts/browser-tests.sh -p theoria --tests --features csr
cargo run -p theoria-cli -- build --config theoria-e2e.toml
cargo nextest run --manifest-path crates/theoria-e2e/Cargo.toml --config-file .config/nextest.toml --run-ignored all
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or
  <http://opensource.org/licenses/MIT>)

at your option.
