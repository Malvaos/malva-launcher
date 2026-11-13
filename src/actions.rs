//! What the launcher does when you press Enter: run a command, open a URL, copy some text.

use std::io::Write;
use std::process::{Command, Stdio};

/// Runs `command` through the shell, detached from the launcher.
pub fn spawn_shell(command: &str) {
    if command.trim().is_empty() {
        return;
    }
    let spawned = Command::new("sh")
        .arg("-c")
        .arg(command)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match spawned {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(err) => eprintln!("malva-launcher: cannot run `{command}`: {err}"),
    }
}

pub fn open_url(url: &str) {
    let spawned = Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match spawned {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(err) => eprintln!("malva-launcher: cannot open {url}: {err}"),
    }
}

/// Copies `text` with `wl-copy`, `xclip` or `xsel`, whichever is installed.
pub fn copy_to_clipboard(text: &str) -> bool {
    let candidates: [(&str, &[&str]); 3] = [
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
    ];
    for (program, args) in candidates {
        let spawned = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        if let Ok(mut child) = spawned {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            // These tools keep running to serve the clipboard, so do not wait for them here.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            return true;
        }
    }
    false
}

/// `https://duckduckgo.com/?q=...`, or the template in `$MALVA_SEARCH_URL` (`%s` is the query).
pub fn web_search_url(query: &str) -> String {
    let template = std::env::var("MALVA_SEARCH_URL")
        .ok()
        .filter(|template| template.contains("%s"))
        .unwrap_or_else(|| "https://duckduckgo.com/?q=%s".to_string());
    template.replace("%s", &percent_encode(query))
}

pub fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_a_query_for_a_url() {
        assert_eq!(percent_encode("rust lang"), "rust%20lang");
        assert_eq!(percent_encode("a&b=c"), "a%26b%3Dc");
        assert_eq!(percent_encode("caf\u{e9}"), "caf%C3%A9");
        assert_eq!(percent_encode("safe-_.~09azAZ"), "safe-_.~09azAZ");
    }
}
