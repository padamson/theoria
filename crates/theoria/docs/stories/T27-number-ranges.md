# T27 — A number field as a slider

*Pulled by: pyle's `Brand/Shape the mark` and `Brand/Playground`
(2026-12-29). `Gate` holds plain `f64` and `u8`, so its story keeps a
second copy of the struct in `Bounded` and converts both ways. And a font
axis's slider keeps the range of the tag it was seeded with, whatever tag
is typed in next.*

## Story

As a Leptos developer shaping a component's numbers in the gallery, I want
a slider on the struct the component already takes, over the range it
already states, so that the playground needs no struct of its own.

## Vertical slices

- **T27.0 — a range on a number field** ✅
  - [x] `#[story_arg(range(<range>, step = <step>))]` on an `f64` or integer
        field draws it as a slider and gives the story the field's type
  - [x] the range is any `RangeInclusive` of the field's type, and the step any
        expression of that type
  - [x] a start the slider cannot hold, an empty or unbounded range, an
        integer range that reaches or spans 2^53, and a step not above zero panic,
        naming the field
  - [x] on a field that is not a number it is a compile error at the field
  - [x] in an enum, each variant's field keeps a range and a number of its
        own, and a variant the story did not start on begins within its
        ranges, those of a struct it holds too

## Notes / refs

- A slider whose range follows another field is an enum with a `range(..)`
  field per variant, rather than a field that reads another.
- `length(..)` falls back to a text box for a start it cannot hold, since
  that may be a length in another unit. A number outside its own range can
  only be a mistake, so it panics.
- `f32` has no control yet: its steps need rounding of their own.
