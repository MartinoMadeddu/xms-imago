//! With Python (the default feature): where the program finds Python's
//! library and standard library when it runs.
//!
//! - Beside the program, in `python/`, as the downloads ship it: the
//!   library's folder searched first (Linux `$ORIGIN/python/lib`, macOS
//!   `@executable_path/python/lib`; Windows finds `python313.dll` beside the
//!   program by itself).
//! - Built with `ci/python.sh`'s Python (`PYO3_CONFIG_FILE`), as the build
//!   scripts do: that Python's folders too, so `target/release/xms-imago` and
//!   the tests run without it copied beside them (`XMS_PYTHON_HOME`, the
//!   standard library's home, read by `python::api::start`).

fn main() {
    println!("cargo:rerun-if-env-changed=PYO3_CONFIG_FILE");
    if std::env::var_os("CARGO_FEATURE_PYTHON").is_none() {
        return;
    }
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let beside = match os.as_str() {
        "linux" => Some("$ORIGIN/python/lib"),
        "macos" => Some("@executable_path/python/lib"),
        _ => None,
    };
    if let Some(dir) = beside {
        println!("cargo:rustc-link-arg=-Wl,-rpath,{dir}");
    }
    // The fetched Python's library folder, from PyO3's config file
    let Some(config) = std::env::var_os("PYO3_CONFIG_FILE") else {
        return;
    };
    println!("cargo:rerun-if-changed={}", std::path::Path::new(&config).display());
    let Ok(text) = std::fs::read_to_string(&config) else {
        return;
    };
    let Some(lib) = text.lines().find_map(|l| l.strip_prefix("lib_dir=")) else {
        return;
    };
    let lib = std::path::Path::new(lib.trim());
    if beside.is_some() {
        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", lib.display());
    }
    if let Some(home) = lib.parent() {
        println!("cargo:rustc-env=XMS_PYTHON_HOME={}", home.display());
    }
}
