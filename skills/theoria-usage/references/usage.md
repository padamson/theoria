# theoria-usage reference

- `Story::new(name: &'static str, view_fn: F) -> Story` where `F: Fn() ->
  V + Send + Sync + 'static, V: IntoView`: a plain story with no args. A
  `/` in `name` nests it in the sidebar.
- `.with_description(md: &'static str)` on a `Story` gives it a Markdown
  description, which the panel shows and the sidebar marks. A
  `#[story]` function's doc comment is its description, so this is for a
  story built with `Story::new`. The text is Markdown as written, so a
  line indented four spaces inside the literal is a code block. A second
  description (including one on a `#[story]` story with a doc comment)
  or blank text panics when the story is built.
- `#[story(name = "Group/Name", arg = default, ...)]` on `fn x(arg: T,
  ...) -> impl IntoView`: generates `pub fn x() -> Story` with one control
  per parameter. It is `pub` whatever the function's visibility, and the
  function's attributes other than its doc comment are dropped. `T` is `bool`, `f64`, `String`, `Bounded`, `Color`,
  `Choice<V>`, a struct or enum that derives `StoryArg`, a pair `(A, B)` of
  field types (or an `Option` or a `Vec` of one),
  or `Signal<T>` over
  one of them (the types that implement `theoria::StoryArg`; implement it
  only with the derive);
  anything else is a compile error at the parameter, "`i32` cannot be a
  #[story] arg". A default in the attribute is written as the arg's value
  (`width = 12.0` for an `f64`, not `12`), or as a `&'static str` for a
  `String`. An arg missing from the attribute starts at
  `Default::default()`. Without `name`, the story takes the function's
  name. A key that names no parameter is a compile error at the key,
  and so is a parameter called `name`.
- `Bounded::new(v).min(a).max(b).step(s)` (each bound optional) is a
  number control that gets a slider when it has both bounds and clamps a
  typed value to them, and snaps it to the step (counted from `min`), as
  it is typed; the box shows the result once it loses focus. The value
  always lies within the bounds and on a step. A `min` above the `max`, a
  bound that is not finite, or a step that is not above zero panics when
  the story is built. The body reads it with `.value()`.
- `Color` is any CSS color as text, with a `&'static str` default. Its
  control is a swatch beside a text field. The swatch shows whatever
  color the text holds, alpha included, and is empty for text that is not
  a color. It opens the browser's picker, which writes `#rrggbb` into the
  text and so drops any alpha. The story gets the text as typed. The body
  reads it with `.as_str()` or `to_string()`.
- `Choice<V>` is one of a fixed list of values, picked from a menu (a
  `<select>`). The attribute gives the list: `Choice::new(["dev",
  "0.13.0"])` labels each value by its text, and `Choice::labelled([("Serif",
  "Georgia, serif"), ...])` gives each its own label.
  `Choice::coded([("Code::html", Code::html as fn(&str) -> Code), ...])`
  is for values whose `Debug` is not the code a site writes (a `fn`, which
  prints as an address, or an enum, whose derived `Debug` drops the type's
  name): each label is that code, and a struct arg's Copy text shows it in
  place of the value's `Debug`. The first option
  starts selected unless `.selected("label")` names another. An empty
  list, or a label no option has, panics when the story is built, and a
  `Choice` arg with no list in the attribute does not compile. The body
  reads the selected value with `.value()`.
