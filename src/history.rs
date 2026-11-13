//! Remembers how often each app was launched, so favourites rank higher.

use std::collections::HashMap;
use std::path::PathBuf;

/// `$XDG_DATA_HOME/malva/launcher-history`, or `~/.local/share/malva/launcher-history`.
fn history_path() -> Option<PathBuf> {
    let base = match std::env::var_os("XDG_DATA_HOME") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => PathBuf::from(std::env::var_os("HOME")?)
            .join(".local")
            .join("share"),
    };
    Some(base.join("malva").join("launcher-history"))
}

pub fn load() -> HashMap<String, u32> {
    let mut counts = HashMap::new();
    if let Some(path) = history_path() {
        if let Ok(text) = std::fs::read_to_string(path) {
            for line in text.lines() {
                if let Some((id, count)) = line.rsplit_once('\t') {
                    if let Ok(count) = count.trim().parse::<u32>() {
                        counts.insert(id.to_string(), count);
                    }
                }
            }
        }
    }
    counts
}

/// Counts one more launch of `id` and saves the file.
pub fn record(counts: &mut HashMap<String, u32>, id: &str) {
    *counts.entry(id.to_string()).or_insert(0) += 1;
    save(counts);
}

fn save(counts: &HashMap<String, u32>) {
    let path = match history_path() {
        Some(path) => path,
        None => return,
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut lines: Vec<String> = counts
        .iter()
        .map(|(id, count)| format!("{id}\t{count}"))
        .collect();
    lines.sort();
    let _ = std::fs::write(path, lines.join("\n") + "\n");
}
