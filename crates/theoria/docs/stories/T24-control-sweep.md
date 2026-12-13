# T24 — A control sweep

*Pulled by: pyle's `Button link`, `Prose`, and `Section` playgrounds
(2026-12-12), whose words box set its signal while the stage stayed as it
was: each read `words.get()` in a component's children, which Leptos runs
untracked. pyle's leptotes wiring tests passed, since one render cannot see
a redraw, and pyle caught it only with a hand-written browser test per
control.*

## Story

As a Leptos developer writing playgrounds, I want one test that edits every
control of every story and tells me which edits the stage never showed, so
that a signal read where nothing tracks it is caught without a browser test
per control.

## Vertical slices

- **T24.0 — the sweep over an arg's own control** ✅
  - [x] `Stories::sweep_controls()` draws each story as the stage does,
        sets each control to another value in turn, and returns an
        `Unchanged` for each one whose edit did not redraw the stage
  - [x] a tracked read whose new value draws the same HTML (a clamped
        number) is not listed
  - [x] a control read only while another is off its default is tried
        again with each other arg edited first, and is not listed
  - [x] a story that panics at the sweep's value fails it with a panic
        naming the story and the arg
  - [x] a `get()` in a component's children is listed, and the same
        `get()` in its own closure, or a plain value arg, is not
  - [x] a checkbox is flipped, a number moved, text added to, a bounded
        number moved a step within its bounds, a color changed, and a
        choice moved to the next option
  - [x] a control with no other value (a choice of one, a bounded number
        whose min is its max) is skipped
  - [x] each arg is back at its default after its edit
  - [x] every unchanged control of every story is listed, in order
- **T24.1 — groups, switches, and lists** ✅
  - [x] each field of a group is edited, and listed by its path
        (`theme.corner.radius`)
  - [x] a switch is flipped, and listed by its arg's name
  - [x] a list gets an item, and listed by its name; each field of each
        item it starts with is edited, and listed by the item's place
        (`tabs[0].label`)
  - [x] a field behind switches that start off is tried again with the
        switches on
  - [x] a story that panics at a field's edit is named with its path
  - [x] a story that panics at its start values is named without an
        edit

## Notes / refs

- It runs natively: a memo that draws the story as HTML reruns for the
  reads the stage's reactive closure tracks, and counts its runs, so no
  gallery build or browser is needed. It needs Leptos's `ssr` feature.
- It claims that an edit redraws, not what it draws; the latter stays a
  leptotes wiring test.
- A `prop:` or `bind:` attribute, and what an `Effect`, a resource, or
  `Suspense` writes, never reach the HTML, so a control that feeds only
  those is listed. A site puts it in the list its test expects, which
  fails if it starts to redraw, so no opt-out is needed.
- A read in a keyed `<For>`'s children counts as redrawn, though the
  browser keeps the rows whose keys did not change. That needs a browser
  test.
