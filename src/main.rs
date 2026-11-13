//! Malva Launcher: the Malva OS app menu, written in Rust with Slint.
//!
//! * `ui/launcher.slint`  draws the search field, the app grid and the result list.
//! * `desktop.rs`         reads `.desktop` files.
//! * `search.rs`          fuzzy matching and ranking.
//! * `calc.rs`            the calculator for the search box.
//! * `icons.rs`           finds icon files.
//! * `actions.rs`         starts apps, opens URLs, copies to the clipboard.

mod actions;
mod calc;
mod desktop;
mod history;
mod icons;
mod search;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Model, ModelRc, VecModel};

slint::include_modules!();

const HELP: &str = "\
Malva Launcher

Usage: malva-launcher [options]

Run it again while it is open to close it, so one key binding opens and closes the menu.

Options:
  --query TEXT   start with TEXT in the search field
  --light        use the light theme
  --dark         use the dark theme
  -h, --help     show this help

Type to search apps. A sum such as 24*3+8 shows the answer, \">\" runs a shell command,
and anything else can be searched on the web (set MALVA_SEARCH_URL to change the engine).
";

const HEADER_H: f32 = 30.0;
const ROW_H: f32 = 56.0;
const ROW_TOP: f32 = 6.0;
const MAX_APP_RESULTS: usize = 12;
/// Icons for the first screen of the grid are loaded before the window opens; the rest follow.
const FIRST_SCREEN_ICONS: usize = 24;

struct Args {
    light: bool,
    query: String,
}

fn parse_args() -> Args {
    let mut args = Args {
        light: false,
        query: String::new(),
    };
    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--light" => args.light = true,
            "--dark" => args.light = false,
            "--query" => match iter.next() {
                Some(query) => args.query = query,
                None => eprintln!("malva-launcher: --query needs some text"),
            },
            "-h" | "--help" => {
                print!("{HELP}");
                std::process::exit(0);
            }
            other => eprintln!("malva-launcher: ignoring unknown option {other}"),
        }
    }
    args
}

/// What pressing Enter on a row does.
#[derive(Clone, Debug)]
enum Action {
    None,
    Launch(usize),
    Copy(String),
    Run(String),
    Web(String),
}

fn tint_for(name: &str) -> i32 {
    let hash = name.bytes().fold(5381_u32, |hash, byte| {
        hash.wrapping_mul(33).wrapping_add(u32::from(byte))
    });
    (hash % 6) as i32
}

fn initial_of(name: &str) -> String {
    name.chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default()
}

fn no_icon() -> (slint::Image, bool) {
    (slint::Image::default(), false)
}

/// Collects result rows, laying them out one under the other.
struct Builder {
    rows: Vec<Row>,
    actions: Vec<Action>,
    y: f32,
}

impl Builder {
    fn new() -> Builder {
        Builder {
            rows: Vec::new(),
            actions: Vec::new(),
            y: ROW_TOP,
        }
    }

    fn header(&mut self, title: &str) {
        self.rows.push(Row {
            kind: 0,
            title: title.into(),
            subtitle: "".into(),
            hint: "".into(),
            icon: slint::Image::default(),
            has_icon: false,
            initial: "".into(),
            tint: 0,
            y: self.y,
            h: HEADER_H,
        });
        self.actions.push(Action::None);
        self.y += HEADER_H;
    }

    #[allow(clippy::too_many_arguments)]
    fn item(
        &mut self,
        kind: i32,
        title: &str,
        subtitle: &str,
        hint: &str,
        icon: (slint::Image, bool),
        initial: &str,
        tint: i32,
        action: Action,
    ) {
        self.rows.push(Row {
            kind,
            title: title.into(),
            subtitle: subtitle.into(),
            hint: hint.into(),
            icon: icon.0,
            has_icon: icon.1,
            initial: initial.into(),
            tint,
            y: self.y,
            h: ROW_H,
        });
        self.actions.push(action);
        self.y += ROW_H;
    }
}

struct Launcher {
    /// Sorted by name; the grid shows them in this order.
    apps: Vec<desktop::App>,
    history: HashMap<String, u32>,
    finder: icons::IconFinder,
    icon_cache: HashMap<String, (slint::Image, bool)>,
    rows: Rc<VecModel<Row>>,
    grid: Rc<VecModel<GridApp>>,
    /// One entry per row in `rows`.
    actions: Vec<Action>,
    icons_loaded: usize,
}

impl Launcher {
    fn icon(&mut self, name: &str) -> (slint::Image, bool) {
        if name.is_empty() {
            return no_icon();
        }
        if let Some(hit) = self.icon_cache.get(name) {
            return hit.clone();
        }
        let loaded = match self.finder.find(name) {
            Some(path) => match slint::Image::load_from_path(&path) {
                Ok(image) => (image, true),
                Err(_) => no_icon(),
            },
            None => no_icon(),
        };
        self.icon_cache.insert(name.to_string(), loaded.clone());
        loaded
    }

