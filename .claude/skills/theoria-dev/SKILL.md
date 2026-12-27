---
name: theoria-dev
description: "How theoria itself is built: the crate split and features, the colocated component, story, and test files and how `components/mod.rs` wires them, how components are tested (leptotes under ssr, `story_impl` and `story_arg_impl` for the macros, `render` and `generate` for the CLI, theoria-e2e in a browser), what mutation testing covers and why, how the CLI generates the gallery harness, the demand-driven backlog in `docs/PLAN.md` and `docs/stories/`, and the release order. Use when adding or changing a theoria component, a control, the `#[story]` macro or `#[derive(StoryArg)]`, or `theoria-cli`; when adding a story or slice to the backlog; when a theoria test, mutant, or e2e run fails; and before a release. Not for writing stories in a crate that uses theoria, which is the shipped `theoria-usage` skill."
metadata:
  internal: true
---

# Developing theoria

theoria is a component explorer for Leptos. A crate writes stories, and
`theoria-cli` generates a Trunk app that mounts them
(`aggregator().mount()`). This skill is for changing theoria; `CLAUDE.md` has the commands and
gates, and `skills/theoria-usage/` is what a consumer reads.

## The crates

- `crates/theoria`: `Story`, `Stories`, `ArgControl`, and the components (`Gallery`,
  `StoryNav`, `Controls`, `ShowCode`, `Markdown`). It enables no Leptos
  runtime of its own. The `csr`, `ssr`, and `hydrate` features pass through
  to Leptos; `csr` also pulls in `web-sys` for the URL (`?story=`) and the
  `localStorage` that keep the selected story and the sidebar's and panel's widths across reloads; a consumer's gallery gets it only when
  the stories crate forwards `csr` to theoria. `stories` compiles theoria's own
  stories.
- `crates/theoria-macros`: `#[story]` and `#[derive(StoryArg)]`. Each
  proc-macro entry point is a thin adapter; the logic is `story_impl` and
  `story_arg_impl` (with `named_fields` and `field_kinds`, which decide
  what the derive refuses and how each field gets its control), which take and return
  `proc_macro2::TokenStream` so tests can call it. It emits
  `Story::__from_macro`, which is `#[doc(hidden)]` and not stable API.
  `theoria/src/lib.rs` has `extern crate self as theoria` so the macro's
  `theoria::` paths resolve when theoria uses it on itself. The macro does
  not read a parameter's type: it emits `<T as theoria::StoryArg>` calls
  for every one, and builds each arg through `theoria::__private::Plain::arg`,
  so a new control is impls in `theoria` (a `Leaf` with its `ArgControl`,
  through `value_arg!`), not a change to the macro, and an unsupported type
  is a rustc trait error at the parameter. `#[derive(StoryArg)]`, beside `#[story]`,
  implements `Plain` for a struct as an `Arg::group` of one arg per
  field, each through `__private::Field` (every `Plain`, so a field whose type
  derives `StoryArg` is a nested group, and `&'static str`),
  `ColorField`, `lines_field` (a `Field` that is also the marker
  `LinesField`, a `String` or `&'static str`, its arg given `rows`, which
  the panel draws as a `<textarea>` while the control stays
  `ArgControl::Text`), or `LengthField`, which takes the unit and a `Bounded`
  the derive builds from the field's `length(..)` (its literals checked
  in the macro, so a slider that could not be built does not compile)
  and, when the start value parses in that unit to a number the
  `Bounded` holds unchanged, keeps a `Bounded` signal and gives the
  story the start text while the number is at its start and an interned
  `"{n}{unit}"` after, else falls back to `Field`'s text box. The derive also implements the marker `__private::Struct`,
  and `__private::Seeded` when the struct has `#[story_arg(seed = ...)]`,
  so `Option<T>` of a derived, seeded `T` is `Plain`: the struct's group
  made `Arg::switched`, whose `Arg::switch` the panel draws as a checkbox
  in the arg's head, drawing the fields only while it is on, and a `None`
  start takes its fields from `Seeded::seed()`. `Vec<T>` of the same
  `T` is `Plain` too: an `Arg` over `ArgControl::List`, whose items are
  `T`'s groups, typed by the `Struct::LABEL` the derive emits (the
  struct's name), named by their place when `ListControl::items` reads
  them, and made under an `Owner` the list keeps, since a click runs under
  the panel's owner, which a redraw disposes. Add makes an item from
  `Seeded::seed()`. The panel's `list_body` tracks its items' resets
  itself, so `Arg::track_reset` recurses into groups only. An unseeded `T` is a
  compile error at the parameter or field, through `Seeded`'s
  `on_unimplemented`. Those traits are public under the `#[doc(hidden)]`
  `__private` only so the derive can name them from another crate.
