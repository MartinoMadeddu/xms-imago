//! GatherAssets: what a source says belongs to a shot, resolved to one file
//! per item. Pure functions, tested without the window; the operator cooks
//! from a snapshot of their result kept in the graph, never from the source.
//!
//! - **Sources** (`Source`): a **folder pattern**, a path with `{fields}`
//!   (`$JOB/shots/$SHOT/cache/{type}/{asset}/v{version}/{asset}.usd`): the
//!   files that match, their fields read from their names; or a **manifest**,
//!   a JSON or CSV file listing items with their fields and `path`.
//! - **Items** (`gather`): matches grouped by `group_by`'s fields (`asset`):
//!   one item per asset, its versions (by the `version` field) with a file
//!   each.
//! - **A snapshot per query** (`Snapshot`): the source's query with its
//!   variables put in (`query`), so another `$SHOT` has a snapshot of its own.
//! - **Refresh** compares a new gathering with the snapshot (`changes`): new
//!   items, gone ones, newer versions.
//! - **Resolved** (`resolve`): each item's file (its latest version, or the
//!   one pinned), its location (`/shot/{type}/{asset}` filled in), its status;
//!   overrides turn items off, pin versions and move them; items added by
//!   hand join them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where the list comes from.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Source {
    /// Files matching a path with `{fields}`; `$` variables put in first.
    Folder { pattern: String },
    /// A JSON or CSV file listing items, each with a `path`.
    Manifest { path: String },
}

impl Default for Source {
    fn default() -> Self {
        Source::Folder {
            pattern: "$JOB/shots/$SHOT/cache/{type}/{asset}/v{version}/{asset}.usd".into(),
        }
    }
}

/// One thing gathered: its fields (all but `version`), and its versions,
/// lowest first, each with its file. A source without versions gives one,
/// numbered 0.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Item {
    /// What makes it one thing: its `group_by` fields' values, joined by `/`.
    pub key: String,
    pub fields: BTreeMap<String, String>,
    pub versions: Vec<(u32, String)>,
}

impl Item {
    pub fn newest(&self) -> Option<u32> {
        self.versions.last().map(|(v, _)| *v)
    }
}

/// The items one query gave, kept with the graph.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    pub query: String,
    pub items: Vec<Item>,
}

/// An item changed by hand, by its key.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Override {
    pub key: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// A version kept, rather than the latest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<u32>,
    /// Another location than the pattern gives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

/// An item added by hand: a file and where it goes.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Added {
    pub file: String,
    pub location: String,
}

/// The query a source asks: its pattern or path, variables put in. A
/// snapshot is kept per query.
pub fn query(source: &Source) -> String {
    match source {
        Source::Folder { pattern } => crate::core::vars::expand(pattern.trim(), &[]),
        Source::Manifest { path } => crate::core::vars::expand(path.trim(), &[]),
    }
}

/// A file found: its fields (read from its path or the manifest) and where
/// it is.
#[derive(Clone, Debug, PartialEq)]
struct Found {
    fields: BTreeMap<String, String>,
    file: String,
}

/// Ask `source` (its query, `query`), and group what it finds into items by
/// `group_by` (comma-separated field names).
pub fn gather(source: &Source, group_by: &str) -> Result<Vec<Item>, String> {
    let q = query(source);
    let found = match source {
        Source::Folder { .. } => folder(&q)?,
        Source::Manifest { .. } => manifest(&q)?,
    };
    Ok(group(found, group_by))
}

// ---- Folder pattern ---------------------------------------------------------

/// A piece of one path part of a pattern.
#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Text(String),
    Field(String),
    Any,
}

/// A path part's pieces: `{name}` a field, `*` anything, the rest as it is.
fn tokens(part: &str) -> Vec<Tok> {
    let mut out = vec![];
    let mut text = String::new();
    let mut chars = part.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '*' {
            if !text.is_empty() {
                out.push(Tok::Text(std::mem::take(&mut text)));
            }
            out.push(Tok::Any);
        } else if c == '{' {
            let name: String = chars.by_ref().take_while(|c| *c != '}').collect();
            if !text.is_empty() {
                out.push(Tok::Text(std::mem::take(&mut text)));
            }
            out.push(Tok::Field(name));
        } else {
            text.push(c);
        }
    }
    if !text.is_empty() {
        out.push(Tok::Text(text));
    }
    out
}

