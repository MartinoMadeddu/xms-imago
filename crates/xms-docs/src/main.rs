//! `cargo run -p xms-docs [-- [--standalone] <folder>]`: the documentation as
//! HTML pages in `<folder>` (`docs/html` by default), made from the
//! repository's Markdown. `--standalone` copies every image beside the pages,
//! for the website.
//! Says what did not lead anywhere (the test
//! `the_repositorys_documentation_builds_with_every_link_found` fails on it).

fn main() {
    let here = std::env::current_dir().expect("the working folder");
    let Some(root) = xms_docs::find_root(&here) else {
        eprintln!(
            "Run from inside the XMS | Imago repository: no docs/README.md above {}",
            here.display()
        );
        std::process::exit(2);
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let standalone = args.iter().any(|a| a == "--standalone");
    let out = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("docs/html"));
    let made = if standalone {
        xms_docs::build_standalone(&root, &out)
    } else {
        xms_docs::build(&root, &out)
    };
    match made {
        Ok(built) => {
            for p in &built.problems {
                eprintln!("{p}");
            }
            println!("{} pages in {}", built.pages, out.join("index.html").display());
        }
        Err(e) => {
            eprintln!("{}: {e}", out.display());
            std::process::exit(1);
        }
    }
}
