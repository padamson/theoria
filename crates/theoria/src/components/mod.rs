//! theoria components, colocated Storybook-style: each `<name>.rs` sits beside
//! its `<name>.stories.rs` (theoria stories, `stories` feature) and
//! `<name>.native.tests.rs` (leptotes native-lane tests, `cfg(test)`). The
//! dotted file names need `#[path]` since they aren't valid Rust module
//! identifiers.

mod controls;
mod gallery;
mod markdown;
mod show_code;
mod story_nav;

pub use controls::Controls;
pub use gallery::Gallery;
pub use markdown::Markdown;
pub use show_code::ShowCode;
pub use story_nav::StoryNav;

#[cfg(feature = "stories")]
#[path = "controls.stories.rs"]
mod controls_stories;
#[cfg(feature = "stories")]
#[path = "gallery.stories.rs"]
mod gallery_stories;
#[cfg(feature = "stories")]
#[path = "markdown.stories.rs"]
mod markdown_stories;
#[cfg(feature = "stories")]
#[path = "show_code.stories.rs"]
mod show_code_stories;
#[cfg(feature = "stories")]
#[path = "story_nav.stories.rs"]
mod story_nav_stories;

/// All theoria stories (its own leaf components used as fixtures), so theoria can
/// be previewed in its own gallery: `theoria serve --config theoria-e2e.toml`.
#[cfg(feature = "stories")]
pub fn stories() -> crate::Stories {
    story_nav_stories::stories()
        .into_iter()
        .chain(controls_stories::stories())
        .chain(show_code_stories::stories())
        .chain(markdown_stories::stories())
        .chain(gallery_stories::stories())
        .collect()
}

#[cfg(test)]
#[path = "controls.native.tests.rs"]
mod controls_native_tests;
#[cfg(test)]
#[path = "markdown.native.tests.rs"]
mod markdown_native_tests;
#[cfg(test)]
#[path = "show_code.native.tests.rs"]
mod show_code_native_tests;
#[cfg(test)]
#[path = "story_nav.native.tests.rs"]
mod story_nav_native_tests;

#[cfg(test)]
#[path = "gallery.native.tests.rs"]
mod gallery_native_tests;