    /// Loads the icons of the next `count` apps into the grid.
    fn load_icons(&mut self, count: usize) {
        for _ in 0..count {
            if self.icons_loaded >= self.apps.len() {
                return;
            }
            let index = self.icons_loaded;
            self.icons_loaded += 1;
            let icon_name = self.apps[index].icon.clone();
            let (image, found) = self.icon(&icon_name);
            if found {
                if let Some(mut app) = self.grid.row_data(index) {
                    app.icon = image;
                    app.has_icon = true;
                    self.grid.set_row_data(index, app);
                }
            }
        }
    }

    /// Fills `rows` for `query`. Returns the row to select and how many results there are.
    fn search(&mut self, query: &str) -> (i32, usize) {
        let query = query.trim();
        let mut builder = Builder::new();

        if let Some(command) = query.strip_prefix('>') {
            let command = command.trim();
            if command.is_empty() {
                builder.item(3, "Type a command to run", "Run in a shell", "Run", no_icon(), "", 0, Action::None);
            } else {
                builder.item(
                    3,
                    &format!("Run \u{201c}{command}\u{201d}"),
                    "Run in a shell",
                    "Run",
                    no_icon(),
                    "",
                    0,
                    Action::Run(command.to_string()),
                );
            }
        } else {
            if let Some(value) = calc::evaluate(query) {
                let result = calc::format(value);
                builder.header("Calculator");
                builder.item(
                    2,
                    &result,
                    &format!("{query} ="),
                    "Copy",
                    no_icon(),
                    "",
                    0,
                    Action::Copy(result.clone()),
                );
            }

            let matches = search::rank(&self.apps, query, &self.history);
            if !matches.is_empty() {
                builder.header("Applications");
                for &index in matches.iter().take(MAX_APP_RESULTS) {
                    let app = self.apps[index].clone();
                    let icon = self.icon(&app.icon);
                    let subtitle = if app.generic_name.is_empty() {
                        app.comment.clone()
                    } else {
                        app.generic_name.clone()
                    };
                    builder.item(
                        1,
                        &app.name,
                        &subtitle,
                        "Open",
                        icon,
                        &initial_of(&app.name),
                        tint_for(&app.name),
                        Action::Launch(index),
                    );
                }
            }

            builder.header("Web");
            builder.item(
                4,
                &format!("Search the web for \u{201c}{query}\u{201d}"),
                "",
                "Search",
                no_icon(),
                "",
                0,
                Action::Web(query.to_string()),
            );
        }

        let selected = builder
            .rows
            .iter()
            .position(|row| row.kind != 0)
            .unwrap_or(0) as i32;
        let results = builder.rows.iter().filter(|row| row.kind != 0).count();
        self.rows.set_vec(builder.rows);
        self.actions = builder.actions;
        (selected, results)
    }

    fn on_query_changed(&mut self, ui: &LauncherWindow, query: &str) {
        if query.is_empty() {
            ui.set_selected(0);
            ui.set_summary(format!("{} apps", self.apps.len()).into());
            return;
        }
        if query.trim().is_empty() {
            // Leading spaces do nothing; go back to the grid.
            ui.set_query("".into());
            self.on_query_changed(ui, "");
            return;
        }
        let (selected, results) = self.search(query);
        ui.set_selected(selected);
        let plural = if results == 1 { "" } else { "s" };
        ui.set_summary(format!("{results} result{plural}").into());
    }

    fn navigate(&self, ui: &LauncherWindow, dx: i32, dy: i32) {
        let selected = ui.get_selected();
        if ui.get_query().is_empty() {
            let count = self.grid.row_count() as i32;
            if count == 0 {
                return;
            }
            let step = dx + dy * ui.get_columns();
            ui.set_selected((selected + step).clamp(0, count - 1));
            return;
        }

        if dy == 0 {
            return;
        }
        let last = self.actions.len() as i32;
        let mut index = selected;
        loop {
            index += dy;
            if index < 0 || index >= last {
                return;
            }
            let selectable = self
                .rows
                .row_data(index as usize)
                .map(|row| row.kind != 0)
                .unwrap_or(false);
            if selectable {
                ui.set_selected(index);
                return;
            }
        }
    }

    /// Enter was pressed, or a row was clicked: do what the selected row says, then close.
    fn activate(&mut self, ui: &LauncherWindow) {
        let selected = ui.get_selected();
        if selected < 0 {
            return;
        }
        let selected = selected as usize;
        let action = if ui.get_query().is_empty() {
            if selected < self.apps.len() {
                Action::Launch(selected)
            } else {
                Action::None
            }
        } else {
            self.actions.get(selected).cloned().unwrap_or(Action::None)
        };

        match action {
            Action::None => return,
            Action::Launch(index) => {
                history::record(&mut self.history, &self.apps[index].id);
                actions::spawn_shell(&self.apps[index].command_line());
            }
            Action::Copy(text) => {
                actions::copy_to_clipboard(&text);
            }
            Action::Run(command) => actions::spawn_shell(&command),
            Action::Web(query) => actions::open_url(&actions::web_search_url(&query)),
        }
        let _ = slint::quit_event_loop();
    }
}

