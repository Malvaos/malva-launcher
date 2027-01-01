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
  now (`vendor/Malva-ui-toolkit/slint/tokens.slint`).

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


## Toolkit pass (all shared parts from the Malva UI toolkit)

* **Search field.** The panel's own `TextInput`, magnifier and clear button are replaced by the toolkit's
  `SearchField` (50 px high, text at the toolkit's title size). The toolkit's field got one new callback for
  this, `intercept-key`, which keeps Esc, Tab, Shift+Tab and the arrow keys going to Rust as before. The "esc"
  cap stays as the panel's own small piece. The field is now a capsule inside the header, not bare text.
* **Icons.** The three built-in rows and the sample icons in `preview/` are the toolkit's full-colour icons
  (`icons/colour/*.svg`; browser = applications-internet, editor = text-editor, store = app-store). The letter
  tiles for apps without an icon take their six colours from toolkit tokens instead of hex values.
  `tools/gen_preview.py` was changed to match and regenerates `preview/sample.slint` byte for byte.
* **Still not from the toolkit.** The grid, the result rows and the footer's key caps are this app's own
  layout. The preview scenes keep one hex value (`#17304F`, the stand-in wallpaper behind the panel).
* **Built and run for real (2026-12-07).** `cargo build` and `cargo test` pass (11 tests) with Rust 1.97, and the program
  starts under a virtual X display and shows the installed applications. The repository had no `Cargo.lock`; the one
  that is now included resolved Slint to 1.19.1. Not repeated: `tools/interaction-test.py` names the toolkit's field
  (`SearchField::inp`, `SearchField::clear-hit`) and has not been run again; nothing was tried on a real desktop.