- `crates/theoria-cli`: the `theoria` binary, whose `main` only calls the
  library's `theoria_cli::run(args)`, so a consumer can build the CLI as a
  three-line package in its own workspace, from the theoria commit in its
  `Cargo.lock`. No Leptos; native only.
- `crates/theoria-e2e`: outside the workspace, with its own `Cargo.lock`,
  because it pulls playwright-rs and tokio and would slow every workspace
  command.

## Components, stories, and tests

Each component is three files in `crates/theoria/src/components/`:
`<name>.rs`, `<name>.stories.rs` (behind `stories`), and
`<name>.native.tests.rs` (behind `cfg(test)`). The dotted names are not Rust identifiers, so
`components/mod.rs` declares each with `#[path = "..."]`. A new component
needs four edits there: the `mod`, the `pub use`, the stories module and
its line in `stories()`, and the tests module.

Theoria's own stories double as the e2e fixtures (`theoria-e2e.toml` builds
a gallery from `theoria::stories`). Never put a `Gallery` inside a
`Gallery`; `Gallery` is tested with leptotes and through the e2e suite.

## Testing

- **Components:** `leptotes::dom(|| view! { ... })` renders the SSR HTML
  and parses it, and the test queries it by selector (`dom.find(sel)`,
  `dom.texts(sel)`, `el.attr(name)`), with `"{dom}"` as the message.
  Scope a query to the element the claim is about (`dom.find(".theoria-group")
  .texts("a")`), and read an attribute off every match with `dom.attrs(sel,
  name)`, which gives one `Option<&str>` per match, in order, `None` where a
  match lacks it. Build signals
  inside the closure. Read one declaration of a `style` with
  `el.style(property)`, which leaves out the `;` Leptos writes after it.
  leptotes renders under `ssr`, which the workspace gets through the
  leptotes dev-dependency.
- **Component interactions:** a component that acts on events has
  `<name>.browser.tests.rs` beside it, behind `#[cfg(test)]` and
  `#[cfg(target_arch = "wasm32")]`. Every native test module, in
  `components/mod.rs` and in `lib.rs`, is behind `#[cfg(test)]` and
  `#[cfg(not(target_arch = "wasm32"))]`, since a wasm32 build has no
  `leptotes::dom`. The two stay separate attributes: cargo-mutants skips
  only an item under a bare `#[cfg(test)]`, and mutates the tests under
  `cfg(all(test, ...))`, which its native run then misses. A test makes
  the arg's signal, mounts the component with `leptotes::browser::mount`,
  acts on it (`click`, `type_text`, `choose`, `blur`, `dispatch`), and asserts on the
  signal the action reached, or on the page for what the component shows. A struct arg goes
  through a `#[story]` in the test file, mounted beside `<Controls
  args=story.args().to_vec() />`. `components/mod.rs` calls
  `wasm_bindgen_test_configure!(run_in_browser)` once for every browser
  module. `scripts/browser-tests.sh -p theoria --tests --features csr` runs them in Chrome and
  Firefox, with the `tests/panic_*.rs` binaries: a panic caught in wasm leaves the thread
  panicking, where the hook cannot change, so each panic gets a page of its own. A
  session needs its sandbox exclusion to run it. What stays in
  theoria-e2e: layout, the console, what Copy writes to the real clipboard
  (the lane replaces `navigator.clipboard` to test what Copy says), the
  gallery's URL and reloads, a click with a modifier key, which leptotes
  cannot fire, and typing key by key or pressing Enter, since `type_text`
  replaces the value at once and `press` has no default action.
