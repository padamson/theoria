# T25 — An enum arg, a pair arg, and a box of lines

*Pulled by: pyle's `Code tabs/Playground` and `Code block/Playground`
(2026-12-12). `CodeTabs` takes `tabs: Vec<(&'static str, Code)>`, with
`Code` an enum of `Text(String)` and `Html(String)`, and neither an enum
nor a tuple can be an arg, so both playgrounds stand in a struct of their
own and map it onto the prop. Their Copy text is that struct, which no
site can paste. And a `code` arg is a one-line text box, which drops the
newlines of the code it is meant to hold.*

## Story

As a Leptos developer trying a component that takes an enum, a pair, or
several lines of text, I want an arg of that type with controls that edit
it, so that the playground takes the input as a site writes it and copies
code a site can paste.

## Vertical slices

- **T25.0 — a box of lines** ✅
  - [x] `#[story_arg(lines)]` on a `String` or `&'static str` field draws
        it as a `<textarea>` four lines tall, or as many as
        `lines = <rows>` says
  - [x] the story gets the newlines typed or pasted into it
  - [x] Reset shows the field's start text in the box again
  - [x] `lines = 0`, a `lines` that is not a whole number, `lines` beside
        `color`, `length`, or `skip`, or on the struct, is refused by the
        derive; on a field that is not text it is a compile error at the
        field
- **T25.1 — an enum** (to do)
  - [ ] `#[derive(StoryArg)]` on an enum: a menu of its variants, then the
        chosen variant's fields as controls; a variant with no fields is a
        plain choice
  - [ ] each variant keeps its fields' values while another is chosen
  - [ ] its Copy text is the code a site writes (`Code::Html("..")`)
- **T25.2 — a pair** (to do)
  - [ ] a `(A, B)` of field types is an arg or a field, a group of two
        controls, and its Copy text is `("Shell", ..)`
  - [ ] a `Vec` of pairs is a list

## Notes / refs

- `lines` is a field option only: a `#[story]` parameter takes no
  options, and pyle's `code` is a field of `Code`'s variants once T25.1
  lands.
