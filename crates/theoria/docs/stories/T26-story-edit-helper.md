# T26 — Draw a story after editing its controls

*Pulled by: pyle's `.stories.rs` tests (2026-12-13). Every crate with
playgrounds tests which control feeds which input by building the story,
editing its args, and rendering the view. Without a helper in theoria, each
crate writes its own (`drawn_after_edits`, `write`, and hand-opened
`ArgControl` matches).*

## Story

As a Leptos developer testing a playground story, I want to edit its controls
through per-control setters and draw the story after those edits, so that my
wiring tests fail when an arg is read untracked and panic naming the arg when
a control's kind changes.

## Vertical slices

- **T26.0 — `Story::view_after` and `testing::{Controls, Control}`** ✅
  - [x] `Story::view_after` takes `self.view()` before running the edits
        closure so an untracked build-time read fails the test
  - [x] `Controls::arg` and `Controls::reset` address top-level args;
        `Control::field` reaches group and selected-variant fields;
        `Control::item` reaches list items
  - [x] Setters for every control kind (`set_bool`, `set_num` for `Num` and
        `Bounded`, `set_text`, `set_color`, `select` and `select_label` for
        `Choice` and `Variant`, `set_switch`, `add`, `remove`, `reset`)
  - [x] Wrong control kind, missing arg/field/label, and out-of-range index
        panic naming the control's full path (`tabs[0].1.0`)
