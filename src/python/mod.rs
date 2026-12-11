//! Python scripting: the `xms` module (`import xms`), run headless with
//! `xms --python script.py -- args` (see `docs/dev/python-api.md`). Built with
//! the python feature (the default); the parameter tables (`parms`) are
//! always built, so they are tested without Python.

// Read by the module only when built with Python
#[cfg_attr(not(feature = "python"), allow(dead_code))]
pub mod parms;

#[cfg(feature = "python")]
mod api;
#[cfg(feature = "python")]
mod ice;
#[cfg(feature = "python")]
mod scene;

#[cfg(feature = "python")]
pub use api::run_file;

use crate::ice::IceGraphStore;
use crate::node_graph::NodeGraphState;
use std::path::PathBuf;

// What the window asks of Python: nothing done (and none there) when Imago
// is built without it.

/// Whether this Imago runs Python.
pub fn available() -> bool {
    cfg!(feature = "python")
}

/// ` - py3.13` after the version, when built with Python; else nothing.
pub fn version_tag() -> String {
    #[cfg(feature = "python")]
    return format!(" - py{}", api::version());
    #[cfg(not(feature = "python"))]
    String::new()
}

/// Script `source` run in the window on its graph (the Script Editor's):
/// whether it went well; its output in `log`.
pub fn run_in(
    graph: &mut NodeGraphState,
    subnets: &mut IceGraphStore,
    path: &mut Option<PathBuf>,
    source: &str,
    file: &str,
) -> bool {
    #[cfg(feature = "python")]
    return api::run_in(graph, subnets, path, source, file);
    #[cfg(not(feature = "python"))]
    {
        let _ = (graph, subnets, path, source, file);
        false
    }
}

/// What scripts printed in the window, and their errors.
pub fn log() -> String {
    #[cfg(feature = "python")]
    return api::log();
    #[cfg(not(feature = "python"))]
    String::new()
}

/// A line in the Script Editor's output.
pub fn note(text: &str) {
    #[cfg(feature = "python")]
    api::say(text);
    #[cfg(not(feature = "python"))]
    let _ = text;
}

pub fn clear_log() {
    #[cfg(feature = "python")]
    api::clear_log();
}

/// `on_save`'s callbacks before the graph is saved to `path`: an error stops
/// the save.
pub fn before_save(path: &std::path::Path) -> Result<(), String> {
    #[cfg(feature = "python")]
    return api::before_save(path);
    #[cfg(not(feature = "python"))]
    {
        let _ = path;
        Ok(())
    }
}

/// The menus scripts added: (menu, label, shortcut).
pub fn menu_items() -> Vec<(String, String, Option<String>)> {
    #[cfg(feature = "python")]
    return api::menu_items();
    #[cfg(not(feature = "python"))]
    vec![]
}

/// Once a frame, before the interface: the startup scripts (the first
/// frame), the operators made told to `on_node_created`, a script menu item
/// chosen (`menu`) run.
pub fn frame(
    graph: &mut NodeGraphState,
    subnets: &mut IceGraphStore,
    path: &mut Option<PathBuf>,
    menu: Option<(String, String)>,
) {
    let made = std::mem::take(&mut graph.created);
    #[cfg(feature = "python")]
    {
        static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !STARTED.swap(true, std::sync::atomic::Ordering::Relaxed) && api::has_startup() {
            api::startup(graph, subnets, path);
        }
        if !made.is_empty() && api::hears_created() {
            api::fire_created(graph, subnets, path, made);
        }
        if let Some((m, l)) = menu {
            api::run_menu(graph, subnets, path, &m, &l);
        }
    }
    #[cfg(not(feature = "python"))]
    let _ = (made, subnets, path, menu);
}

/// `xms --python script.py [-- args]`: the script and its arguments, when the
/// command line asks for one.
pub fn script_of(args: &[String]) -> Option<(String, Vec<String>)> {
    let at = args.iter().position(|a| a == "--python")?;
    let script = args.get(at + 1)?.clone();
    let rest: Vec<String> = args[at + 2..].iter().skip_while(|a| *a == "--").cloned().collect();
    Some((script, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_names_the_script_and_its_arguments() {
        let a = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(
            script_of(&a("xms --python pub.py -- sh010 v2")),
            Some(("pub.py".into(), a("sh010 v2")))
        );
        assert_eq!(script_of(&a("xms --python pub.py")), Some(("pub.py".into(), vec![])));
        assert_eq!(script_of(&a("xms --headless a.xms")), None);
    }
}
