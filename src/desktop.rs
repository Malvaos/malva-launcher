//! Reading freedesktop `.desktop` files into a list of launchable apps.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    /// File name without `.desktop` (nested folders joined with `-`). Used to remember launches.
    pub id: String,
    pub name: String,
    pub generic_name: String,
    pub comment: String,
    pub keywords: Vec<String>,
    /// The raw `Exec=` value, still containing field codes such as `%U`.
    pub exec: String,
    pub icon: String,
    pub terminal: bool,
}

impl App {
    /// The shell command that starts this app.
    pub fn command_line(&self) -> String {
        let command = strip_field_codes(&self.exec, &self.name, &self.icon);
        if self.terminal {
            wrap_in_terminal(&command)
        } else {
            command
        }
    }
}

/// `true` when `program` is an existing path, or a file somewhere on `$PATH`.
pub fn program_exists(program: &str) -> bool {
    if program.contains('/') {
        return Path::new(program).exists();
    }
    match std::env::var_os("PATH") {
        Some(paths) => std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()),
        None => false,
    }
}

fn split_list(value: &str) -> Vec<String> {
    value
        .split(';')
        .map(|item| item.trim())
        .filter(|item| !item.is_empty())
        .map(|item| item.to_string())
        .collect()
}

/// Parses the text of a `.desktop` file. Returns `None` for entries that should not be listed.
/// `desktops` is the lower-case content of `$XDG_CURRENT_DESKTOP`.
pub fn parse(id: &str, text: &str, desktops: &[String]) -> Option<App> {
    let mut in_entry = false;
    let mut kind = String::new();
    let mut name = String::new();
    let mut generic_name = String::new();
    let mut comment = String::new();
    let mut exec = String::new();
    let mut icon = String::new();
    let mut try_exec = String::new();
    let mut keywords = Vec::new();
    let mut only_show_in = Vec::new();
    let mut not_show_in = Vec::new();
    let mut hidden = false;
    let mut terminal = false;

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let (key, value) = match line.split_once('=') {
            Some((key, value)) => (key.trim(), value.trim()),
            None => continue,
        };
        let is_true = value.eq_ignore_ascii_case("true");
        match key {
            "Type" => kind = value.to_string(),
            "Name" => name = value.to_string(),
            "GenericName" => generic_name = value.to_string(),
            "Comment" => comment = value.to_string(),
            "Exec" => exec = value.to_string(),
            "Icon" => icon = value.to_string(),
            "TryExec" => try_exec = value.to_string(),
            "NoDisplay" | "Hidden" => hidden = hidden || is_true,
            "Terminal" => terminal = is_true,
            "Keywords" => keywords = split_list(value),
            "OnlyShowIn" => only_show_in = split_list(value),
            "NotShowIn" => not_show_in = split_list(value),
            _ => {}
        }
    }

    if kind != "Application" || hidden || name.is_empty() || exec.is_empty() {
        return None;
    }
    let matches_desktop = |list: &Vec<String>| {
        list.iter()
            .any(|entry| desktops.contains(&entry.to_lowercase()))
    };
    if !only_show_in.is_empty() && !matches_desktop(&only_show_in) {
        return None;
    }
    if matches_desktop(&not_show_in) {
        return None;
    }
    if !try_exec.is_empty() && !program_exists(&try_exec) {
        return None;
    }

    Some(App {
        id: id.to_string(),
        name,
        generic_name,
        comment,
        keywords,
        exec,
        icon,
        terminal,
    })
}

fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Removes the `%f`, `%U`, ... placeholders from an `Exec=` value. We never pass files or URLs.
fn strip_field_codes(exec: &str, name: &str, icon: &str) -> String {
    let mut out = String::new();
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('%') => out.push('%'),
            Some('i') => {
                if !icon.is_empty() {
                    out.push_str("--icon ");
                    out.push_str(&shell_quote(icon));
                }
            }
            Some('c') => out.push_str(&shell_quote(name)),
            _ => {}
        }
    }
    out.trim().to_string()
}