- **Macro:** what `#[story]` accepts is tested through the `Story` it
  builds: use `#[story]` on a function in `lib.rs`'s `story_macro_tests`
  and check the `Story` (inside an `Owner`, since the args are signals),
  never the shape of the expansion. What it refuses is tested in
  theoria-macros: `story_impl(attr, item)` returns `syn::Result`, and the
  test matches the `Err` by the thing it names. Its helpers that decide
  (`type_label`, `param_name`, `doc_text`) are tested on what they return. The
  derive's refusals and field kinds are tested in theoria-macros on
  `named_fields` and `field_kinds`; what a derived struct draws and feeds
  is tested on structs that derive it in `lib.rs`'s `derive_tests`.
- **Control sweep:** `Stories::sweep_controls` (`src/sweep.rs`) runs
  natively, so `sweep.native.tests.rs` holds all of it: a story whose
  arg is read in a component's children is listed and the same read in
  its own closure is not, a control read behind another is retried with
  that one edited, and `edit` is tested per control kind. A `Memo` that
  draws `story.view().to_html()` reruns for the reads the stage's
  reactive closure tracks, and its value counts the runs, which is why
  no browser is needed and why a clamped value still counts as redrawn.
  `targets_of` flattens each arg into the controls the panel draws, each
  at its path (`theme.corner.radius`, `tabs[0].label`): a leaf, a
  switch, and a list's Add, with the switches that hold it. Every
  control the panel draws gets a target there. A new `ArgControl`
  variant fails to compile until `edit` and `targets_of` place it, but
  a control that lives on `Arg` (as the switch does) compiles and is
  silently skipped, so it needs a target and a sweep test that lists it
  when a story reads it untracked. A `{format!(..)}` block in `view!`
  is tracked even in a component's children, so a fixture that is meant
  to be untracked reads the signal bare (`{theme.get().ink}`).
- **CLI:** `render` returns the harness's `Cargo.toml`, `src/main.rs`,
  `index.html`, and `Trunk.toml` as strings, and the tests parse the TOML
  and compare values, and query the page through `leptotes::Dom::parse`.
  A browser test in theoria-e2e checks that a `url()` in the fixture
  stylesheet (`crates/theoria-e2e/site/`) reaches the copied folder.
  `run` is tested with the arguments a shell would pass, for its exit code
  and the files it writes.
  `generate` is tested only for the wiring: each rendered string reaches
  its file in a `TempDir`, a bad config is refused, and the right
  `Cargo.lock` is copied in. Its fixtures are workspaces cargo can load
  (`write_workspace`), since `generate` runs `cargo locate-project`, which
  would otherwise look for a workspace above the temp directory.
