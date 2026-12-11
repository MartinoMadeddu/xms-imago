//! `imago.env`: environment variables Imago sets for itself as it starts,
//! as Houdini's `houdini.env` and Maya's `Maya.env`. Read in this order,
//! each over the ones before:
//!
//! 1. the one Imago ships, beside the program (the repository's
//!    `assets/imago.env` for a build run from it),
//! 2. the user's, in Imago's config folder (`~/.config/xms/imago.env`,
//!    `%APPDATA%\xms\imago.env` on Windows),
//! 3. the project's, `$JOB/imago.env`, when `JOB` is set by then.
//!
//! A line is `NAME = value` (`export NAME=value` too); `#` starts a comment;
//! quotes around a value are taken off; `$NAME` and `${NAME}` in a value are
//! that variable as it is by then, nothing when unset. A variable set in the
//! environment Imago was started in wins over the files, unless the value
//! names it (`PATH = $PATH:/tools/bin`): that adds to it.
//!
//! Set inside Imago's process, as it starts and before any thread: what is
//! read when used (plugin and shader paths, `JOB`, most renderers'
//! variables) follows them. What the system reads only as a process starts
//! (`LD_LIBRARY_PATH`, `DYLD_LIBRARY_PATH`) does not; nor, it may be,
//! Autodesk's `ARNOLD_ADP_DISABLE` (Imago prints what Arnold will see).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// A variable a file set: its name, its value, and the file.
pub struct Applied {
    pub name: String,
    pub value: String,
    pub file: PathBuf,
}

static APPLIED: OnceLock<Vec<Applied>> = OnceLock::new();

/// Reads the files and sets what they say, once: first thing in `main`.
pub fn apply() {
    APPLIED.get_or_init(|| {
        let started: Vec<String> = std::env::vars_os().filter_map(|(k, _)| k.into_string().ok()).collect();
        let mut applied = vec![];
        for file in [shipped(), crate::file_browser::config_path("imago.env")]
            .into_iter()
            .flatten()
        {
            apply_file(&file, &started, &mut applied);
        }
        // `JOB` as the files before may have set it.
        if let Some(job) = std::env::var_os("JOB").filter(|j| !j.is_empty()) {
            apply_file(&Path::new(&job).join("imago.env"), &started, &mut applied);
        }
        for a in &applied {
            eprintln!("Imago: {}={} ({})", a.name, a.value, a.file.display());
        }
        applied
    });
}

/// What the files set, as they set it.
pub fn applied() -> &'static [Applied] {
    APPLIED.get().map_or(&[], Vec::as_slice)
}

/// The file it was set by, when one of them set `name`: the last.
pub fn set_by(name: &str) -> Option<&'static Path> {
    applied()
        .iter()
        .rev()
        .find(|a| a.name == name)
        .map(|a| a.file.as_path())
}

/// The `imago.env` Imago ships: beside the program, as a release has it,
/// else the repository's `assets/imago.env` for a build run from it.
fn shipped() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    std::iter::once(dir.join("imago.env"))
        .chain(
            dir.ancestors()
                .skip(1)
                .take(3)
                .map(|root| root.join("assets").join("imago.env")),
        )
        .find(|p| p.is_file())
}

fn apply_file(file: &Path, started: &[String], applied: &mut Vec<Applied>) {
    let Ok(text) = std::fs::read_to_string(file) else {
        return;
    };
    for (name, raw) in parse(&text) {
        if started.contains(&name) && !names(&raw, &name) {
            continue;
        }
        let value = expand(&raw, |n| std::env::var(n).ok());
        std::env::set_var(&name, &value);
        applied.push(Applied {
            name,
            value,
            file: file.to_path_buf(),
        });
    }
}

/// The `NAME = value` lines of a file, in order.
fn parse(text: &str) -> Vec<(String, String)> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (name, value) = l.strip_prefix("export ").unwrap_or(l).split_once('=')?;
            let name = name.trim();
            let valid = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            let value = value.trim();
            let unquoted = ['"', '\'']
                .iter()
                .find_map(|q| value.strip_prefix(*q)?.strip_suffix(*q));
            valid.then(|| (name.to_string(), unquoted.unwrap_or(value).to_string()))
        })
        .collect()
}

/// Whether `value` names the variable `name` (`$NAME`, `${NAME}`).
fn names(value: &str, name: &str) -> bool {
    let mut found = false;
    expand(value, |n| {
        found |= n == name;
        None
    });
    found
}

/// `value` with `$NAME` and `${NAME}` as `get` has them, nothing when unset.
/// A `$` not followed by a name is kept.
fn expand(value: &str, mut get: impl FnMut(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = value;
    while let Some(i) = rest.find('$') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let (name, skip) = match after.strip_prefix('{').and_then(|a| a.split_once('}')) {
            Some((name, _)) => (name, name.len() + 2),
            None => {
                let end = after
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(after.len());
                (&after[..end], end)
            }
        };
        if name.is_empty() {
            out.push('$');
        } else {
            out.push_str(&get(name).unwrap_or_default());
        }
        rest = &after[skip..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_names_and_values() {
        let text =
            "# Imago\n\nJOB = /jobs/show\nexport ARNOLD_ADP_DISABLE=1\nTITLE=\"a b\"\nQ='x'\nnot a line\n1-BAD=2\n";
        assert_eq!(
            parse(text),
            [
                ("JOB".into(), "/jobs/show".into()),
                ("ARNOLD_ADP_DISABLE".into(), "1".into()),
                ("TITLE".into(), "a b".into()),
                ("Q".into(), "x".into()),
            ]
        );
    }

    #[test]
    fn variables_in_values_are_expanded() {
        let get = |n: &str| (n == "HOME" || n == "JOB").then(|| format!("/{}", n.to_lowercase()));
        assert_eq!(expand("$HOME/tools:${JOB}/bin", get), "/home/tools:/job/bin");
        assert_eq!(expand("$UNSET/x", get), "/x");
        assert_eq!(expand("cost $ 5 and $", get), "cost $ 5 and $");
        assert!(names("$PATH:/tools", "PATH") && names("${PATH}", "PATH"));
        assert!(!names("$PATHS:/tools", "PATH"));
    }

    #[test]
    fn the_environment_wins_unless_the_value_adds_to_it() {
        let dir = std::env::temp_dir().join("xms_env_file_test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("imago.env");
        std::fs::write(
            &file,
            "XMS_ENV_A = file\nXMS_ENV_B = $XMS_ENV_B:more\nXMS_ENV_C = new\n",
        )
        .unwrap();
        std::env::set_var("XMS_ENV_A", "shell");
        std::env::set_var("XMS_ENV_B", "shell");
        std::env::remove_var("XMS_ENV_C");
        let started = vec!["XMS_ENV_A".to_string(), "XMS_ENV_B".to_string()];
        let mut applied = vec![];
        apply_file(&file, &started, &mut applied);
        assert_eq!(std::env::var("XMS_ENV_A").unwrap(), "shell");
        assert_eq!(std::env::var("XMS_ENV_B").unwrap(), "shell:more");
        assert_eq!(std::env::var("XMS_ENV_C").unwrap(), "new");
        assert_eq!(
            applied.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
            ["XMS_ENV_B", "XMS_ENV_C"]
        );
    }
}
