# Malva Launcher

The app menu for Malva OS: a Spotlight-style search and a Launchpad-style app grid in one panel,
written in Rust with [Slint](https://slint.dev) and drawn with the Malva design kit. The Malva Dock's
Apps icon already runs it.

| | |
|---|---|
| ![the app grid, dark](docs/screenshots/dark-grid.png) | ![the app grid, light](docs/screenshots/light-grid.png) |
| ![search results, dark](docs/screenshots/dark-search-apps.png) | ![the calculator, light](docs/screenshots/light-search-calculator.png) |

More in [`docs/screenshots/`](docs/screenshots): the grid with other apps selected, the calculator, a
command, the web row, a long list, long names and no results, every one in dark and light.

- **Empty search:** a grid of every installed app. Move with the arrow keys, open with Enter, or click.
- **Type to search:** fuzzy matching on names, descriptions and keywords. Apps you open often rank higher.
- **Calculator:** `24*3+8` shows `80`, and Enter copies it (`+ - * / % ^`, parentheses, `sqrt sin cos tan ln log abs round floor ceil pi e`).
- **Commands:** start with `>` to run a shell command, for example `> htop`.
- **Web:** anything else can be searched on the web (DuckDuckGo, or set `MALVA_SEARCH_URL`, with `%s` for the query).
- Reads the standard `.desktop` files (including Flatpak exports) and icon themes. Apps without a findable icon get a tile with their initial.
- Run it again while it is open to close it, so one key binding opens and closes the menu.
- Dark and light themes.

| Key                  | Action                                         |
| -------------------- | ---------------------------------------------- |
| Up / Down, Tab       | move through results (arrows move the grid)    |
| Enter                | open the selected row                          |
| Esc                  | clear the search, or close when it is empty    |

## Build and run

Debian / Ubuntu:

```sh
sudo apt install build-essential pkg-config libfontconfig1-dev libxkbcommon-dev
cargo run --release
```

Fedora: `sudo dnf install gcc pkgconf-pkg-config fontconfig-devel libxkbcommon-devel`
Arch: `sudo pacman -S base-devel fontconfig libxkbcommon`

The Malva kit (`@malva/...` in the `.slint` files) is in `vendor/Malva-ui-toolkit`, and `build.rs` points the Slint
compiler at it, so building needs no network access beyond the crates.

`cargo test` runs the tests for the `.desktop` parser, search ranking, calculator and URL encoding.
Without a local toolchain, push the project to GitHub: `.github/workflows/build.yml` builds it and
attaches a Linux binary to the run.

```
--query TEXT   start with TEXT in the search field
--light / --dark
```

## Using it

- **Open it with a key.** On Hyprland, add `bind = SUPER, SPACE, exec, malva-launcher`. The same key closes it again.
- **Hyprland rules:** `packaging/hyprland.conf` makes the window float, centre, keep focus and dim what is behind it.
  Rule syntax changes between Hyprland versions, so adjust a line if yours is rejected.
- **X11:** it places itself centred near the top of the screen.
- **Other Wayland compositors:** use a window rule for the window titled "Malva Launcher" (floating, centred, focused).
  Apps cannot position themselves on Wayland, and Slint has no layer-shell support.
- **Copying calculator results** needs `wl-copy` (Wayland), `xclip` or `xsel` (X11).

## The interface

```
ui/launcher.slint            the file build.rs compiles: exports LauncherWindow, Row, GridApp and Theme
ui/launcher-window.slint     the window: every property and callback that src/main.rs uses
ui/types.slint               the two structs src/main.rs builds, Row and GridApp
ui/theme.slint               Theme: `dark` and `font`, the two things Rust sets
ui/components/               launcher-panel.slint (search field, grid, results, footer) and tiles.slint
vendor/Malva-ui-toolkit/             the Malva kit, a Slint library (`@malva/...`); copy, do not edit
preview/                     the scenes the pictures are made from, and a stand-in for the Rust side
tools/                       check.sh, check_api.py, interaction-test.py, render_all.py, gen_preview.py, shot.sh
docs/screenshots/            what every scene looks like, dark and light
docs/first-version/          the interface file as it was before the kit, for tools/check_api.py
docs/KNOWN_GAPS.md           what changed in the look, and what was and was not tested
```

## What changed for the Rust code

Nothing in `src/` and nothing in `Cargo.toml`. `build.rs` now also tells `slint-build` where the kit is.
The window has the same seven properties and four callbacks, `Row` and `GridApp` have the same fields,
and `Theme` still has `dark` and `font`. `Theme` lost twelve read-only colour outputs (`orchid`,
`panel`, `selection`, ...) that nothing in `src/` read; the colours now come from the kit.
`tools/check_api.py docs/first-version/launcher.slint ui/launcher.slint --src src` checks this.

`Theme.font` now starts as `Inter` (the kit embeds it) where it used to be empty, which meant the system
font. Rust never sets it. To go back to the system font, change that line in `ui/theme.slint` to `font: "";`.

## Customising

| To change                            | Edit                                                                |
| ------------------------------------ | ------------------------------------------------------------------- |
| Colours, radii, type, motion         | the kit's tokens, `vendor/Malva-ui-toolkit/slint/tokens.slint` (change them in the kit, not here) |
| Fallback icon tiles                  | the `Tints` global in `ui/components/tiles.slint`                   |
| The panel's size, the grid's cells   | the properties and `width` at the top of `LauncherPanel` in `ui/components/launcher-panel.slint`; the window is the panel plus 30 px each side (`ui/launcher-window.slint`) |
| Grid columns                         | `columns` in `LauncherPanel` (6 columns of 108 px fill the 700 px panel; Rust reads it for the arrow keys) |
| How many apps a search shows         | `MAX_APP_RESULTS` in `src/main.rs`                                  |
| Ranking                              | `src/search.rs`                                                     |

## Checks

```sh
tools/check.sh                       # compiles every .slint, checks the window against src/, runs 27 interaction checks
tools/render_all.py                  # the pictures, into docs/screenshots
```

They need `slint-viewer` 1.18, `xvfb-run` and Python 3 (and Pillow, optionally, to shrink the pictures).

## How search ranks

Each of an app's name, generic name, keywords and id is scored against the query: a prefix match
beats a word start, which beats a substring, which beats scattered letters in order (`ffx` finds
Firefox). The name counts most. A small bonus for how often you launched the app breaks ties, and
launches are counted in `~/.local/share/malva/launcher-history`.

## Known limits

- No file search, window switching, units or currency yet.
- Icon lookup is simplified (the `hicolor` theme first, then the others), so a few apps show a letter tile.
- Clicking outside the panel does not close it; press Esc, or the key binding again.
- The transparent area around the panel (30 px each side, and the space below a short result list) belongs to the window.

## Icons

Icons: the kit's glyphs are Google Material Symbols, Rounded (weight 400; 190 of the kit's 199 glyph names; the other 8 names are second names for the same drawings and `malva` is the Malva mark, which is Malva's own), the Malva icon system's rule for plain one-colour glyphs, and nothing comes from Font Awesome. The app icons (`ThemeIcon`) are the fixed Malva icon theme's full-colour icons. All 20 screenshots were rendered again (Slint 1.18.1) and replaced: the app icons in the grid and the search results are the fixed theme's drawings. The return arrow in the footer and on the selected row is the kit's `arrow-return` glyph now (it was drawn here). The glyph set and where each glyph comes from is `vendor/Malva-ui-toolkit/icons/ICONS.md`.