/// `name` matched against `toks`: the fields read, kept consistent with those
/// read already (a field twice in a pattern is the same value). `{version}`
/// matches digits only.
fn matches(toks: &[Tok], name: &str, fields: &BTreeMap<String, String>) -> Option<BTreeMap<String, String>> {
    match toks.split_first() {
        None => name.is_empty().then(|| fields.clone()),
        Some((Tok::Text(t), rest)) => matches(rest, name.strip_prefix(t.as_str())?, fields),
        Some((Tok::Any, rest)) => (0..=name.len())
            .filter(|&k| name.is_char_boundary(k))
            .find_map(|k| matches(rest, &name[k..], fields)),
        Some((Tok::Field(f), rest)) => {
            if let Some(v) = fields.get(f) {
                return matches(rest, name.strip_prefix(v.as_str())?, fields);
            }
            (1..=name.len()).filter(|&k| name.is_char_boundary(k)).find_map(|k| {
                let v = &name[..k];
                if f == "version" && !v.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let mut with = fields.clone();
                with.insert(f.clone(), v.to_string());
                matches(rest, &name[k..], &with)
            })
        }
    }
}

/// The files `pattern` matches, walking only the folders its parts can match.
fn folder(pattern: &str) -> Result<Vec<Found>, String> {
    if pattern.is_empty() {
        return Err("No pattern".into());
    }
    let parts: Vec<&str> = pattern.split('/').collect();
    // The folder before the first part with a field or `*`
    let first = parts
        .iter()
        .position(|p| p.contains('{') || p.contains('*'))
        .ok_or("The pattern has no {field} or *: it names one file (use + Add Item)")?;
    let mut base = PathBuf::from(parts[..first].join("/"));
    if base.as_os_str().is_empty() {
        base = PathBuf::from(if pattern.starts_with('/') { "/" } else { "." });
    }
    if !base.is_dir() {
        return Err(format!("{} not found", base.display()));
    }
    let mut out = vec![];
    walk(&base, &parts[first..], BTreeMap::new(), &mut out);
    out.sort_by(|a, b| a.file.cmp(&b.file));
    Ok(out)
}

fn walk(dir: &Path, parts: &[&str], fields: BTreeMap<String, String>, out: &mut Vec<Found>) {
    let Some((part, rest)) = parts.split_first() else {
        return;
    };
    let toks = tokens(part);
    let literal = toks.iter().all(|t| matches!(t, Tok::Text(_)));
    let mut step = |path: PathBuf, fields: BTreeMap<String, String>| {
        if rest.is_empty() {
            if path.is_file() {
                out.push(Found {
                    fields,
                    file: path.to_string_lossy().into_owned(),
                });
            }
        } else if path.is_dir() {
            walk(&path, rest, fields, out);
        }
    };
    if literal {
        step(dir.join(part), fields);
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    for name in names {
        if name.starts_with('.') {
            continue;
        }
        if let Some(f) = matches(&toks, &name, &fields) {
            step(dir.join(&name), f);
        }
    }
}

// ---- Manifest ---------------------------------------------------------------

/// A manifest's items: JSON (a list of objects, or `{"items": [...]}`) or CSV
/// (a header row). Each needs a `path`; a relative one is from the
/// manifest's folder.
fn manifest(path: &str) -> Result<Vec<Found>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let rows: Vec<BTreeMap<String, String>> = if path.to_ascii_lowercase().ends_with(".csv") {
        csv(&text)
    } else {
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
        let list = v.get("items").unwrap_or(&v).as_array().ok_or("Not a list of items")?;
        list.iter()
            .filter_map(|o| o.as_object())
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| {
                        let s = match v {
                            serde_json::Value::String(s) => s.clone(),
                            serde_json::Value::Number(n) => n.to_string(),
                            serde_json::Value::Bool(b) => b.to_string(),
                            _ => return None,
                        };
                        Some((k.clone(), s))
                    })
                    .collect()
            })
            .collect()
    };
    let dir = Path::new(path).parent().unwrap_or(Path::new("."));
    Ok(rows
        .into_iter()
        .filter_map(|mut fields| {
            let p = fields.remove("path")?;
            let p = crate::core::vars::expand(&p, &[]);
            let file = if Path::new(&p).is_absolute() {
                PathBuf::from(p)
            } else {
                dir.join(p)
            };
            Some(Found {
                fields,
                file: file.to_string_lossy().into_owned(),
            })
        })
        .collect())
}

/// CSV rows by the header's names (no quoted commas).
fn csv(text: &str) -> Vec<BTreeMap<String, String>> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let Some(head) = lines.next() else { return vec![] };
    let names: Vec<String> = head.split(',').map(|s| s.trim().to_string()).collect();
    lines
        .map(|l| {
            names
                .iter()
                .cloned()
                .zip(l.split(',').map(|s| s.trim().trim_matches('"').to_string()))
                .collect()
        })
        .collect()
}

