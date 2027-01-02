//! The text of a motion (docs/format.md).

use std::fmt::Display;

use crate::quoted;

/// A name and the keys for it.
pub type Track = (String, Vec<String>);

pub fn key(ms: f64, name: &str, value: impl Display) -> String {
    format!(r#"{{"ms":{ms},"{name}":{value}}}"#)
}

/// `head`: the fields before `root`. A field without a track is left out.
pub fn motion(head: &str, root: &[String], fields: &[(&str, Vec<Track>)]) -> String {
    let mut lines = vec![head.to_string(), format!("\"root\":[{}]", root.join(","))];
    for (name, tracks) in fields {
        if tracks.is_empty() {
            continue;
        }
        let tracks: Vec<String> = (tracks.iter())
            .map(|(name, keys)| format!("{}:[{}]", quoted(name), keys.join(",")))
            .collect();
        lines.push(format!("\"{name}\":{{\n{}\n}}", tracks.join(",\n")));
    }
    format!("{{\"motion\":{{{}}}}}\n", lines.join(",\n"))
}

/// The keys without those that say the same as the one before and the one after.
pub fn shorter(keys: Vec<(f64, String)>, name: &str) -> Vec<String> {
    let same = |a: usize, b: usize| keys.get(b).is_none_or(|(_, value)| *value == keys[a].1);
    (keys.iter().enumerate())
        .filter(|&(i, _)| i == 0 || !same(i, i - 1) || !same(i, i + 1))
        .map(|(_, (ms, value))| key(*ms, name, value))
        .collect()
}
