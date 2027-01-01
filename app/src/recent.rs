//! The label files opened or saved lately, newest first.

use std::path::Path;

use nsh_core::prelude::*;

use crate::remembered;

pub const MAX_RECENT: usize = 8;
const KEY: &str = "recent";

/// Keeps `path` at the front of `paths`, without duplicates, up to `MAX_RECENT`.
pub fn push_path(paths: &mut Vec<String>, path: String) {
    paths.retain(|existing| existing != &path);
    paths.insert(0, path);
    paths.truncate(MAX_RECENT);
}

/// Turns a relative path into an absolute one so it stays valid from any folder.
pub fn full_path(path: &str) -> String {
    std::path::absolute(path)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_owned())
}

/// Splits a path into its file name and its folder.
pub fn split_path(path: &str) -> (&str, &str) {
    let file = Path::new(path);
    let name = file.file_name().and_then(|n| n.to_str()).unwrap_or(path);
    let folder = file.parent().and_then(|p| p.to_str()).unwrap_or("");
    (name, folder)
}

#[derive(Clone, Copy)]
pub struct Recent {
    pub paths: Signal<Vec<String>>,
}

impl Recent {
    pub fn new() -> Recent {
        Recent {
            paths: signal(load()),
        }
    }

    pub fn add(self, path: &str) {
        let full = full_path(path);
        let mut next = self.paths.get_untracked();
        push_path(&mut next, full);
        save(&next);
        self.paths.set(next);
    }

    pub fn remove(self, path: &str) {
        let full = full_path(path);
        let mut next = self.paths.get_untracked();
        let before = next.len();
        next.retain(|existing| existing != path && existing != &full);
        if next.len() != before {
            save(&next);
            self.paths.set(next);
        }
    }
}

impl Default for Recent {
    fn default() -> Self {
        Self::new()
    }
}

fn load() -> Vec<String> {
    let Some(saved) = remembered::get(KEY) else {
        return Vec::new();
    };
    let Ok(raw) = serde_json::from_str::<Vec<String>>(&saved) else {
        return Vec::new();
    };
    let mut paths = Vec::new();
    for path in raw {
        if !path.is_empty() && !paths.contains(&path) {
            paths.push(path);
        }
        if paths.len() == MAX_RECENT {
            break;
        }
    }
    paths
}

fn save(paths: &[String]) {
    if let Ok(json) = serde_json::to_string(paths) {
        remembered::set(KEY, &json);
    }
}
