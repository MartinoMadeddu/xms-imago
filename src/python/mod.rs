//! Python scripting: the `xms` module (`import xms`), run headless with
//! `xms --python script.py -- args` (see `docs/python-api.md`). Built with
//! `--features python`; the parameter tables (`parms`) are always built, so
//! they are tested without Python.

// Read by the module only when built with Python
#[cfg_attr(not(feature = "python"), allow(dead_code))]
pub mod parms;

#[cfg(feature = "python")]
mod api;

#[cfg(feature = "python")]
pub use api::run_file;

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
