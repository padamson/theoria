# T21 — A site's stylesheets and assets in the gallery

*Pulled by: cqa-grader's landing site (2026-11-28), whose gallery shows
pyle's components under the site's `Theme`. The colors came through, since
pyle writes them as CSS variables, but the font did not: the theme names
Cabin, which the site declares in `brand/wordmark.css` with an `@font-face`
that loads `fonts/cabin-latin.woff2`, and the generated page loaded neither.*

## Story

As a Leptos developer whose components take their fonts or other styles from
the site's CSS, I want the gallery's page to load that CSS and the files it
points to, so that a story looks as the component will on the site.

## Vertical slices

- **T21.0 — stylesheets and folders from `theoria.toml`** ✅
  - [x] `stylesheets` in `[gallery]` links each file, in order, after the
        gallery's own styles, for Trunk to bundle
  - [x] `copy-dirs` has Trunk copy each folder beside the stylesheets,
        under its own name, so a relative `url()` in them resolves as it
        does on the site
  - [x] both are relative to the config file, and a path that is not a
        file (for `stylesheets`) or a folder (for `copy-dirs`), a path with
        a `"`, or two folders of one name fail the run, naming them, before
        anything is written
  - [x] `serve` watches them

## Notes / refs

- Trunk joins a link's `href` to the page's folder even when it is
  absolute, so each is written relative to the harness folder. It decodes
  no entities in it either, so a path is written as it is, and one with a
  `"` is refused.
- A Tailwind input (`rel="tailwind-css"`) is not covered: the gallery draws
  components, which need the site's fonts and variables, not its utilities.
- The gallery's own styles still live in the CLI (PLAN.md, "Known defects").

## Deferred

Found in review of T21.0 and left until a consumer hits them:

- The hrefs are worked out from the path text, without resolving
  symlinks, so a symlinked `target/` gives hrefs that point to the wrong
  place, and Trunk fails the build naming the path it could not find.
- A copy-dir that contains the harness (`copy-dirs = ["."]` in a
  `theoria.toml` at the workspace root) is not refused. Trunk would copy
  `target/` into the gallery, and a watch on it would loop the rebuild.
- `Path::is_file` and `Path::is_dir` return false on a permission error
  too, so a path the run cannot read is reported as not a file or not a
  folder.
- The gallery's styles are not in a cascade layer. A site rule inside an
  `@layer` (pyle's `@layer pyle`, say) loses to an unlayered gallery rule
  that matches the same element, whichever comes first. An `@layer
  theoria` around the gallery's styles would let any site rule win.
