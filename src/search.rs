//! Fuzzy matching and ranking of apps.

use std::collections::HashMap;

use crate::desktop::App;

/// How well `query` matches `text`: higher is better, `None` means no match.
/// Prefix matches beat word starts, which beat substrings, which beat scattered letters.
pub fn score(query: &str, text: &str) -> Option<i32> {
    let q: Vec<char> = query.chars().flat_map(|c| c.to_lowercase()).collect();
    let t: Vec<char> = text.chars().flat_map(|c| c.to_lowercase()).collect();
    if q.is_empty() {
        return Some(0);
    }
    if t.len() < q.len() {
        return None;
    }

    if t.starts_with(&q) {
        return Some(1000 - (t.len() - q.len()) as i32);
    }

    if let Some(pos) = t.windows(q.len()).position(|window| window == q.as_slice()) {
        let at_word_start = pos == 0 || !t[pos - 1].is_alphanumeric();
        let base = if at_word_start { 800 } else { 600 };
        return Some(base - pos as i32);
    }

    // Letters in order, but not next to each other: "ffx" finds "Firefox".
    let mut next = 0;
    let mut last: Option<usize> = None;
    let mut gaps = 0;
    for (i, &c) in t.iter().enumerate() {
        if next < q.len() && c == q[next] {
            if let Some(previous) = last {
                gaps += (i - previous - 1) as i32;
            }
            last = Some(i);
            next += 1;
        }
    }
    if next == q.len() {
        Some(300 - gaps.min(250))
    } else {
        None
    }
}

fn best_score(app: &App, query: &str) -> Option<i32> {
    let mut best: Option<i32> = None;
    let mut consider = |value: Option<i32>| {
        if let Some(value) = value {
            best = Some(best.map_or(value, |current| current.max(value)));
        }
    };
    consider(score(query, &app.name));
    consider(score(query, &app.generic_name).map(|s| s - 50));
    for keyword in &app.keywords {
        consider(score(query, keyword).map(|s| s - 150));
    }
    consider(score(query, &app.id).map(|s| s - 200));
    best
}

/// Indices of the apps that match `query`, best first. Apps you open often rank a little higher.
pub fn rank(apps: &[App], query: &str, history: &HashMap<String, u32>) -> Vec<usize> {
    let mut scored: Vec<(i32, usize)> = Vec::new();
    for (index, app) in apps.iter().enumerate() {
        if let Some(best) = best_score(app, query) {
            let used = history.get(&app.id).copied().unwrap_or(0).min(20) as i32;
            scored.push((best * 10 + used * 5, index));
        }
    }
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| apps[a.1].name.to_lowercase().cmp(&apps[b.1].name.to_lowercase()))
    });
    scored.into_iter().map(|(_, index)| index).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str) -> App {
        App {
            id: id.to_string(),
            name: name.to_string(),
            generic_name: String::new(),
            comment: String::new(),
            keywords: Vec::new(),
            exec: "x".to_string(),
            icon: String::new(),
            terminal: false,
        }
    }

    #[test]
    fn match_quality_is_ordered() {
        assert_eq!(score("fi", "Files"), Some(997));
        assert_eq!(score("fi", "Profile"), Some(597));
        assert_eq!(score("fls", "Files"), Some(298));
        assert_eq!(score("xyz", "Files"), None);
        assert!(score("ter", "Terminal") > score("ter", "Interpreter"));
        assert!(score("note", "Text Notes") > score("note", "Footnote"));
    }

    #[test]
    fn rank_puts_the_best_match_first_and_respects_history() {
        let apps = vec![app("profile", "Profile"), app("files", "Files"), app("firefox", "Firefox")];
        let mut history = HashMap::new();
        assert_eq!(rank(&apps, "fi", &history), vec![1, 2, 0]);

        history.insert("firefox".to_string(), 20);
        assert_eq!(rank(&apps, "fi", &history)[0], 2);
        assert!(rank(&apps, "zzz", &history).is_empty());
    }
}
