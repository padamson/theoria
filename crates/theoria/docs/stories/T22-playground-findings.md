# T22 — What pyle's theme playground found

*Pulled by: pyle's `Theme/Playground` on `#[derive(StoryArg)]` (2026-12-04),
ahead of theoria 0.1.0. Its `dark: Option<Palette>` group made pyle give
`Palette` a public `Default` it did not want, a story's `:root` rule turned
the panel's text boxes dark, and `Theme.radius`, a `&'static str` length,
lost the slider it had before the move.*

## Story

As a Leptos developer designing a theme in the gallery, I want an optional
part of it to start switched off without changing my crate's API, the
panel to look the same whatever my stylesheet does to the page, and a CSS
length to get a slider, so that the playground fits the theme rather than
the theme the playground.

## Vertical slices

- **T22.0 — an `Option` group starts from a seed** ✅
  - [x] `#[story_arg(seed = ...)]` on a struct is where an `Option` of it
        starts its fields when the arg starts at `None`, for a parameter
        and a field alike
  - [x] the struct needs no `Default`
  - [x] an `Option` of a struct with no seed is a compile error at the
        parameter or field, naming the struct and the fix
- **T22.1 — the panel keeps its own color scheme** ✅
  - [x] a story or site rule that sets `color-scheme` on `:root` leaves the
        sidebar's and the panel's controls drawn light
  - the stage keeps the site's scheme, so a story's own controls look as
    they do on the site; its white card under a dark scheme is the
    backgrounds work of T7
- **T22.2 — a CSS length as a slider** ✅
  - [x] `#[story_arg(length(min, max, step, unit))]` on a `&'static str`
        field draws it as a number in that unit (a slider with both bounds)
        and writes back the number with the unit
  - [x] a start value that is not a number in that unit, or that the
        number's bounds or step cannot hold, draws as a text box, so the
        story gets the value it was given
  - [x] the story gets the start text as written until the number is edited
  - [x] a length with no unit, a bound or step that is not a number, a min
        above the max, a step not above zero, `length` beside `color` or
        `skip`, and `length` on a field that is not a `&'static str` are
        compile errors naming the field or the key