// ---- Items ------------------------------------------------------------------

/// Matches grouped into items by `group_by`'s fields; their `version` field
/// numbers their versions. A name and a path field for each item: `name`
/// the asset (else the file's stem), `path` the newest file.
fn group(found: Vec<Found>, group_by: &str) -> Vec<Item> {
    let by: Vec<&str> = group_by.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
    let mut items: Vec<Item> = vec![];
    for f in found {
        let version: u32 = f.fields.get("version").and_then(|v| v.parse().ok()).unwrap_or(0);
        let key = {
            let vals: Vec<&str> = by.iter().filter_map(|k| f.fields.get(*k).map(String::as_str)).collect();
            if vals.is_empty() {
                f.file.clone()
            } else {
                vals.join("/")
            }
        };
        let mut fields = f.fields.clone();
        fields.remove("version");
        match items.iter_mut().find(|i| i.key == key) {
            Some(i) => {
                if !i.versions.iter().any(|(v, _)| *v == version) {
                    i.versions.push((version, f.file));
                }
            }
            None => items.push(Item {
                key,
                fields,
                versions: vec![(version, f.file)],
            }),
        }
    }
    for i in &mut items {
        i.versions.sort_by_key(|(v, _)| *v);
        let newest = i.versions.last().map(|(_, f)| f.clone()).unwrap_or_default();
        if !i.fields.contains_key("name") {
            let name = i.fields.get("asset").cloned().unwrap_or_else(|| {
                Path::new(&newest)
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default()
            });
            i.fields.insert("name".into(), name);
        }
    }
    items.sort_by(|a, b| a.key.cmp(&b.key));
    items
}

/// What a refresh would change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    pub new: Vec<String>,
    pub gone: Vec<String>,
    /// (key, newest before, newest now).
    pub newer: Vec<(String, u32, u32)>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.new.is_empty() && self.gone.is_empty() && self.newer.is_empty()
    }

    /// "2 newer versions (hero, boat), 1 new item (cam), 1 gone (rock)".
    pub fn summary(&self) -> String {
        let part = |n: usize, one: &str, many: &str, names: Vec<&str>| {
            (n > 0).then(|| format!("{n} {} ({})", if n == 1 { one } else { many }, names.join(", ")))
        };
        let parts: Vec<String> = [
            part(
                self.newer.len(),
                "newer version",
                "newer versions",
                self.newer.iter().map(|(k, _, _)| k.as_str()).collect(),
            ),
            part(
                self.new.len(),
                "new item",
                "new items",
                self.new.iter().map(String::as_str).collect(),
            ),
            part(
                self.gone.len(),
                "gone",
                "gone",
                self.gone.iter().map(String::as_str).collect(),
            ),
        ]
        .into_iter()
        .flatten()
        .collect();
        if parts.is_empty() {
            "Nothing changed".into()
        } else {
            parts.join(", ")
        }
    }
}

/// What `now` changes from `before`.
pub fn changes(before: &[Item], now: &[Item]) -> Changes {
    let mut c = Changes::default();
    for n in now {
        match before.iter().find(|b| b.key == n.key) {
            None => c.new.push(n.key.clone()),
            Some(b) => {
                if let (Some(was), Some(is)) = (b.newest(), n.newest()) {
                    if is > was {
                        c.newer.push((n.key.clone(), was, is));
                    }
                }
            }
        }
    }
    c.gone = before
        .iter()
        .filter(|b| !now.iter().any(|n| n.key == b.key))
        .map(|b| b.key.clone())
        .collect();
    c
}

// ---- Resolved ---------------------------------------------------------------

/// What an item is in the scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Found,
    /// A version kept, older than the newest found.
    Newer,
    /// Its file is not there: left out.
    Missing,
    /// Turned off by hand.
    Off,
}

impl Status {
    /// Whether it is loaded.
    pub fn loads(self) -> bool {
        matches!(self, Status::Found | Status::Newer)
    }
}

/// An item resolved: its file and where it goes.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    pub key: String,
    pub fields: BTreeMap<String, String>,
    pub file: String,
    pub location: String,
    /// The version loaded, and the newest found (`None`: unversioned, or
    /// added by hand).
    pub version: Option<u32>,
    pub newest: Option<u32>,
    pub status: Status,
    pub added: bool,
}

