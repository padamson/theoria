# T23 — A list arg

*Pulled by: pyle's `Code tabs/Playground` (2026-12-10). `CodeTabs` takes a
list of tabs, and with no control for a `Vec` the playground holds two,
as args `first` and `second`, so a site's `tabs` is not what the panel
shows and a third tab cannot be tried. pyle's `CardGrid` wants the same.*

## Story

As a Leptos developer trying a component that takes a list, I want the
list as one arg, with a group of controls per item and buttons that add
and remove items, so that the playground takes the input as a site writes
it and any length can be tried.

## Vertical slices

- **T23.0 — a `Vec` of a struct** ✅
  - [x] a `Vec<T>`, `T` a struct that derives `StoryArg` with a seed, is a
        `#[story]` arg or a field, its default a `vec![..]` in the attribute
  - [x] the panel draws one group per item, named by its place
        (`tabs[0]`), each with a Remove button, and an Add button after them
  - [x] Add appends an item at the struct's seed, Remove takes that item
        out, and the story gets the list as it then stands
  - [x] Reset puts back the items the list started with, at their start
        values
  - [x] a top-level list's code is the list as `{:#?}` writes it
  - [x] a `Vec` of a struct with no seed, or of anything but such a struct,
        is a compile error at the parameter or field

## Notes / refs

- An item starts at the seed, not at a copy of the last item, as an
  `Option` switched on from `None` does, so the two read alike.
- A `Vec` of a leaf (`Vec<String>`) is not pulled: a playground that needs
  one keeps its length fixed with one arg per item.
