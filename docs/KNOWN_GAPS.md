# Known gaps

How this version of the interface differs from the first one, what it does not do, and what was and was
not tested. Read this before judging a difference.

## What changed

The panel keeps its size and its behaviour (the 700 px panel, the 6 x 108 px grid, the rows Rust lays
out, every key and click). What changed is how it is drawn: it is made of the Malva kit.

* **Surfaces are neutral.** The panel is the kit's `raised` surface (graphite in dark, white in light)
  with a hairline rim, not a purple-tinted gradient. The brand's rule is that the plum marks only what
  can be acted on or is selected.
* **Selection is the kit's faint plum wash** (`accent-wash`), in the grid and in the list, with the row's
  hint (*Open*, *Copy*...) and the return arrow in the accent colour. The first version filled the row
  with a plum gradient and white text.
* **Type is Inter**, which the kit embeds; the first version used the system font. Result titles are
  16 px, not 17 px.
* **The three built-in rows** (calculator, command, web search) use the kit's own app pictures
  (`calculator`, `terminal`, `browser`) instead of tiles drawn in the interface.
* **Fallback tiles** (an app with no icon) use six tints in the family of the kit's app pictures: orchid,
  blue, green, orange, violet and graphite. Most of the colours are the kit's own; the green and the dark
  ends of orange and violet are matched by eye. Rust still picks the tint, so an app keeps its colour.
* **The footer shows its keys as key caps**, drawn with the kit's arrow icons, instead of one line of
  arrow characters. The words are the same, and the grid's footer says *type to search* as before.
* **A thin scroll bar** from the kit appears while scrolling and while the pointer is over it (the first
  version had none).
* **The clear button and the *esc* cap** are small neutral fills; the cross on the clear button turns plum
  while the pointer is over it.
* **`Theme`** has `dark` and `font` only. The twelve colour outputs it used to have are the kit's tokens
  now (`vendor/malva-ui/slint/tokens.slint`).

## Left as it was

* No backdrop blur: Slint cannot blur what is behind a window. The panel is opaque; the compositor can
  blur or dim behind it (`packaging/hyprland.conf`).
* The window is 760 x 590 px with a 30 px margin round the panel for its shadow, as before. The shadow is
  smaller than the first version's (30 px blur, 10 px down, against 44 px and 18 px), so less of it is
  cut off at the window's edge; a tall result list still leaves only 7 px below the panel.
* The grid shows three and a half rows (396 px, as before). With more than 18 apps the last row is cut
  off at the footer until you scroll or move the selection to it.
* Clicking outside the panel does not close it (README, *Known limits*).

## What was tested

* **Every `.slint` file compiles** with Slint 1.18.1 (`slint-viewer --check` on `ui/launcher.slint`,
  `preview/preview.slint` and `preview/harness.slint`).
* **`tools/check_api.py`** finds 0 problems: the window, `Row`, `GridApp` and `Theme` offer everything
  `src/` calls, with the same types and directions. It was also shown to report a missing callback, a
  changed field type, a missing field, an extra field and a changed property direction when each was put
  into a scratch copy.
* **`tools/interaction-test.py`** drives `preview/harness.slint` through the Slint MCP server and passes
  **27 checks**: a click on grid cells and on result rows (headers do not answer), every key the field
  handles in both modes (the arrows, Tab, Shift-Tab, Enter, Esc, Backspace; Left and Right edit the text
  while searching), typing reports the whole text, the clear button, and that the grid scrolls to the
  selected app (a click on a cell below the fold only works if it did).
* **`build.rs`** compiles, passes `clippy -D warnings` and `rustfmt --check` against a stand-in with the
  signatures of `slint-build` 1.x that it calls (`CompilerConfiguration::new().with_library_paths(...)`,
  `compile_with_config`), the same calls as the Task Manager's `build.rs`.
* **The 20 pictures** (10 scenes, dark and light) render to `docs/screenshots/`.

## What was not tested

* **Nothing was built with Cargo.** The crates (`slint`, `slint-build`) could not be downloaded where this
  was made, so `cargo build` and `cargo test` have not run against this interface. Everything above is the
  Slint compiler and the Slint MCP server, which share their front end with the Rust generator but are not
  it. The first thing to do is `cargo run --release`; the second is `cargo test`.
* **Real icon themes.** The pictures use the kit's app pictures as sample icons.
* **A real desktop.** The window's transparency, its position and its focus on Hyprland or X11.
* **Accessibility tools and a screen reader.**