/// Each item's file and location: the latest version, or the one pinned;
/// `location` filled with its fields, or its own. Items added by hand last.
pub fn resolve(items: &[Item], overrides: &[Override], location: &str, added: &[Added]) -> Vec<Resolved> {
    let mut out: Vec<Resolved> = items
        .iter()
        .map(|i| {
            let o = overrides.iter().find(|o| o.key == i.key);
            let pinned = o.and_then(|o| o.pin);
            let chosen = pinned
                .and_then(|p| i.versions.iter().find(|(v, _)| *v == p))
                .or(i.versions.last());
            let (version, file) = chosen.cloned().unwrap_or_default();
            let versioned = i.versions.iter().any(|(v, _)| *v > 0);
            let status = if o.is_some_and(|o| o.off) {
                Status::Off
            } else if !Path::new(&file).is_file() {
                Status::Missing
            } else if i.newest().is_some_and(|n| n > version) {
                Status::Newer
            } else {
                Status::Found
            };
            let mut fields = i.fields.clone();
            fields.insert("path".into(), file.clone());
            if versioned {
                fields.insert("version".into(), version.to_string());
            }
            Resolved {
                key: i.key.clone(),
                location: o
                    .and_then(|o| o.location.clone())
                    .unwrap_or_else(|| fill(location, &fields)),
                fields,
                file,
                version: versioned.then_some(version),
                newest: if versioned { i.newest() } else { None },
                status,
                added: false,
            }
        })
        .collect();
    for a in added {
        let file = crate::core::vars::expand(a.file.trim(), &[]);
        let status = if Path::new(&file).is_file() {
            Status::Found
        } else {
            Status::Missing
        };
        out.push(Resolved {
            key: a.file.clone(),
            fields: BTreeMap::from([("path".to_string(), file.clone())]),
            location: prim_path(a.location.trim()),
            file,
            version: None,
            newest: None,
            status,
            added: true,
        });
    }
    out
}

/// `pattern` with `{fields}` filled in, as a prim path: each part made a
/// valid prim name (letters, digits, `_`; not starting with a digit), an
/// unknown field `unknown`.
pub fn fill(pattern: &str, fields: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let Some(end) = rest[at..].find('}') else {
            out.push_str(&rest[at..]);
            rest = "";
            break;
        };
        let name = &rest[at + 1..at + end];
        out.push_str(fields.get(name).map(String::as_str).unwrap_or("unknown"));
        rest = &rest[at + end + 1..];
    }
    out.push_str(rest);
    prim_path(&out)
}

/// The snapshot of `source`'s query as it is now (another `$SHOT`, another
/// snapshot), if it was gathered.
pub fn snapshot<'a>(snapshots: &'a [Snapshot], source: &Source) -> Option<&'a Snapshot> {
    let q = query(source);
    snapshots.iter().find(|s| s.query == q)
}

/// `snapshots` with `items` as `query`'s snapshot: replaced, or added.
pub fn keep(snapshots: &mut Vec<Snapshot>, query: String, items: Vec<Item>) {
    match snapshots.iter_mut().find(|s| s.query == query) {
        Some(s) => s.items = items,
        None => snapshots.push(Snapshot { query, items }),
    }
}