- `#[derive(Clone, Debug, StoryArg)]` on a struct of named fields (no generic
  parameters or where clause)
  makes it one arg, written `theme: Theme` or `theme: Signal<Theme>`, with
  its default in the attribute as a value of the struct (`theme = THEME`,
  a `const` or any expression). Each field gets the control its type
  picks, as a parameter's does, and a `&'static str` field is a text box;
  the panel draws them under the arg's name, each with the field's doc
  comment as Markdown, and under them the arg's value as `{:#?}` writes
  it, with a Copy button (named `Copy <arg>`) that puts that text on the
  clipboard and reads Copied, or Failed where the browser refuses, for two
  seconds. Without `Debug` the struct does not compile ("`Theme`
  doesn't implement `Debug`"). The text follows `{:#?}` layout: a
  `&'static str` field reads as a string literal, a `String` field reads as
  `String::from("...")`, and a `Bounded` or
  `Color` field reads as theoria's struct, not as the code that builds it.
  A `Choice` field reads as its selected value's `Debug`, or, for a
  `Choice::coded`, as its selected label. `#[story_arg(copy = path)]` on a
  derived struct or enum replaces that default `{:#?}` output with a
  `fn(&Self) -> String` formatter (which composes when the type sits inside a
  pair, `Option`, `Vec`, or outer struct, and combines with `seed` and `color`
  on the same type). Return an expression a trailing `,` can follow (use a
  `/* ... */` block comment rather than a trailing `//` line comment, which
  would comment out the comma in an outer list, tuple, or struct). `#[story_arg(color)]` on a `&'static str` field
  makes it a color, and on the struct makes every field written
  `&'static str` one (a type alias for it is not seen there).
  `#[story_arg(length(min = 0, max = 2, step = 0.125, unit = "rem"))]` on
  a `&'static str` field draws it as a `Bounded` number in that unit (a
  slider when it has both bounds) and gives the story the number with the
  unit after it, `"0.5rem"`; only `unit` is required. The story gets the
  start text as written (`"1.0rem"` stays so) until the number is edited.
  A start value in another unit (`"4px"`, `"0"`), or at a number the
  control cannot hold (outside the bounds or off the step), leaves the
  field a text box, so the story still gets the value it was given. A bound or step that is not a number literal,
  a min above the max, or a step not above zero does not compile, and
  neither does `length` beside `color` or `skip` on the same field, or on
  a field that is not a `&'static str`; in a struct with `color` on it, a
  `length` field is a length.
  `#[story_arg(range(2.0..=6.0, step = 0.25))]` on an `f64` or integer field
  draws it as a slider over that range, and the story gets the field's own
  type. The range is any `RangeInclusive` of that type, so a component's
  own `const` serves (`range(Self::POST, step = 0.25)`), and an `f64`
  field's is written `0.0..=1.0`, not `0..=1`. The step is optional, and 1
  for an integer. Prefer it to a `Bounded` field in a copy of the struct. A field that
  starts outside the range or off the step panics when the story is built,
  naming the field, and so do an empty or unbounded range, a step not above zero, and an
  integer range that reaches or spans 2^53. A `Vec` arg's seed is checked when Add
  is clicked, not when the story is built.
  `#[story_arg(lines)]` on a `String` or
  `&'static str` field draws it as a box of several lines (a `<textarea>`
  named for the field), four lines tall, or as many as `lines = 8` says;
  it keeps the newlines typed or pasted into it, which a text box drops.
  Its control is still `ArgControl::Text`, and the arg's `rows()` is
  `Some(rows)` (`None` for a box of one line). `lines = 0`, a
  `lines` that is not a whole number, `lines` beside `color`, `length`,
  or `skip`, and `lines` on a field of any other type do not compile.
  `#[story_arg(skip)]` keeps a field at its default with no control.
  A field whose type also derives `StoryArg` (a `Palette` inside a
  `Theme`) is a group of its own fields under the field's name, with the
  field's doc comment, and takes its options from its own struct: the
  outer struct's `color` does not reach into it. An `Option` of such a
  struct, as a field (`dark: Option<Palette>`) or a parameter, is the same
  group with a switch in its heading: off is `None`, and on again brings back
  the fields as they were left. The struct needs a seed,
  `#[story_arg(seed = DARK)]` on the struct (any expression of the
  struct's type, which can name a private `const`), which is where the
  fields start when the arg starts at `None`; it needs no `Default`.
  Without a seed the arg does not compile ("an `Option` or a `Vec` of
  `Palette` needs a seed for its fields"), and an `Option` of anything
  else has no control ("an `Option` or a `Vec` of `u32` has no control").
  The switch is the arg's `switch()`, an `RwSignal<bool>` (`None` for an
  arg that has none), and a reset puts it back with the fields.
  A `Vec` of such a struct, as a field (`tabs: Vec<Tab>`) or a parameter,
  with its default a `vec![..]` in the attribute (empty without one), is a
  list: a group of the struct's fields per item, named by its place
  (`tabs[0]`), each with a Remove button (named `Remove tabs[0]`), and an
  Add button (named `Add to tabs`) that appends an item at the struct's
  seed, which the struct needs here too. A reset puts back the items the
  list started with, at their start values. A list's code is `vec![...]` with
  its items formatted as `{:#?}` writes them; its items show none of their own. Its control is
  `ArgControl::List(list)`: `list.items()` gives each item's group arg,
  and `list.add()` and `list.remove(index)` do what the buttons do. A
  `Vec` of anything else has no control; a list of leaves (`Vec<String>`)
  keeps its length fixed as one arg per item.
  A field of any other type is a compile error at the field ("a field of
  type `u32` has no control", for an integer with no `range(..)`), and so is `color` on a field that is not a
  `&'static str`. An edited `&'static str` is leaked once per distinct
  text, for as long as the gallery runs, so the story needs no `Memo` or
  `leak` of its own. In a crate whose theoria is optional, write the
  derive and its options as `#[cfg_attr(feature = "stories",
  derive(theoria::StoryArg))]` and `#[cfg_attr(feature = "stories",
  story_arg(color))]`. A field's control is reached as
  `story.arg("theme")`'s `ArgControl::Group(fields)`, then
  `fields.arg("paper")`, and a nested group's the same way again
  (`fields.arg("palette")`'s `ArgControl::Group`).
- `#[derive(Clone, Debug, StoryArg)]` on an enum (no generic parameters or
  where clause, at least one variant) draws a menu of its variants followed
  by the chosen variant's fields as controls: unit variants show no fields
  under the menu, a one-field variant without a switch draws its control
  directly under the menu with no heading row, tuple variants name their
  fields `"0"`, `"1"`, and so on, and struct variants use their field names.
  Switching between two variants whose fields match in name, switch presence,
  and control kind carries the old variant's values into the new one (except
  `Vec` list fields, and a number with other bounds or another step,
  so each keeps its own); switching across different shapes leaves each variant's
  edited values in place, and a reset puts back the start variant and every
  variant's starting values. Fields of any variant other than the start
  one begin at `Default::default()`, so a field type without `Default` does
  not compile; a `range(..)` field there, or nested in a struct or enum there,
  begins at the number nearest its default that its slider holds. To give a slider a range that depends on another choice
  (a font axis's, by its tag), make that choice an enum with a `range(..)`
  field per variant. Variant fields take the same `#[story_arg(color |
  length(..) | range(..) | lines | skip)]` options and doc comments as struct fields;
  a tuple variant's field also takes `#[story_arg(name = "code")]` (alone
  or beside a control option, not `skip`) to show a display name in place of
  its index (`code`) in the panel while keeping `"0"` as `Arg::name()`.
  The enum takes `#[story_arg(seed = ...)]` for an `Option` or a `Vec` of
  it, `#[story_arg(color)]` for its `&'static str` fields, and
  `#[story_arg(copy = path)]` to format its Copy text with a
  `fn(&Self) -> String`. Without `copy`, Copy text
  qualifies each variant with the enum's name (`Code::Html(..)`). Its
  control is `ArgControl::Variant(variant)`: `variant.labels()`,
  `variant.selected()`, `variant.select(index)`, `variant.args()`, and
  `variant.arg(name)`.
- A pair `(A, B)` of field types (such as `(&'static str, Code)`) is a
  `StoryArg` and a field type: `ArgControl::Group` with two controls named
  `"0"` and `"1"`, and Copy text formatted as a tuple (`("Shell",
  Code::Html(..))`). In `#[story(...)]`, an arg holding a pair, an
  `Option<(A, B)>`, or a `Vec<(A, B)>` (or a `Signal` of one) can be
  written `arg(default = ..., fields = ("label", "code"))` to show display
  names in place of `"0"` and `"1"` (`label`, `code`, including on items
  Add appends) while keeping `"0"` and `"1"` as each field's `name()`. Any
  `Option<T>` or `Vec<T>` arg (for a derived struct, enum, or pair,
  combinable with `fields = (...)` on `Option<(A, B)>` and `Vec<(A, B)>`)
  also takes `seed = <value>` inside `arg(...)` in `#[story(...)]`, which
  sets what Add appends or where an `Option` starts from `None` without
  requiring `#[story_arg(seed = ...)]` on `T` (and overrides a type-level
  seed when one exists). Without a per-arg seed (or as a field), a
  `Vec<(A, B)>` is a list and an `Option<(A, B)>` is a
  switched group when both `A` and `B` can be seeded: defaultable field types
  (`bool`, `f64`, `String`, `&'static str`, `Bounded`, `Color`, `Option`,
  `Vec`) seed at their default, and a derived struct or enum needs
  `#[story_arg(seed = ...)]`. Without a per-arg `seed`, a pair holding an
  unseeded struct or enum, or a `Choice`, works as an arg or a field but
  not in a `Vec` or `Option`.
- A `T` parameter is read inside the generated view closure, so an edit to
  it runs the whole body again (and resets any signal the body creates). A
  `Signal<T>` parameter is the arg's signal, the same one on every run,
  and an edit to it redraws only what reads it. A story whose parameters
  are all signals runs its body once. Read a signal in a closure (`move ||
  x.get()`); a `get()` in the body itself makes the stage rerun the body
  as before. A `get()` in a component's children is read in that
  component's body, which Leptos runs untracked, so it never redraws, even
  under a closure around the whole view. Give it a closure of its own:
  `<Button>{move || words.get()}</Button>`.
- `Story::args()` returns `&[Arg]`: each `Arg` has a `name()`, the
  parameter's type as written (`ty()`, shown beside the name in the
  panel, so `Signal<f64>` reads as that), and its `control()`. Each
  control sits under its arg's name and type, as wide as the panel.
  The panel's Reset button puts every arg of the story back to its
  default, and `arg.reset()` does it for one; the panel shows either. A
  reset writes only an arg that was edited, so it reruns a story that
  takes values only when one of them changes.
- `story.view()` draws the story's body with its args' current values,
  inside the reactive owner a leptotes `dom` closure gives it. To test
  what a `Signal<T>` arg feeds, use `story.view_after(|c| ...)`, which
  takes `story.view()` before running the edits closure so an untracked
  build-time read fails the test:

  ```rust
  let dom = leptotes::dom(|| {
      swatch().view_after(|c| {
          c.arg("ink").set_color("rebeccapurple");
      })
  });
  ```

  For a story with plain-value `T` parameters (which `view()` reads when
  the body runs), edit through `story.controls()` before calling
  `story.view()`. `c` (`theoria::testing::Controls`) has `arg(name)` and
  `reset()`, and each `theoria::testing::Control` chains navigation
  (`field(name)` for a group or the selected enum variant, `item(index)`
  for a list) with per-control setters: `set_bool`, `set_num` (clamps and
  snaps a `Bounded` as the panel does), `set_text`, `set_color`,
  `select(index)` and `select_label(label)` (for a `Choice` or enum),
  `set_switch`, `add`, `remove(index)`, and `reset()`, and reads each
  control's current state with `bool()`, `num()`, `bounded()`, `text()`,
  `color()`, `selected()`, `selected_label()`, `switch()`, `code()` (the text
  the panel's Copy button puts on the clipboard), `label()`,
  `rows()`, and `arg()`. Any wrong control
  kind, missing name or label, or out-of-range index panics naming the
  control's full path (`tabs[0].1.0`). `story.arg(name)` is still there
  when a test wants `Option<Arg>` directly. The body needs no split into a
  function of its own for the test to reach it. The test compiles only
  where the story does: put the stories module under `#[cfg(any(test,
  feature = "stories"))]` and list theoria in `[dev-dependencies]` as well
  as the optional dependency, or run the tests with `--features stories` in
  the hook and in CI.
- `Stories::sweep_controls()` is the control sweep. It draws each story
  as the stage does, sets each control to another value in turn (text
  added to, a checkbox or a switch flipped, a number moved within its
  bounds, the next choice, another color, an item added to a list), and
  returns an `Unchanged { story, path }` for each one whose edit did not
  redraw the stage. Each field of a group is a control of its own, and so
  is each field of each item a list starts with, and each field of every
  variant of an enum. `path` is the arg's name for an arg, its switch, its
  variant menu, or its list's Add, and for a field, the path of what holds
  it and the field's name (`theme.corner.radius`, `tabs[0].label`,
  `code.Html.0`). A control that did not redraw is tried again with the
  switches that hold it on and the variants that hold it selected, and then
  with each other control edited first, so a read behind another control
  (an `href` drawn only while `link` is on, or a field behind switches that
  start off) counts. A control with no other value (a choice or enum of
  one) is skipped, and each control is reset after its edit. Run it in a
  native
  test over the crate's aggregator, in a build that compiles the stories:

  ```rust
  #[test]
  fn every_control_redraws_its_story() {
      assert_eq!(all_stories().sweep_controls(), []);
  }
  ```

  A leptotes wiring test renders once, so it shows what an arg's value
  draws but not that an edit redraws. The sweep holds that half for every
  control at once, and needs no browser test per control. It checks that
  an edit redraws, not what it draws, which stays the wiring test's
  claim. Its limits, all from drawing the stage as HTML under `ssr` (it
  panics without Leptos's `ssr` feature, which a leptotes dev-dependency
  turns on):

  - A control whose value never reaches the HTML is listed although the
    browser redraws it: a `prop:` or `bind:` attribute, and what an
    `Effect`, a resource, or `Suspense` writes. Put each one in the
    expected list, with a comment saying why. The assertion then fails if
    it starts to redraw, so the list does not go stale.
  - A read in a keyed `<For>`'s children counts as redrawn, but the
    browser keeps the rows whose keys did not change. A control read
    there needs a browser test.
  - A signal read in two places, once where it is tracked (an attribute
    closure) and once where it is not (a component's children), reruns
    the stage on an edit, so the sweep passes it. A wiring test that edits
    controls before calling `story.view()` misses it too, since it renders
    once with the new value in both places (`view_after` catches it when
    the test asserts on the untracked output). A control read in more
    than one place needs a browser test on the part that could stay
    stale.
  - A story that panics at the sweep's value (text that must parse, say)
    fails the sweep with a panic naming the story and the control's
    path. One that panics at its start values fails it with a panic
    naming the story alone.
- `theoria.toml`, `[gallery]` table: `crate` (package name), `path` (to
  the crate, relative to the config file), `aggregator` (path of the fn
  returning `Stories`), `features` (`csr` is added), `stylesheets`, and
  `copy-dirs`. An unknown key is an error.
- `stylesheets` and `copy-dirs` give the gallery's page a site's CSS and
  the folders it loads from, both relative to the config file:
  `stylesheets = ["../../brand/wordmark.css"]` and `copy-dirs =
  ["../../brand/fonts"]` for a stylesheet whose `@font-face` loads
  `fonts/cabin-latin.woff2`. Trunk puts the stylesheets at the root of the
  built gallery and copies each folder there under its own name, so a
  relative `url()` that starts with that name resolves as it does on the
  site. A story inherits the font and color the site gives the page (on
  `html` or `body`), in a layer or not; the sidebar, controls, and panel
  keep the gallery's fonts, colors, and borders, even under a reset such
  as Tailwind's preflight or a `color-scheme` on `:root`. A path that is not a file (for `stylesheets`)
  or a folder (for `copy-dirs`), a path with a `"`, and two folders of one
  name fail the run, naming them. `serve` rebuilds
  when one of them changes. Without them a component that takes its font
  from the site's CSS draws in the gallery's.
- `Stories`: what the aggregator returns, built with `.into()` from a
  `Vec<Story>` or `.collect()` from an iterator of them; it also iterates
  and extends, so per-module aggregators combine. `stories.gallery()` is
  the whole gallery as a view, styles included, and `stories.mount()`
  (behind theoria's `csr`) mounts it on `<body>`, declares its `theoria`
  layer ahead of the page's stylesheets, and logs any panic to the browser
  console, which is all the generated app does. With theoria's `csr`,
  building a story turns the logging on too, so a `Bounded` whose bounds
  cross shows its message, not only `RuntimeError: unreachable`. A panic
  in an aggregator ahead of its first story is not logged. A page that mounts
  `gallery()` itself puts `<style>@layer theoria;</style>` ahead of its
  stylesheets, or the gallery's rules for the page beat a site's that are
  in a layer.
- The stories crate's `csr` feature enables theoria's: `"theoria?/csr"`
  when theoria is an optional dependency (the usual `stories =
  ["dep:theoria"]`), `"theoria/csr"` when it is not. Cargo rejects the `?`
  form for a dependency that is not optional.
- The gallery build failing with ``no method named `mount` `` means one of
  two things. Found for `Stories`: the crate's `csr` does not enable
  theoria's. Found for a `Vec`: the aggregator returns `Vec<Story>`, not
  `Stories`.
- A story's URL is the gallery's with `?story=` and the story's full name,
  form-encoded but with each `/` left as it is
  (`?story=Version+bar/Playground`). It opens that story
  over the one stored in `localStorage`; with no `story` in the URL the
  stored story opens, else the first. A name no story has is reported on
  the stage, with nothing marked in the sidebar. Selecting a story
  rewrites the URL without a history entry, and each sidebar entry is an
  `<a>` linking to its story's URL, marked `aria-current="page"` when its
  story is on the stage. A browser test opens a story by building that
  URL with `form_urlencoded::byte_serialize`, never by clicking its label,
  which another story in a different group may share. The gallery reads a
  `/` written as `%2F` too; to compare an `href` or the address with what
  the gallery writes, add `.replace("%2F", "/")`.
- A browser test uses only these selectors for the gallery itself. They
  stay the same in every patch release of a minor version (all of 0.1.x),
  and any other class or element of the gallery can change in any release:
  - `.theoria-nav`: the sidebar. `.theoria-nav a` is the link to each
    story, and `.theoria-nav [aria-current=page]` the selected story's.
  - `.theoria-stage`: the stage, around what the story draws. Scope every
    query for the component to it.
  - `.theoria-controls`: the controls, absent for a story with no args.
    `.theoria-controls [aria-label="<name>"]` is the control of the arg or
    field the panel shows as `<name>`. Name the element too, since a name
    can match several: a slider (`input[type=range]`) and its number box
    (`number`), a swatch (`color`) and its text (`text`), and a group and
    its enum's menu (`select`) or its `Option`'s switch (`checkbox`).
  - `.theoria-controls [role=group][aria-label="<name>"]`: the group of a
    struct, enum, or list arg. Look for a field inside its group, since
    fields of two groups can share a name. A list's items are groups named
    by their place (`tabs[0]`).
- `theoria serve [--port 8081]`, `theoria build`, `theoria generate`, each
  with `--config <file>` (default `theoria.toml`). A config change needs a
  re-run of `serve`.
- Build the CLI in the consumer's workspace, so its `Cargo.lock` records
  it with the stories' theoria: a small package (say `tools/gallery`)
  whose one dependency is `theoria-cli`, written the way `theoria` is
  (`theoria-cli = "0.1"` beside `theoria = "0.1"`, or the same `git` and
  `branch`, `tag`, or `rev`), and whose `src/main.rs` is
  `fn main() -> std::process::ExitCode { theoria_cli::run(std::env::args_os()) }`.
  `[alias] theoria = "run -q -p gallery --"` in `.cargo/config.toml` makes
  it `cargo theoria serve`. Not an example in the components' crate: an
  example links that crate, so it builds the components natively, and
  `cargo test` builds the CLI with every run. A `theoria` from `cargo
  install` stays at the version it installed, and one older than the
  library fails or rewrites the gallery in an old shape.
- Each run copies the `Cargo.lock` of the stories crate's workspace into
  the generated app (its own workspace), so the gallery builds on the
  versions that lockfile records and needs no lockfile copied in by hand.
  The app depends on nothing but the stories crate. A lockfile change needs a re-run
  of `serve`. A workspace with no lockfile yet leaves the app's own in
  place. A crate that its workspace neither lists nor excludes is an
  error, since cargo cannot say which lockfile it builds on.

## Terms

The design terms theoria uses, defined in each type's rustdoc and in the
README's Terms list. A feature that brings in a new one adds it to both
and here.

**Stories**

- **component explorer**: a tool that shows a UI's components one at a
  time, outside the app that uses them.
- **story**: a named preview of a component, with args a person can change
  (`Story`).
- **arg**: an input to a story, which a person can change in the gallery
  while it shows the story (`Arg`).
- **playground**: a story with one control for each input of its
  component, for trying them in any combination.
- **control sweep**: a native test that sets each control of each story
  to another value in turn and lists each one whose edit did not redraw
  its story's stage (`Stories::sweep_controls`).

**The gallery**

- **gallery**: the app the CLI builds from a crate's stories: the sidebar,
  the stage, and the panel (`Gallery`).
- **sidebar**: the list of story names down the left of the gallery,
  nested at each `/` in a name (`StoryNav`).
- **stage**: the middle of the gallery, where the selected story is drawn.
- **panel**: the column right of the stage, with the story's description,
  its controls, and its source.
- **divider**: the bar between the stage and the sidebar or the panel,
  dragged or moved with the arrow keys to set that column's width.

**Controls, in the panel**

- **control**: the part of the panel that edits one arg: a checkbox, a box
  to type in, a box of several lines, a slider, a swatch, or a menu;
  Storybook's "knob"
  (`ArgControl`).
- **group**: the controls of a struct arg's fields, drawn together under
  the arg's name (`Arg::group`).
- **switch**: a checkbox in a group's heading that turns an optional
  struct arg on and off (`Arg::switch`).
- **list**: the controls of a `Vec` arg: a group per item, named by its
  place, each with a Remove button, and an Add button after them
  (`ListControl`).
- **slider**: a bar whose handle is dragged from one bound to the other
  (`Bounded`).
- **swatch**: a small patch filled with a color, beside the color's text
  (`Color`).
- **picker**: the browser's own dialog for choosing a color, which a
  swatch opens (`Color`).

**Styling**

- **cascade layer**: a named tier of CSS rules (`@layer`). A page's layers
  rank in the order it first names them, and a rule in no layer beats them
  all, short of `!important`; the gallery's rules for the page are in the
  lowest (`Gallery`).
- **reset**: a stylesheet that clears the browser's default styles, such
  as Tailwind's preflight. The panel's Reset button is another thing: it
  puts every arg back to its default.
