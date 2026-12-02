//! How Charlotte finds a provider: a JSON file in
//! `~/Library/Application Support/charlotte/providers/<name>.json`.
//!
//! The manifest only says where to connect and how to start the app. It is
//! not trusted: who may connect is decided by code signatures
//! ([`crate::Trust`]), never by anything in this file.

use crate::Row;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub protocol: u32,
    /// Lowercase letters, digits and '-': the file name and Charlotte's key.
    pub name: String,
    /// Shown in Charlotte ("lisette").
    pub title: String,
    /// What the rows are ("Passwords and codes").
    #[serde(default)]
    pub description: String,
    /// The app's bundle id. Charlotte starts it with `open -g -b` when the
    /// socket isn't there, and requires this identifier in its signature.
    pub bundle_id: String,
    /// The Unix socket the app listens on (an absolute path under 104 bytes).
    pub socket: PathBuf,
    /// Typed before the query to search this provider ("pw github"). The
    /// user may change it in Charlotte.
    pub keyword: String,
    /// The panel row that offers the keyword, when "Search <title>" doesn't
    /// fit ("Talk to 하루").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command_title: Option<String>,
    /// Rows Charlotte shows while the app isn't running, so typing the
    /// keyword doesn't start it; running one of them starts the app and
    /// sends it the row. They are on disk and read without the app: nothing
    /// private, nothing that depends on the app's state. A row with
    /// [`QUERY`] in it gets the typed text and appears only when there is
    /// some ("say:{query}"); the others are filtered by their titles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub static_rows: Vec<Row>,
}

/// Where the typed text goes in a static row (id, title or subtitle).
pub const QUERY: &str = "{query}";

/// The most static rows a manifest may have.
pub const MAX_STATIC_ROWS: usize = 30;

impl Row {
    /// Whether this static row takes the typed text.
    pub fn takes_query(&self) -> bool {
        [&self.id, &self.title, &self.subtitle].iter().any(|s| s.contains(QUERY))
    }

    /// This static row with the typed text filled in.
    pub fn with_query(&self, query: &str) -> Row {
        let fill = |s: &str| s.replace(QUERY, query);
        Row { id: fill(&self.id), title: fill(&self.title), subtitle: fill(&self.subtitle), ..self.clone() }
    }
}

/// Where manifests live (`$HOME` is honoured, for tests).
pub fn dir() -> PathBuf {
    home().join("Library/Application Support/charlotte/providers")
}

pub(crate) fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

/// A good default socket path for an app: in its own Application Support
/// folder.
pub fn default_socket(app_folder: &str) -> PathBuf {
    home().join("Library/Application Support").join(app_folder).join("charlotte.sock")
}

impl Manifest {
    pub fn new(name: &str, title: &str, bundle_id: &str, socket: PathBuf, keyword: &str) -> Manifest {
        Manifest {
            protocol: crate::VERSION,
            name: name.into(),
            title: title.into(),
            description: String::new(),
            bundle_id: bundle_id.into(),
            socket,
            keyword: keyword.into(),
            command_title: None,
            static_rows: Vec::new(),
        }
    }

    pub fn path(&self) -> PathBuf {
        dir().join(format!("{}.json", self.name))
    }

    /// What is wrong with it, if anything.
    pub fn problem(&self) -> Option<String> {
        if self.name.is_empty() || !self.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Some(format!("name {:?}: use lowercase letters, digits and '-'", self.name));
        }
        if self.bundle_id.is_empty() {
            return Some("bundle_id is empty".into());
        }
        if self.keyword.trim().is_empty() || self.keyword.contains(char::is_whitespace) {
            return Some(format!("keyword {:?}: one word", self.keyword));
        }
        // sockaddr_un's sun_path is 104 bytes with the terminating NUL.
        if self.socket.as_os_str().len() >= 104 {
            return Some(format!("socket path is {} bytes; it must be under 104", self.socket.as_os_str().len()));
        }
        if !self.socket.is_absolute() {
            return Some("socket path must be absolute".into());
        }
        if self.static_rows.len() > MAX_STATIC_ROWS {
            return Some(format!("{} static rows; at most {MAX_STATIC_ROWS}", self.static_rows.len()));
        }
        let mut ids = std::collections::HashSet::new();
        for row in &self.static_rows {
            if let Some(problem) = row.with_query("x").problem() {
                return Some(format!("static rows: {problem}"));
            }
            if !ids.insert(&row.id) {
                return Some(format!("static rows: row {:?} twice", row.id));
            }
        }
        None
    }

    /// Write it (atomically) so Charlotte finds the provider.
    pub fn install(&self) -> std::io::Result<()> {
        if let Some(problem) = self.problem() {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, problem));
        }
        let path = self.path();
        std::fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).unwrap())?;
        std::fs::rename(tmp, path)
    }

    /// Remove it (the user turned the integration off).
    pub fn uninstall(name: &str) -> std::io::Result<()> {
        match std::fs::remove_file(dir().join(format!("{name}.json"))) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    pub fn read(path: &Path) -> Result<Manifest, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let m: Manifest = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if let Some(p) = m.problem() {
            return Err(p);
        }
        Ok(m)
    }

    /// Every manifest in [`dir`], with the ones that don't read.
    pub fn all() -> Vec<Result<Manifest, (PathBuf, String)>> {
        let Ok(entries) = std::fs::read_dir(dir()) else { return vec![] };
        let mut paths: Vec<PathBuf> =
            entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
        paths.sort();
        paths.into_iter().map(|p| Manifest::read(&p).map_err(|e| (p, e))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Action;

    fn row(id: &str, title: &str, subtitle: &str) -> Row {
        let action = Action { id: "run".into(), title: "Run".into(), shortcut: None };
        Row { id: id.into(), title: title.into(), subtitle: subtitle.into(), icon: None, actions: vec![action] }
    }

    #[test]
    fn static_rows() {
        let say = row("say:{query}", "Say to Haru", "{query}");
        assert!(say.takes_query());
        assert!(!row("cmd:memory", "Memory…", "").takes_query());
        let filled = say.with_query("hi {there}");
        assert_eq!((filled.id.as_str(), filled.subtitle.as_str()), ("say:hi {there}", "hi {there}"));

        let mut m = Manifest::new("louise", "Haru", "dev.example", "/tmp/x.sock".into(), "haru");
        m.static_rows = vec![say.clone(), row("cmd:memory", "Memory…", "")];
        assert_eq!(m.problem(), None);
        // Old manifests (and readers) without the field are unaffected.
        let json = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<Manifest>(&json).unwrap(), m);
        m.static_rows.push(say);
        assert!(m.problem().unwrap().contains("twice"));
        m.static_rows = vec![row("{query}", "", "")];
        assert!(m.problem().unwrap().contains("no title"));
        let mut plain = Manifest::new("x", "X", "dev.example", "/tmp/x.sock".into(), "x");
        assert!(!serde_json::to_string(&plain).unwrap().contains("static_rows"));
        plain.static_rows = (0..=MAX_STATIC_ROWS).map(|i| row(&format!("r{i}"), "R", "")).collect();
        assert!(plain.problem().is_some());
    }
}
