//! Finds an icon file for the `Icon=` value of a `.desktop` file.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct IconFinder {
    /// Folders that hold app icons, best match first: the `hicolor` theme before the others,
    /// and within a theme scalable icons, then sizes just above 64 px, then smaller ones.
    dirs: Vec<PathBuf>,
    pixmaps: Vec<PathBuf>,
    cache: RefCell<HashMap<String, Option<PathBuf>>>,
}

/// Ranks a size folder such as `64x64`, `128` or `scalable`. Lower is better.
fn size_rank(name: &str) -> Option<u32> {
    if name == "scalable" {
        return Some(0);
    }
    if name.contains('@') {
        return None;
    }
    let digits: String = name.chars().take_while(|c| c.is_ascii_digit()).collect();
    let size: u32 = digits.parse().ok()?;
    Some(if size >= 64 { size } else { 100_000 - size })
}

impl IconFinder {
    pub fn new() -> IconFinder {
        let mut bases: Vec<PathBuf> = Vec::new();
        if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
            if !dir.is_empty() {
                bases.push(PathBuf::from(dir).join("icons"));
            }
        }
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            bases.push(home.join(".local/share/icons"));
            bases.push(home.join(".icons"));
        }
        let data_dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
        let data_dirs = if data_dirs.is_empty() {
            "/usr/local/share:/usr/share".to_string()
        } else {
            data_dirs
        };
        for dir in data_dirs.split(':').filter(|dir| !dir.is_empty()) {
            bases.push(PathBuf::from(dir).join("icons"));
        }

        let mut themes: Vec<PathBuf> = Vec::new();
        for base in &bases {
            if let Ok(entries) = std::fs::read_dir(base) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        themes.push(path);
                    }
                }
            }
        }
        themes.sort_by_key(|path| {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            (name != "hicolor", name)
        });

        let mut dirs: Vec<PathBuf> = Vec::new();
        for theme in &themes {
            let mut found: Vec<(u32, PathBuf)> = Vec::new();

            // <theme>/<size>/apps/
            if let Ok(entries) = std::fs::read_dir(theme) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if let Some(rank) = size_rank(&name) {
                        let apps = entry.path().join("apps");
                        if apps.is_dir() {
                            found.push((rank, apps));
                        }
                    }
                }
            }
            // <theme>/apps/<size>/, used by some themes
            if let Ok(entries) = std::fs::read_dir(theme.join("apps")) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if let Some(rank) = size_rank(&name) {
                        let dir = entry.path();
                        if dir.is_dir() {
                            found.push((rank, dir));
                        }
                    }
                }
            }

            found.sort_by_key(|(rank, _)| *rank);
            dirs.extend(found.into_iter().map(|(_, dir)| dir));
        }

        IconFinder {
            dirs,
            pixmaps: vec![PathBuf::from("/usr/share/pixmaps")],
            cache: RefCell::new(HashMap::new()),
        }
    }

    /// The icon file for `name`, which is either an absolute path or a theme icon name.
    pub fn find(&self, name: &str) -> Option<PathBuf> {
        if name.is_empty() {
            return None;
        }
        if let Some(hit) = self.cache.borrow().get(name) {
            return hit.clone();
        }
        let found = self.search(name);
        self.cache
            .borrow_mut()
            .insert(name.to_string(), found.clone());
        found
    }

    fn search(&self, name: &str) -> Option<PathBuf> {
        let direct = Path::new(name);
        if direct.is_absolute() {
            return if direct.exists() {
                Some(direct.to_path_buf())
            } else {
                None
            };
        }
        let stem = name
            .strip_suffix(".png")
            .or_else(|| name.strip_suffix(".svg"))
            .unwrap_or(name);
        for dir in self.dirs.iter().chain(self.pixmaps.iter()) {
            for extension in ["svg", "png"] {
                let candidate = dir.join(format!("{stem}.{extension}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_folders_are_ranked_for_a_64_pixel_display() {
        assert_eq!(size_rank("scalable"), Some(0));
        assert_eq!(size_rank("64x64"), Some(64));
        assert_eq!(size_rank("128"), Some(128));
        assert!(size_rank("48x48") > size_rank("512x512"));
        assert!(size_rank("48x48") < size_rank("32x32"));
        assert_eq!(size_rank("64x64@2x"), None);
        assert_eq!(size_rank("symbolic"), None);
    }
}
