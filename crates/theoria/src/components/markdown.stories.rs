//! theoria stories for the Markdown block that draws a story's description —
//! theoria dogfooding its own component as a fixture (one level; not a
//! Gallery-in-Gallery). Compiled only under the `stories` feature.

use leptos::prelude::*;

use super::Markdown;
use crate::{Choice, Story, story};

/// Every kind of block a description can hold.
const EVERY_BLOCK: &str = "\
# Heading 1
## Heading 2
### Heading 3
#### Heading 4
##### Heading 5
###### Heading 6

A paragraph with *emphasis*, **strong** text, `code`, and a [link](#).

- a bulleted item
- another

1. a numbered item
2. another

> A quote.

```
let code = \"a block\";
```

---

The last paragraph.
";

/// Every kind of block a description can hold. The docs panel draws them in
/// the gallery's font; pick another to see them under it.
#[story(
    name = "Markdown · every block",
    font = Choice::labelled([
        ("Site", "inherit"),
        ("Gallery", "-apple-system, Segoe UI, Roboto, Helvetica, Arial, sans-serif"),
        ("Serif", "Georgia, serif"),
        ("Mono", "ui-monospace, monospace"),
    ]),
)]
fn every_block(font: Signal<Choice<&'static str>>) -> impl IntoView {
    view! {
        <div style:font-family=move || font.get().value()>
            <Markdown text=EVERY_BLOCK />
        </div>
    }
}

pub fn stories() -> Vec<Story> {
    vec![every_block()]
}