/// A path made a prim path: absolute, each part a valid prim name.
fn prim_path(text: &str) -> String {
    let parts: Vec<String> = text
        .split('/')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut name: String = p
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
                .collect();
            if name.starts_with(|c: char| c.is_ascii_digit()) {
                name.insert(0, '_');
            }
            name
        })
        .collect();
    if parts.is_empty() {
        "/gathered".into()
    } else {
        format!("/{}", parts.join("/"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shot folder: hero in v001 and v002, boat in v001, a camera with no
    /// version, and a stray file the pattern doesn't take.
    fn shot(tag: &str) -> (PathBuf, String) {
        let root = std::env::temp_dir().join(format!("xms-gather-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for f in [
            "sh010/cache/chars/hero/v001/hero.usda",
            "sh010/cache/chars/hero/v002/hero.usda",
            "sh010/cache/props/boat/v001/boat.usda",
            "sh010/cache/props/boat/v001/notes.txt",
            "sh020/cache/chars/hero/v009/hero.usda",
        ] {
            let p = root.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, "#usda 1.0\n").unwrap();
        }
        let pattern = format!(
            "{}/sh010/cache/{{type}}/{{asset}}/v{{version}}/{{asset}}.usda",
            root.display()
        );
        (root, pattern)
    }

    /// The pattern reads its fields, a field twice is one value, `{version}`
    /// only digits; items group by asset, latest version last.
    #[test]
    fn a_folder_pattern_finds_items_and_their_versions() {
        let (root, pattern) = shot("find");
        let items = gather(&Source::Folder { pattern }, "asset").unwrap();
        let keys: Vec<&str> = items.iter().map(|i| i.key.as_str()).collect();
        assert_eq!(keys, ["boat", "hero"]);
        let hero = &items[1];
        assert_eq!(hero.fields["type"], "chars");
        assert_eq!(hero.fields["name"], "hero");
        assert_eq!(hero.versions.iter().map(|(v, _)| *v).collect::<Vec<_>>(), [1, 2]);
        assert!(hero.versions[1].1.ends_with("v002/hero.usda"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Latest unless pinned; a location from the fields; an item turned off;
    /// a pinned older version says a newer one is there; a missing file is
    /// left out.
    #[test]
    fn items_resolve_to_a_file_and_a_location() {
        let (root, pattern) = shot("resolve");
        let items = gather(&Source::Folder { pattern }, "asset").unwrap();
        let r = resolve(&items, &[], "/shot/{type}/{asset}", &[]);
        let hero = r.iter().find(|r| r.key == "hero").unwrap();
        assert_eq!(
            (hero.location.as_str(), hero.version, hero.status),
            ("/shot/chars/hero", Some(2), Status::Found)
        );
        let pin = Override {
            key: "hero".into(),
            pin: Some(1),
            ..Default::default()
        };
        let off = Override {
            key: "boat".into(),
            off: true,
            ..Default::default()
        };
        let r = resolve(&items, &[pin, off], "/shot/{type}/{asset}", &[]);
        let hero = r.iter().find(|r| r.key == "hero").unwrap();
        assert_eq!(
            (hero.version, hero.newest, hero.status),
            (Some(1), Some(2), Status::Newer)
        );
        assert!(hero.file.ends_with("v001/hero.usda"));
        assert_eq!(r.iter().find(|r| r.key == "boat").unwrap().status, Status::Off);
        std::fs::remove_file(&hero.file).unwrap();
        let r = resolve(
            &items,
            &[Override {
                key: "hero".into(),
                pin: Some(1),
                ..Default::default()
            }],
            "/s/{asset}",
            &[],
        );
        assert_eq!(r.iter().find(|r| r.key == "hero").unwrap().status, Status::Missing);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Refresh against a changed folder: exactly what changed.
    #[test]
    fn a_refresh_reports_what_changed() {
        let (root, pattern) = shot("changes");
        let source = Source::Folder { pattern };
        let before = gather(&source, "asset").unwrap();
        assert!(changes(&before, &before).is_empty());
        let add = |f: &str| {
            let p = root.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, "#usda 1.0\n").unwrap();
        };
        add("sh010/cache/chars/hero/v003/hero.usda");
        add("sh010/cache/props/rock/v001/rock.usda");
        std::fs::remove_dir_all(root.join("sh010/cache/props/boat")).unwrap();
        let c = changes(&before, &gather(&source, "asset").unwrap());
        assert_eq!(c.newer, [("hero".to_string(), 2, 3)]);
        assert_eq!((c.new, c.gone), (vec!["rock".to_string()], vec!["boat".to_string()]));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A manifest, JSON or CSV: its items with their fields, relative paths
    /// from its folder.
    #[test]
    fn a_manifest_lists_items() {
        let dir = std::env::temp_dir().join(format!("xms-gather-manifest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("m.json"),
            r#"{"items": [{"asset": "hero", "type": "chars", "version": 3, "path": "hero.usda"}]}"#,
        )
        .unwrap();
        std::fs::write(dir.join("m.csv"), "asset,type,path\ncam,cameras,cam.usda\n").unwrap();
        let j = gather(
            &Source::Manifest {
                path: dir.join("m.json").to_string_lossy().into(),
            },
            "asset",
        )
        .unwrap();
        assert_eq!((j[0].key.as_str(), j[0].newest()), ("hero", Some(3)));
        assert_eq!(j[0].versions[0].1, dir.join("hero.usda").to_string_lossy());
        let c = gather(
            &Source::Manifest {
                path: dir.join("m.csv").to_string_lossy().into(),
            },
            "asset",
        )
        .unwrap();
        assert_eq!((c[0].key.as_str(), c[0].fields["type"].as_str()), ("cam", "cameras"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Locations are prim paths: odd characters made `_`, a leading digit
    /// guarded, an unknown field named so.
    #[test]
    fn a_location_is_a_prim_path() {
        let f = BTreeMap::from([
            ("asset".to_string(), "hero-01".to_string()),
            ("type".to_string(), "3d".to_string()),
        ]);
        assert_eq!(fill("/shot/{type}/{asset}", &f), "/shot/_3d/hero_01");
        assert_eq!(fill("/shot/{kind}/{asset}", &f), "/shot/unknown/hero_01");
    }
}