- **End to end:** theoria-e2e discovers every story from the sidebar's links at
  run time and opens each by its URL, so a new story is covered without
  editing the test. Every browser
  test runs its body through `with_gallery`, which fails when the gallery
  is not built and closes the browser on every path. One test opens no
  browser: it reads the `Cargo.lock` cargo left beside the built gallery
  and fails if it has a package the workspace's lockfile does not record,
  other than the harness itself.
  Every test is `#[ignore]`d, since it needs the gallery. In a Claude Code
  session, run it with `cargo nextest run --manifest-path
  crates/theoria-e2e/Cargo.toml --config-file .config/nextest.toml
  --run-ignored all` as its own Bash call, which the sandbox's `cargo
  nextest run *` exclusion covers; under `cargo test` the sandbox stops
  Chromium at launch.

Mutation testing covers all three crates. The excluded mutants are
reachable only end to end: `main`, `trunk`, and the `story` adapter; the
`*.stories.rs` files and `components::stories`, which theoria-e2e opens;
and theoria's browser-only code (the layer `Stories::mount` declares, the URL and `localStorage`, a click's
modifier keys, the control handlers' event reads, each divider's pointer
capture and its measure of the drawn columns), which only a browser runs:
the browser lane and theoria-e2e drive it, and cargo-mutants runs neither.
Logic an event handler runs goes in a function a native test can call
(`Bounded::set`), so only the handler's wiring is left to a browser test.

## The CLI's harness

`generate` writes `Cargo.toml`, `src/main.rs`, `index.html`, and
`Trunk.toml` under `target/theoria/gallery/<crate>/`, one directory per
gallery so two configs do not clobber each other. `index.html` has no
styles: `Gallery` draws them (`components/gallery.css`), so a CLI from one
theoria commit shows the controls of any other, and `Stories::mount`
declares their `theoria` layer first in `<head>`, below every layer of the
site's. The page has a Trunk `rel="css"` link for each of the
config's `stylesheets` and a `rel="copy-dir"` link for each of its
`copy-dirs`, which `assets` resolves against the config file's directory
and refuses, before anything is written, when a path is not a file or a
folder, holds a `"`, or is a second folder of one name. Each `href` is
relative to the harness folder (`relative`), since Trunk joins it to the
page's folder even when it is absolute, and is written unescaped, since
Trunk decodes no entities. `csr` is appended to the
target crate's features. The harness is its own workspace, so `generate`
also copies in the `Cargo.lock` the stories crate builds on, on every run:
`cargo locate-project --workspace` names the crate's workspace (its own
manifest, for a crate excluded from the workspace around it), and the
lockfile is the one beside that manifest. Cargo keeps each package the
harness shares with that lockfile at its version, drops the rest, and adds
the harness itself. The stories crate is the harness's only dependency
(`Stories::mount` sets the panic hook and declares the layer), so nothing else is resolved outside
that lockfile. A crate its workspace neither lists nor excludes is
refused, and a workspace with no lockfile yet leaves the harness's own
lockfile as it is. The harness declares no theoria or leptos of its
own, since either could resolve to a second crate whose types would not
match the stories crate's. Its `main` is `aggregator().mount()`: the
aggregator returns `theoria::Stories`, and an inherent method needs no path
to its crate, so the stories crate's theoria and leptos are the ones that
mount. That holds for theoria's own gallery too, with no special case.
`Stories::mount` is behind theoria's `csr`, which a stories crate's own
`csr` must enable (`theoria?/csr` for an optional dependency, `theoria/csr`
otherwise), since cargo does not let a dependency entry enable a transitive
feature. A crate that does not forward it fails the gallery build with
``no method named `mount` ``, where it would otherwise run without the
URL and `localStorage` code. `Trunk.toml` watches the target crate's `src/` and the site's files, not
the harness, whose `dist/` would loop the rebuild. The variable parts of
the TOML are built as `toml::Value`s, so a Windows path is escaped, and
`main` resolves the config with `std::path::absolute`, not `canonicalize`,
whose Windows result is the verbatim `\\?\` form.

## The backlog

`crates/theoria/docs/PLAN.md` is the overview and the Storybook parity
roadmap; `crates/theoria/docs/stories/` has one doc per user story
(`T<n>`), each split into vertical slices with checkbox acceptance
criteria. A story is written up, and a slice built, only when a consumer
needs it. Record which need pulled it on the story's `Pulled by:` line.

## Releasing

`release.yml` publishes `theoria-macros`, then `theoria`, then
`theoria-cli`; `theoria` resolves `theoria-macros` from crates.io, so the
order matters. The first version of each goes out by hand in that order,
then each crate gets its crates.io trusted publisher (environment
`release`) and `[policy.<crate>] audit-as-crates-io = false` in
`supply-chain/config.toml`, before the tag. `CLAUDE.md`'s "Release
process" has the rest.