/// Wraps a command so that it runs inside a terminal emulator.
fn wrap_in_terminal(command: &str) -> String {
    let quoted = shell_quote(command);
    if let Ok(terminal) = std::env::var("TERMINAL") {
        if !terminal.trim().is_empty() {
            return format!("{terminal} -e sh -c {quoted}");
        }
    }
    let known = [
        ("kitty", "-e"),
        ("alacritty", "-e"),
        ("foot", "-e"),
        ("wezterm", "start --"),
        ("gnome-terminal", "--"),
        ("konsole", "-e"),
        ("xfce4-terminal", "-x"),
        ("xterm", "-e"),
    ];
    for (program, flag) in known {
        if program_exists(program) {
            return format!("{program} {flag} sh -c {quoted}");
        }
    }
    format!("xterm -e sh -c {quoted}")
}

fn current_desktops() -> Vec<String> {
    std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .split(':')
        .filter(|name| !name.is_empty())
        .map(|name| name.to_lowercase())
        .collect()
}

fn application_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    match std::env::var_os("XDG_DATA_HOME") {
        Some(dir) if !dir.is_empty() => dirs.push(PathBuf::from(dir).join("applications")),
        _ => {
            if let Some(home) = std::env::var_os("HOME") {
                dirs.push(PathBuf::from(home).join(".local/share/applications"));
            }
        }
    }
    let data_dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    let data_dirs = if data_dirs.is_empty() {
        "/usr/local/share:/usr/share".to_string()
    } else {
        data_dirs
    };
    for dir in data_dirs.split(':').filter(|dir| !dir.is_empty()) {
        dirs.push(PathBuf::from(dir).join("applications"));
    }
    dirs
}

/// Every app from the XDG application directories, sorted by name.
/// When two directories hold the same id, the earlier one (the user's own) wins.
pub fn scan() -> Vec<App> {
    let desktops = current_desktops();
    let mut seen: HashSet<String> = HashSet::new();
    let mut apps: Vec<App> = Vec::new();
    for dir in application_dirs() {
        collect(&dir, &dir, &desktops, &mut seen, &mut apps);
    }
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps
}

fn collect(
    root: &Path,
    dir: &Path,
    desktops: &[String],
    seen: &mut HashSet<String>,
    apps: &mut Vec<App>,
) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(root, &path, desktops, seen, apps);
            continue;
        }
        if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
            continue;
        }
        let relative = match path.strip_prefix(root) {
            Ok(relative) => relative,
            Err(_) => continue,
        };
        let id = relative
            .with_extension("")
            .to_string_lossy()
            .replace('/', "-");
        if !seen.insert(id.clone()) {
            continue;
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) => continue,
        };
        if let Some(app) = parse(&id, &text, desktops) {
            apps.push(app);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILES: &str = "[Desktop Entry]\nType=Application\nName=Files\nGenericName=File Manager\nComment=Browse files\nExec=nautilus --new-window %U\nIcon=org.gnome.Nautilus\nKeywords=folder;manager;explore;\n\n[Desktop Action new-window]\nName=New Window\nExec=nautilus --new-window\n";

    #[test]
    fn parses_a_normal_entry() {
        let app = parse("org.gnome.Nautilus", FILES, &[]).expect("should be listed");
        assert_eq!(app.id, "org.gnome.Nautilus");
        assert_eq!(app.name, "Files");
        assert_eq!(app.generic_name, "File Manager");
        assert_eq!(app.exec, "nautilus --new-window %U");
        assert_eq!(app.keywords, vec!["folder", "manager", "explore"]);
    }

    #[test]
    fn hides_entries_that_should_not_be_listed() {
        let hidden = "[Desktop Entry]\nType=Application\nName=X\nExec=x\nNoDisplay=true\n";
        assert!(parse("x", hidden, &[]).is_none());

        let link = "[Desktop Entry]\nType=Link\nName=X\nURL=http://x\n";
        assert!(parse("x", link, &[]).is_none());

        let gnome_only = "[Desktop Entry]\nType=Application\nName=X\nExec=x\nOnlyShowIn=GNOME;\n";
        assert!(parse("x", gnome_only, &["hyprland".to_string()]).is_none());
        assert!(parse("x", gnome_only, &["gnome".to_string()]).is_some());
    }

    #[test]
    fn removes_field_codes() {
        assert_eq!(
            strip_field_codes("nautilus --new-window %U", "Files", ""),
            "nautilus --new-window"
        );
        assert_eq!(strip_field_codes("app --x 100%%", "App", ""), "app --x 100%");
        assert_eq!(
            strip_field_codes("app %i", "App", "foo"),
            "app --icon 'foo'"
        );
    }

    #[test]
    fn quotes_for_the_shell() {
        assert_eq!(shell_quote("plain"), "'plain'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
    }
}