fn pid_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    dir.join("malva-launcher.pid")
}

/// If another launcher is open, closes it and returns `true`, so the same key binding toggles.
fn close_running_instance() -> bool {
    let path = pid_path();
    let pid = match std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| text.trim().parse::<u32>().ok())
    {
        Some(pid) => pid,
        None => return false,
    };
    let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
    if name.trim() != "malva-launcher" {
        return false;
    }
    let _ = Command::new("kill").arg(pid.to_string()).status();
    let _ = std::fs::remove_file(&path);
    true
}

/// Removes the pid file when the launcher exits.
struct PidFile(PathBuf);

impl PidFile {
    fn create() -> PidFile {
        let path = pid_path();
        let _ = std::fs::write(&path, std::process::id().to_string());
        PidFile(path)
    }
}

impl Drop for PidFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Screen size in pixels from `xrandr`. Only used on X11, where a client can place its own
/// window; on Wayland the compositor decides (see packaging/hyprland.conf).
fn x11_screen_size() -> Option<(i32, i32)> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_none() {
        return None;
    }
    let output = Command::new("xrandr").arg("--current").output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    // "Screen 0: minimum 320 x 200, current 1920 x 1080, maximum 16384 x 16384"
    let rest = text.split("current ").nth(1)?;
    let mut numbers = rest
        .split(|c: char| c == 'x' || c == ',')
        .map(|part| part.trim());
    let width = numbers.next()?.parse::<i32>().ok()?;
    let height = numbers.next()?.parse::<i32>().ok()?;
    Some((width, height))
}

fn main() -> Result<(), slint::PlatformError> {
    let args = parse_args();
    if close_running_instance() {
        return Ok(());
    }
    let _pid_file = PidFile::create();

    let apps = desktop::scan();
    let ui = LauncherWindow::new()?;
    ui.global::<Theme>().set_dark(!args.light);

    let grid_apps: Vec<GridApp> = apps
        .iter()
        .map(|app| GridApp {
            name: app.name.as_str().into(),
            icon: slint::Image::default(),
            has_icon: false,
            initial: initial_of(&app.name).as_str().into(),
            tint: tint_for(&app.name),
        })
        .collect();
    let grid = Rc::new(VecModel::from(grid_apps));
    let rows = Rc::new(VecModel::from(Vec::<Row>::new()));
    ui.set_grid(ModelRc::from(grid.clone()));
    ui.set_rows(ModelRc::from(rows.clone()));

    let launcher = Rc::new(RefCell::new(Launcher {
        apps,
        history: history::load(),
        finder: icons::IconFinder::new(),
        icon_cache: HashMap::new(),
        rows,
        grid,
        actions: Vec::new(),
        icons_loaded: 0,
    }));
    launcher.borrow_mut().load_icons(FIRST_SCREEN_ICONS);
    ui.set_query(args.query.as_str().into());
    launcher.borrow_mut().on_query_changed(&ui, &args.query);

    ui.on_query_changed({
        let launcher = launcher.clone();
        let weak = ui.as_weak();
        move |query| {
            if let Some(ui) = weak.upgrade() {
                launcher.borrow_mut().on_query_changed(&ui, query.as_str());
            }
        }
    });

    ui.on_navigate({
        let launcher = launcher.clone();
        let weak = ui.as_weak();
        move |dx, dy| {
            if let Some(ui) = weak.upgrade() {
                launcher.borrow().navigate(&ui, dx, dy);
            }
        }
    });

    ui.on_activate({
        let launcher = launcher.clone();
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                launcher.borrow_mut().activate(&ui);
            }
        }
    });

    // Esc clears the search first, and closes the menu when it is already empty.
    ui.on_dismiss({
        let launcher = launcher.clone();
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                if ui.get_query().is_empty() {
                    let _ = slint::quit_event_loop();
                } else {
                    ui.set_query("".into());
                    launcher.borrow_mut().on_query_changed(&ui, "");
                }
            }
        }
    });

    // Load the remaining grid icons in small batches so the window opens straight away.
    let loader = slint::Timer::default();
    loader.start(slint::TimerMode::Repeated, Duration::from_millis(30), {
        let launcher = launcher.clone();
        move || launcher.borrow_mut().load_icons(4)
    });

    // On X11, sit in the upper part of the screen, centred.
    if let Some((screen_width, screen_height)) = x11_screen_size() {
        let weak = ui.as_weak();
        slint::Timer::single_shot(Duration::from_millis(250), move || {
            if let Some(ui) = weak.upgrade() {
                let size = ui.window().size();
                ui.window().set_position(slint::PhysicalPosition::new(
                    (screen_width - size.width as i32) / 2,
                    screen_height / 10,
                ));
            }
        });
    }

    ui.run()
}
