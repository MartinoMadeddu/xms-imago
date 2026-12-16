//! XMS | Imago's documentation as HTML pages, made from the repository's
//! Markdown, to open in a browser from the disk (no server, nothing fetched)
//! or to publish as the website. The Markdown stays the source; the pages are
//! made again from it.
//!
//! `docs/README.md` is the contents: each `## heading` a part, each listed
//! page in it, indented under another page to sit under it. The first page
//! is the home page. `reference/nodes.json` listed is the Node Reference: a
//! page for every operator, made from what its Parameters panel draws
//! (recorded by the program's test `the_node_reference_is_what_the_panels_draw`),
//! under a page for each category. Each page has the contents on its left as
//! a tree, where it is above it, its own headings on its right and a search
//! over every page at the top. Links between the Markdown files become links
//! between the pages, images are copied beside them, and links to anything
//! else in the repository go to it on GitHub.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::Path;

use pulldown_cmark::{CowStr, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// Where a link to a repository file that is not a page goes.
const REPOSITORY: &str = "https://github.com/MartinoMadeddu/xms-imago/blob/main/";

/// Guide pages that name an operator's name for something else: a key's
/// tangents are not the Tangents operator.
const NOT_ABOUT: [(&str, &str); 1] = [("Tangents", "docs/keys.md")];

/// Where the guide covers each category of the Add menu, from the
/// documentation's folder.
const CATEGORY_GUIDE: [(&str, &str, &str); 15] = [
    ("Create", "Shapes and instancing", "shapes-and-instancing.md#shapes"),
    ("Organise", "Compounds", "compounds.md"),
    ("File", "USD in Imago", "usd.md"),
    ("Image", "Images and compositing", "image-operators.md#image-operators"),
    ("Primitives", "Editing primitives", "primitives.md"),
    (
        "Materials",
        "Materials: Making materials",
        "materials.md#making-materials",
    ),
    ("Lights", "Cameras and lights: Lights", "cameras-and-lights.md#lights"),
    ("Paint", "Paint", "paint.md"),
    ("Render", "Rendering", "render.md"),
    (
        "System Commands",
        "Batch and farm rendering: Render Command",
        "render-farm.md#render-command",
    ),
    ("UV", "UV", "uv.md"),
    ("Animation", "Clips and mocap", "mocap.md#clip-operators"),
    ("Mocap", "Characters and retargeting", "retargeting.md"),
    ("Rigging", "Rigging", "rigging.md"),
    ("Placeholder", "Node Graph", "node-graph.md#adding-operators"),
];

/// The two references made from the program: the operators of the Node
/// Graph, and the nodes of ICE graphs.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Set {
    Scene,
    Ice,
}

impl Set {
    const ALL: [Set; 2] = [Set::Scene, Set::Ice];

    /// Its data, as the contents lists it.
    fn json(self) -> &'static str {
        match self {
            Set::Scene => "docs/reference/nodes.json",
            Set::Ice => "docs/reference/ice-nodes.json",
        }
    }

    /// The folder its pages' Markdown would be in, and where notes of an
    /// operator's own are.
    fn folder(self) -> &'static str {
        match self {
            Set::Scene => "docs/reference/nodes",
            Set::Ice => "docs/reference/ice-nodes",
        }
    }

    /// How its files start: the first page, a category's, a node's.
    fn files(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Set::Scene => ("node-reference.html", "nodes-", "node-"),
            Set::Ice => ("ice-node-reference.html", "ice-nodes-", "ice-node-"),
        }
    }
}

const STYLE: &str = include_str!("../assets/style.css");
const SEARCH: &str = include_str!("../assets/search.js");

/// What a page is made from.
#[derive(Clone, Debug)]
enum Source {
    /// Its Markdown file.
    File,
    /// A reference's first page.
    Nodes(Set),
    /// A category of a reference: its name.
    Category(Set, String),
    /// An operator of a reference: its place in its data.
    Node(Set, usize),
}

/// One page: its Markdown (a path in the repository, or where it would be
/// for a page made here), its file, its name in the contents, its part, how
/// deep it is in the contents and the page it is under.
#[derive(Clone, Debug)]
struct Page {
    source: String,
    file: String,
    title: String,
    part: String,
    depth: usize,
    parent: Option<usize>,
    from: Source,
}

/// What a build made, and what in the Markdown did not lead anywhere (a
/// missing file or image, a heading no page has).
#[derive(Debug, Default)]
pub struct Built {
    pub pages: usize,
    pub problems: Vec<String>,
}

/// An operator's or a category's name as a file name.
fn file_slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// A reference's operators, from its data.
fn operators(root: &Path, set: Set) -> Vec<serde_json::Value> {
    std::fs::read_to_string(root.join(set.json()))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(&t).ok())
        .unwrap_or_default()
}

fn text<'a>(v: &'a serde_json::Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
}

/// The pages, in the order of the contents (`docs/README.md`).
fn pages(root: &Path, refs: &[Vec<serde_json::Value>; 2]) -> Vec<Page> {
    let mut out: Vec<Page> = vec![];
    let list = std::fs::read_to_string(root.join("docs/README.md")).unwrap_or_default();
    let mut part = String::new();
    let mut files: HashSet<String> = HashSet::new();
    let mut unique = |want: String| {
        let mut f = want.clone();
        let mut n = 2;
        while !files.insert(f.clone()) {
            f = format!("{}-{n}.html", want.trim_end_matches(".html"));
            n += 1;
        }
        f
    };
    for line in list.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            part = h.trim().to_string();
            continue;
        }
        // "- [Title](page.md): what it holds", indented two spaces a level.
        let indent = line.len() - line.trim_start().len();
        let Some(rest) = line.trim_start().strip_prefix("- [") else {
            continue;
        };
        let Some((title, rest)) = rest.split_once("](") else {
            continue;
        };
        let Some((dest, _)) = rest.split_once(')') else {
            continue;
        };
        let Some(source) = in_repository("docs", dest) else {
            continue;
        };
        let depth = indent / 2;
        let parent = out.iter().rposition(|p| p.part == part && p.depth < depth);
        if let Some(set) = Set::ALL.into_iter().find(|s| s.json() == source) {
            let ops = &refs[set as usize];
            let (first, category_file, node_file) = set.files();
            let at = out.len();
            out.push(Page {
                source: source.clone(),
                file: unique(first.into()),
                title: title.into(),
                part: part.clone(),
                depth,
                parent,
                from: Source::Nodes(set),
            });
            let mut categories: Vec<&str> = vec![];
            for o in ops {
                let c = text(o, "category");
                if !categories.contains(&c) {
                    categories.push(c);
                }
            }
            for c in categories {
                let cat = out.len();
                out.push(Page {
                    source: format!("{}/category-{}.md", set.folder(), file_slug(c)),
                    file: unique(format!("{category_file}{}.html", file_slug(c))),
                    title: c.into(),
                    part: part.clone(),
                    depth: depth + 1,
                    parent: Some(at),
                    from: Source::Category(set, c.into()),
                });
                for (k, o) in ops.iter().enumerate().filter(|(_, o)| text(o, "category") == c) {
                    let name = text(o, "name");
                    out.push(Page {
                        source: format!("{}/{}.md", set.folder(), file_slug(name)),
                        file: unique(format!("{node_file}{}.html", file_slug(name))),
                        title: name.into(),
                        part: part.clone(),
                        depth: depth + 2,
                        parent: Some(cat),
                        from: Source::Node(set, k),
                    });
                }
            }
            continue;
        }
        if !source.ends_with(".md") || !root.join(&source).is_file() {
            continue;
        }
        let stem = source.rsplit('/').next().unwrap_or(&source).trim_end_matches(".md");
        let file = if out.is_empty() {
            "index.html".to_string()
        } else if stem == "README" {
            "about.html".to_string()
        } else if stem == "XMS_CORE_OPS_SPEC" {
            "operators.html".to_string()
        } else {
            format!("{}.html", file_slug(stem))
        };
        out.push(Page {
            source,
            file: unique(file),
            title: title.into(),
            part: part.clone(),
            depth,
            parent,
            from: Source::File,
        });
    }
    out
}

/// A heading's anchor as GitHub makes it: lower case, spaces as hyphens,
/// punctuation dropped; a second heading of the same words numbered.
fn slug(text: &str, used: &mut HashMap<String, usize>) -> String {
    let base: String = text
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect();
    let n = used.entry(base.clone()).or_insert(0);
    let id = if *n == 0 { base.clone() } else { format!("{base}-{n}") };
    *n += 1;
    id
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `dest`, relative to the folder `from` (a path in the repository), as a
/// path from the repository's root; `None` when it leaves it.
fn in_repository(from: &str, dest: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').filter(|p| !p.is_empty()).collect();
    for p in dest.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// A page made: its HTML, its headings for the right-hand contents (level,
/// anchor, text) and its sections for the search (anchor, heading, text).
struct Made {
    title: String,
    html: String,
    headings: Vec<(u8, String, String)>,
    sections: Vec<(String, String, String)>,
}

/// What the pages link to, for checking once every page is made.
struct Links<'a> {
    by_source: &'a HashMap<String, String>,
    images: HashSet<String>,
    anchors: Vec<(String, String, String)>,
    /// From the pages up to the repository's root, when they are in it
    /// (`docs/html`, also in a release): images in `docs/` (which a release
    /// has) are linked where they are; others are copied beside the pages.
    up: Option<String>,
}

fn make(root: &Path, page: &Page, md: &str, links: &mut Links, problems: &mut Vec<String>) -> Made {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut events: Vec<Event> = Parser::new_ext(md, options).collect();
    let folder = page.source.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let mut used = HashMap::new();
    let mut headings = vec![];
    let mut sections: Vec<(String, String, String)> = vec![(String::new(), String::new(), String::new())];
    let mut title = String::new();

    // Each heading's text, for its anchor.
    let mut i = 0;
    while i < events.len() {
        if let Event::Start(Tag::Heading { level, .. }) = &events[i] {
            let level = *level;
            let mut text = String::new();
            let mut j = i + 1;
            while !matches!(events[j], Event::End(TagEnd::Heading(_))) {
                if let Event::Text(t) | Event::Code(t) = &events[j] {
                    text.push_str(t);
                }
                j += 1;
            }
            let id = slug(&text, &mut used);
            if level == HeadingLevel::H1 && title.is_empty() {
                title = text.clone();
            }
            let n = level as u8;
            if n == 2 || n == 3 {
                headings.push((n, id.clone(), text.clone()));
            }
            if n <= 3 {
                sections.push((id.clone(), text, String::new()));
            }
            if let Event::Start(Tag::Heading { id: slot, .. }) = &mut events[i] {
                *slot = Some(CowStr::from(id));
            }
            i = j;
        }
        i += 1;
    }

    // Links and images to where they are in the pages; text for the search;
    // a table in a box of its own, to scroll when it is wide.
    let mut out: Vec<Event> = Vec::with_capacity(events.len());
    let mut section = 0;
    let mut in_heading = false;
    let mut links_open = 0;
    for event in events {
        match event {
            Event::Start(Tag::Heading {
                level,
                id,
                classes,
                attrs,
            }) => {
                if (level as u8) <= 3 {
                    section += 1;
                }
                in_heading = true;
                out.push(Event::Start(Tag::Heading {
                    level,
                    id,
                    classes,
                    attrs,
                }));
            }
            Event::End(TagEnd::Heading(l)) => {
                in_heading = false;
                out.push(Event::End(TagEnd::Heading(l)));
            }
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            }) => {
                let dest = link(root, folder, &page.file, &dest_url, links, problems, false);
                links_open += 1;
                out.push(Event::Start(Tag::Link {
                    link_type,
                    dest_url: dest.into(),
                    title,
                    id,
                }));
            }
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                title,
                id,
            }) => {
                let dest = link(root, folder, &page.file, &dest_url, links, problems, true);
                // A picture opens at full size when clicked, unless it is a
                // link already.
                if links_open == 0 {
                    out.push(Event::Html(
                        format!("<a class=\"full\" href=\"{}\">", escape(&dest)).into(),
                    ));
                }
                out.push(Event::Start(Tag::Image {
                    link_type,
                    dest_url: dest.into(),
                    title,
                    id,
                }));
            }
            Event::End(TagEnd::Link) => {
                links_open -= 1;
                out.push(Event::End(TagEnd::Link));
            }
            Event::End(TagEnd::Image) => {
                out.push(Event::End(TagEnd::Image));
                if links_open == 0 {
                    out.push(Event::Html("</a>".into()));
                }
            }
            Event::Start(Tag::Table(a)) => {
                out.push(Event::Html("<div class=\"table\">".into()));
                out.push(Event::Start(Tag::Table(a)));
            }
            Event::End(TagEnd::Table) => {
                out.push(Event::End(TagEnd::Table));
                out.push(Event::Html("</div>".into()));
            }
            Event::Text(t) if !in_heading => {
                sections[section].2.push_str(&t);
                out.push(Event::Text(t));
            }
            Event::Code(t) if !in_heading => {
                sections[section].2.push_str(&t);
                out.push(Event::Code(t));
            }
            // Words of one cell, item or paragraph kept apart from the next's.
            e @ Event::End(TagEnd::Paragraph | TagEnd::TableCell | TagEnd::Item | TagEnd::CodeBlock) => {
                sections[section].2.push(' ');
                out.push(e);
            }
            e @ (Event::SoftBreak | Event::HardBreak) => {
                sections[section].2.push(' ');
                out.push(e);
            }
            e => out.push(e),
        }
    }
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, out.into_iter());
    if title.is_empty() {
        title = page.title.clone();
    }
    Made {
        title,
        html,
        headings,
        sections: sections
            .into_iter()
            .filter(|s| !s.2.trim().is_empty() || !s.1.is_empty())
            .collect(),
    }
}

/// Where a link or an image in `page` (in `folder`) goes among the pages.
fn link(
    root: &Path,
    folder: &str,
    page: &str,
    dest: &str,
    links: &mut Links,
    problems: &mut Vec<String>,
    image: bool,
) -> String {
    if dest.contains("://") || dest.starts_with("mailto:") {
        return dest.into();
    }
    if let Some(anchor) = dest.strip_prefix('#') {
        links.anchors.push((page.into(), page.into(), anchor.into()));
        return dest.into();
    }
    let (path, anchor) = match dest.split_once('#') {
        Some((p, a)) => (p, Some(a)),
        None => (dest, None),
    };
    let Some(path) = in_repository(folder, path) else {
        problems.push(format!("{page}: {dest} is outside the repository"));
        return dest.into();
    };
    if let Some(file) = links.by_source.get(&path) {
        if let Some(a) = anchor {
            links.anchors.push((page.into(), file.clone(), a.into()));
            return format!("{file}#{a}");
        }
        return file.clone();
    }
    if !root.join(&path).exists() {
        problems.push(format!("{page}: {dest} is not in the repository"));
    }
    if image {
        if let Some(up) = links.up.as_ref().filter(|_| path.starts_with("docs/")) {
            return format!("{up}{path}");
        }
        links.images.insert(path.clone());
        let name = path.rsplit('/').next().unwrap_or(&path);
        return format!("img/{name}");
    }
    let mut url = format!("{REPOSITORY}{path}");
    if let Some(a) = anchor {
        url.push('#');
        url.push_str(a);
    }
    url
}

/// Text as the program draws it, without its icons (Phosphor's, in Unicode's
/// private use area), which the pages have no font for.
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !('\u{E000}'..='\u{F8FF}').contains(c))
        .collect::<String>()
        .trim()
        .to_string()
}

/// A table cell's text: no line breaks, no bars, no icons.
fn cell(s: &str) -> String {
    clean(s)
        .trim()
        .split("\n\n")
        .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|p| !p.is_empty())
        .map(|p| {
            // A renderer's own name for a setting, written under its tooltip.
            if !p.contains(' ') && p.contains(':') {
                format!("`{p}`")
            } else {
                p.replace('|', "\\|")
            }
        })
        .collect::<Vec<_>>()
        .join("<br>")
}

/// A tab's label without the count some tabs add ("AOVs (3)").
fn tab_label(t: &str) -> String {
    let t = t.trim();
    match t.rsplit_once(" (") {
        Some((name, n)) if n.trim_end_matches(')').chars().all(|c| c.is_ascii_digit()) && n.ends_with(')') => {
            name.to_string()
        }
        _ => t.to_string(),
    }
}

/// Whether `name` is in `text` as words of their own.
fn has_words(text: &str, name: &str) -> bool {
    let mut from = 0;
    while let Some(at) = text[from..].find(name) {
        let start = from + at;
        let end = start + name.len();
        let before = text[..start].chars().next_back();
        let after = text[end..].chars().next();
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        if edge(before) && edge(after) {
            return true;
        }
        from = end;
    }
    false
}

/// Where a guide page covers the operator `name`: a heading naming it (its
/// anchor), else the page when it names it in bold, in a table's first
/// column, or (a name of more than one word) anywhere. `None`: it does not.
fn covers(md: &str, name: &str, others: &[&str]) -> Option<Option<String>> {
    let mut used = HashMap::new();
    let mut fenced = false;
    for line in md.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced || !line.starts_with('#') {
            continue;
        }
        let text: String = line
            .trim_start_matches('#')
            .trim()
            .chars()
            .filter(|c| !matches!(c, '`' | '*'))
            .collect();
        let id = slug(&text, &mut used);
        // Not a heading of an operator whose name holds this one's (Merge
        // Animation for Merge).
        let longer = others
            .iter()
            .any(|o| o.len() > name.len() && has_words(o, name) && has_words(&text, o));
        let level = line.chars().take_while(|c| *c == '#').count();
        if has_words(&text, name) && !longer {
            match level {
                // The page's title: the page is about it.
                1 => return Some(None),
                2..=4 => return Some(Some(id)),
                _ => {}
            }
        }
    }
    // Lists of operators (a table row naming a menu's operators) say nothing
    // about one.
    let prose: String = md
        .lines()
        .filter(|l| !(l.starts_with('|') && l.matches(',').count() > 3))
        .collect::<Vec<_>>()
        .join("\n");
    let named = prose.contains(&format!("**{name}**"))
        || prose.contains(&format!("| {name} |"))
        || (name.contains(' ') && has_words(&prose, name));
    named.then_some(None)
}

/// The text of the heading of `md` whose anchor is `id`.
fn heading_text(md: &str, id: &str) -> Option<String> {
    let mut used = HashMap::new();
    for line in md.lines().filter(|l| l.starts_with('#')) {
        let text: String = line
            .trim_start_matches('#')
            .trim()
            .chars()
            .filter(|c| !matches!(c, '`' | '*'))
            .collect();
        if slug(&text, &mut used) == id {
            return Some(text);
        }
    }
    None
}

/// A node's ports' names: an operator's are names, an ICE node's a name
/// with its type (and an input's value when unwired).
fn port_names(o: &serde_json::Value, key: &str) -> Vec<String> {
    o.get(key)
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| match x {
                    serde_json::Value::String(s) => Some(s.clone()),
                    serde_json::Value::Array(v) => v.first().and_then(|n| n.as_str()).map(String::from),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A reference's first page.
fn nodes_md(set: Set, ops: &[serde_json::Value], pages: &[Page]) -> String {
    let mut md = String::new();
    match set {
        Set::Scene => {
            md.push_str("# Node reference\n\n");
            md.push_str(
                "Every operator of the Node Graph's Add menu (Tab, or a right click in the Node Graph), by \
                 category as the menu has them: what it does, its inputs and outputs, and its parameters as \
                 its Parameters panel shows them, with their tooltips and the values a new operator starts \
                 with. These pages are made from the program itself: a test draws every operator's panel, \
                 every tab and every choice of it, and fails when these pages no longer match.\n\n",
            );
            md.push_str("## Every operator\n\n");
            md.push_str(
                "- **Name**: the operator's name in the graph, at the top of its panel: one word (a space \
                 typed becomes an underscore), unique in its graph. `$OPNAME` in its fields is this name.\n\
                 - **Parameters** tab: the operator's own settings, on its page here.\n\
                 - **Prims Location** tab, on operators that work on primitives: the primitives it works \
                 on, as patterns of USD paths. Drop prims from the Scene Explorer on it. Empty: every \
                 primitive that comes in. See [Prims Location](../parameters.md#prims-location).\n\
                 - **Graph Variables** tab: the `{name}` variables that come down the wires to the operator, \
                 read in its fields, and those it gives the operators below it.\n\
                 - A right click on a parameter's label, with a probe (see [Compounds](../compounds.md)), \
                 promotes it; a parameter can follow another's value, shown with an orange edge.\n\n",
            );
        }
        Set::Ice => {
            md.push_str("# ICE node reference\n\n");
            md.push_str(
                "Every node of an ICE graph's Add menu (Tab, or a right click inside an ICE graph), by \
                 category as the menu has them: what it does, its inputs (with their type and what an \
                 unwired input takes), its outputs, and its settings as its Parameters panel shows them. \
                 Made from the program itself, as the [Node reference](nodes.json) is. How a graph runs is \
                 in [ICE graphs](../ice.md), contexts, Get Data and Set Data in [Reading and writing \
                 data](../ice-data.md); the same in code in [ISL](../isl.md).\n\n",
            );
            md.push_str("## Every node\n\n");
            md.push_str(
                "- **Name**: the node's name in its graph, at the top of its panel: one word (a space \
                 typed becomes an underscore).\n\
                 - An unwired input takes the value typed in its panel, under **Inputs**, and its type \
                 there (Scalar, Integer, 2D Vector, 3D Vector…). Wired, it takes what comes in.\n\
                 - A port's type is decided when the graph runs, from what is wired: **Any** below means \
                 it takes the type it is given.\n\n",
            );
        }
    }
    let mut category = "";
    let folder = set.folder().trim_start_matches("docs/reference/");
    for (k, o) in ops.iter().enumerate() {
        let c = text(o, "category");
        if c != category {
            category = c;
            let page = pages
                .iter()
                .find(|p| matches!(&p.from, Source::Category(s, x) if *s == set && x == c))
                .map(|p| format!("{folder}/{}", p.source.rsplit('/').next().unwrap_or("")))
                .unwrap_or_default();
            let what = if set == Set::Scene { "Operator" } else { "Node" };
            let _ = write!(md, "\n## [{c}]({page})\n\n| {what} | What it does |\n|---|---|\n");
        }
        let page = pages
            .iter()
            .find(|p| matches!(p.from, Source::Node(s, n) if s == set && n == k));
        let link = page
            .map(|p| format!("{folder}/{}", p.source.rsplit('/').next().unwrap_or("")))
            .unwrap_or_default();
        let _ = writeln!(
            md,
            "| [{}]({link}) | {} |",
            text(o, "name"),
            cell(text(o, "description"))
        );
    }
    md
}

/// A category's page: its operators.
fn category_md(set: Set, c: &str, ops: &[serde_json::Value], pages: &[Page]) -> String {
    let mut md = match set {
        Set::Scene => format!("# {c}\n\nThe operators of the Add menu's {c} category."),
        Set::Ice => format!("# {c}\n\nThe nodes of an ICE graph's Add menu's {c} category."),
    };
    if let Some((_, title, at)) = CATEGORY_GUIDE.iter().find(|g| set == Set::Scene && g.0 == c) {
        let _ = write!(md, " The guide covers them in [{title}](../../{at}).");
    }
    if set == Set::Ice {
        md.push_str(" How they run is in [ICE graphs](../../ice.md).");
    }
    let what = if set == Set::Scene { "Operator" } else { "Node" };
    let _ = write!(
        md,
        "\n\n| {what} | Inputs | Outputs | What it does |\n|---|---|---|---|\n"
    );
    for (k, o) in ops.iter().enumerate().filter(|(_, o)| text(o, "category") == c) {
        let page = pages
            .iter()
            .find(|p| matches!(p.from, Source::Node(s, n) if s == set && n == k));
        let link = page
            .map(|p| p.source.rsplit('/').next().unwrap_or("").to_string())
            .unwrap_or_default();
        let list = |key: &str| {
            let v = port_names(o, key);
            if v.is_empty() {
                "None".to_string()
            } else {
                v.join(", ")
            }
        };
        let _ = writeln!(
            md,
            "| [{}]({link}) | {} | {} | {} |",
            text(o, "name"),
            list("inputs"),
            list("outputs"),
            cell(text(o, "description"))
        );
    }
    md
}

/// An operator's page: what it does, its ports, its parameters by tab and
/// group, what it gives the operators below, and where the guide covers it.
fn node_md(
    set: Set,
    o: &serde_json::Value,
    extra: Option<&str>,
    seen_in: &[(String, String)],
    category_page: &str,
) -> String {
    let name = text(o, "name");
    let category = text(o, "category");
    let mut md = format!("# {name}\n\n");
    let _ = write!(
        md,
        "**Category:** [{category}]({category_page})\n\n{}\n\n",
        clean(text(o, "description"))
    );
    let (inputs, outputs) = (port_names(o, "inputs"), port_names(o, "outputs"));
    match set {
        Set::Scene => {
            md.push_str("## Inputs and outputs\n\n| Port | Direction |\n|---|---|\n");
            for i in &inputs {
                let _ = writeln!(md, "| {i} | Input |");
            }
            for i in &outputs {
                let _ = writeln!(md, "| {i} | Output |");
            }
            md.push('\n');
            if inputs.is_empty() {
                md.push_str("It has no inputs: it makes what it outputs.\n\n");
            }
        }
        Set::Ice => {
            // Each port: its name, its type, and what an unwired input takes.
            let ports = |key: &str| -> Vec<Vec<String>> {
                o.get(key)
                    .and_then(|x| x.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|p| p.as_array())
                            .map(|p| p.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect())
                            .collect()
                    })
                    .unwrap_or_default()
            };
            md.push_str("## Inputs and outputs\n\n");
            let ins = ports("inputs");
            if ins.is_empty() {
                md.push_str("It has no inputs.\n\n");
            } else {
                md.push_str("| Input | Type | Unwired, it takes |\n|---|---|---|\n");
                for p in &ins {
                    let v = p
                        .get(2)
                        .filter(|v| !v.is_empty())
                        .map(|v| format!("`{v}`"))
                        .unwrap_or_default();
                    let _ = writeln!(
                        md,
                        "| {} | {} | {v} |",
                        cell(&p[0]),
                        p.get(1).map(String::as_str).unwrap_or("")
                    );
                }
                md.push('\n');
            }
            md.push_str("| Output | Type |\n|---|---|\n");
            for p in ports("outputs") {
                let _ = writeln!(
                    md,
                    "| {} | {} |",
                    cell(&p[0]),
                    p.get(1).map(String::as_str).unwrap_or("")
                );
            }
            md.push('\n');
        }
    }
    if let Some(extra) = extra {
        md.push_str("## Details\n\n");
        md.push_str(extra.trim());
        md.push_str("\n\n");
    }
    let params: Vec<&serde_json::Value> = o
        .get("parameters")
        .and_then(|x| x.as_array())
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    let tabs_of = |p: &serde_json::Value| -> Vec<String> {
        p.get("tabs")
            .and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default()
    };
    // The Parameters tab, its own tabs and groups in the order drawn (an ICE
    // node's: everything but its name).
    let own: Vec<&&serde_json::Value> = params
        .iter()
        .filter(|p| match set {
            Set::Scene => tabs_of(p).first().map(String::as_str) == Some("Parameters"),
            Set::Ice => !(text(p, "label") == "Name" && clean(text(p, "group")) == name),
        })
        .collect();
    md.push_str(if set == Set::Scene {
        "## Parameters\n\n"
    } else {
        "## Settings\n\n"
    });
    let inner_tabs: Vec<(String, String)> = o
        .get("tabs")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .filter(|set| {
            set.get("above")
                .and_then(|a| a.as_array())
                .is_some_and(|a| !a.is_empty())
        })
        .flat_map(|set| {
            set.get("tabs")
                .and_then(|t| t.as_array())
                .into_iter()
                .flatten()
                .filter_map(|t| {
                    let t = t.as_array()?;
                    Some((t.first()?.as_str()?.to_string(), t.get(1)?.as_str()?.to_string()))
                })
                .collect::<Vec<_>>()
        })
        .collect();
    if !inner_tabs.is_empty() {
        md.push_str("Its parameters are in tabs:\n\n");
        for (t, h) in &inner_tabs {
            if h.is_empty() {
                let _ = writeln!(md, "- **{}**", tab_label(t));
            } else {
                let _ = writeln!(md, "- **{}**: {}", tab_label(t), cell(h));
            }
        }
        md.push('\n');
    }
    if own.is_empty() {
        md.push_str("None: it has nothing to set.\n\n");
    }
    let mut section = String::new();
    for p in &own {
        let tabs = tabs_of(p);
        let group = clean(text(p, "group"));
        let place = tabs
            .iter()
            .skip(1)
            .map(|t| tab_label(&clean(t)))
            .chain(std::iter::once(group.clone()))
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" › ");
        if place != section {
            section = place.clone();
            let heading = if section.is_empty() {
                "General".to_string()
            } else {
                section.clone()
            };
            let _ = write!(md, "\n### {heading}\n\n");
            let hint = text(p, "group_hint");
            if !hint.trim().is_empty() {
                let _ = write!(md, "{}\n\n", cell(hint).replace("<br>", " "));
            }
            md.push_str("| Parameter | Value | Default | Description |\n|---|---|---|---|\n");
        }
        let mut description = cell(text(p, "hint"));
        let when: Vec<String> = p
            .get("when")
            .and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        if !when.is_empty() {
            if !description.is_empty() {
                description.push_str("<br>");
            }
            let _ = write!(description, "*Shown with {}.*", when.join("; or with "));
        }
        let value = text(p, "value");
        let default = if value.is_empty() {
            String::new()
        } else {
            format!("`{}`", value.replace('`', "'"))
        };
        let _ = writeln!(
            md,
            "| **{}** | {} | {} | {} |",
            cell(text(p, "label")),
            cell(text(p, "kind")),
            default.replace('|', "\\|"),
            description
        );
    }
    // What it gives the operators below.
    let given: Vec<String> = params
        .iter()
        .filter(|p| tabs_of(p).first().map(String::as_str) == Some("Graph Variables"))
        .map(|p| text(p, "label").to_string())
        .filter(|l| l.starts_with('{'))
        .collect();
    if !given.is_empty() {
        md.push_str("\n## Graph variables it gives\n\n");
        let _ = writeln!(
            md,
            "The operators below it read these in their fields: {}.\n",
            given.iter().map(|g| format!("`{g}`")).collect::<Vec<_>>().join(", ")
        );
    }
    let on_prims = o
        .get("tabs")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
        .any(|set| set.to_string().contains("\"Prims Location\""));
    if set == Set::Scene {
        md.push_str("\n## Tabs\n\n");
        let _ = writeln!(
            md,
            "Parameters{}, Graph Variables. See [Every operator](../nodes.json#every-operator).\n",
            if on_prims {
                ", Prims Location (it works on the primitives listed there)"
            } else {
                ""
            }
        );
    } else {
        md.push('\n');
    }
    if !seen_in.is_empty() {
        md.push_str("## See also\n\n");
        for (title, source) in seen_in {
            let _ = writeln!(md, "- [{title}]({source})");
        }
        md.push('\n');
    }
    md
}

/// The contents, as a tree: each part's pages, those under a page folded
/// under it, open down to the page shown.
fn tree(pages: &[Page], at: usize, titles: &[String]) -> String {
    let mut open: HashSet<usize> = HashSet::new();
    let mut k = Some(at);
    while let Some(i) = k {
        open.insert(i);
        k = pages[i].parent;
    }
    let mut nav = String::new();
    let mut part: Option<&str> = None;
    let mut depth = 0usize;
    let close = |nav: &mut String, depth: &mut usize, to: usize| {
        while *depth > to {
            nav.push_str("</ul></details></li>");
            *depth -= 1;
        }
    };
    for (k, p) in pages.iter().enumerate() {
        if part != Some(p.part.as_str()) {
            if part.is_some() {
                close(&mut nav, &mut depth, 0);
                nav.push_str("</ul>");
            }
            part = Some(&p.part);
            if !p.part.is_empty() {
                let _ = write!(nav, "<p class=\"part\">{}</p>", escape(&p.part));
            }
            nav.push_str("<ul>");
        }
        close(&mut nav, &mut depth, p.depth);
        let here = if k == at {
            " class=\"here\" aria-current=\"page\""
        } else {
            ""
        };
        let link = format!("<a href=\"{}\"{here}>{}</a>", p.file, escape(&titles[k]));
        let has_children = pages.get(k + 1).is_some_and(|n| n.part == p.part && n.depth > p.depth);
        if has_children {
            let o = if open.contains(&k) { " open" } else { "" };
            let _ = write!(nav, "<li class=\"branch\"><details{o}><summary>{link}</summary><ul>");
            depth += 1;
        } else {
            let _ = write!(nav, "<li>{link}</li>");
        }
    }
    close(&mut nav, &mut depth, 0);
    nav.push_str("</ul>");
    nav
}

/// Where the page is: its part and the pages it is under.
fn crumbs(pages: &[Page], at: usize, titles: &[String]) -> String {
    let mut chain = vec![];
    let mut k = pages[at].parent;
    while let Some(i) = k {
        chain.push(i);
        k = pages[i].parent;
    }
    chain.reverse();
    let mut out = String::from("<nav class=\"crumbs\" aria-label=\"Where this page is\">");
    let _ = write!(out, "<a href=\"index.html\">Home</a>");
    if !pages[at].part.is_empty() && at > 0 {
        let _ = write!(out, "<span>{}</span>", escape(&pages[at].part));
    }
    for i in chain {
        let _ = write!(out, "<a href=\"{}\">{}</a>", pages[i].file, escape(&titles[i]));
    }
    out.push_str("</nav>");
    out
}

/// The page around a page's content.
fn frame(pages: &[Page], at: usize, made: &Made, titles: &[String]) -> String {
    let nav = tree(pages, at, titles);
    let crumbs = if at == 0 {
        String::new()
    } else {
        crumbs(pages, at, titles)
    };
    let mut toc = String::new();
    if made.headings.len() > 1 {
        toc.push_str("<p class=\"part\">On this page</p><ul>");
        for (level, id, text) in &made.headings {
            let _ = write!(
                toc,
                "<li class=\"h{level}\"><a href=\"#{id}\">{}</a></li>",
                escape(text)
            );
        }
        toc.push_str("</ul>");
    }

    let mut pager = String::new();
    if at > 0 {
        let p = &pages[at - 1];
        let _ = write!(
            pager,
            "<a class=\"prev\" href=\"{}\"><span>Previous</span>{}</a>",
            p.file,
            escape(&titles[at - 1])
        );
    }
    if let Some(p) = pages.get(at + 1) {
        let _ = write!(
            pager,
            "<a class=\"next\" href=\"{}\"><span>Next</span>{}</a>",
            p.file,
            escape(&titles[at + 1])
        );
    }

    let title = if at == 0 {
        "XMS | Imago Help".to_string()
    } else {
        format!("{} · XMS | Imago Help", made.title)
    };
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<link rel="stylesheet" href="style.css">
<link rel="icon" type="image/png" href="icon.png">
<script>try {{ var t = localStorage.getItem("imago-docs-theme"); if (t) document.documentElement.dataset.theme = t; }} catch (e) {{}}</script>
</head>
<body>
<header class="top">
  <button class="menu" type="button" aria-label="Contents">&#9776;</button>
  <a class="brand" href="index.html"><img class="icon" src="icon.png" alt=""><span class="mark">XMS | Imago</span><span class="sub">Help</span></a>
  <div class="find">
    <input id="search" type="search" placeholder="Search (press /)" autocomplete="off" aria-label="Search the documentation">
    <div id="results" hidden></div>
  </div>
  <button class="theme" type="button" aria-label="Night mode" title="Night mode">&#9790;</button>
</header>
<div class="layout">
  <nav class="side" aria-label="Contents">{nav}</nav>
  <main>
    {crumbs}
    <article>
{content}
    </article>
    <footer class="pager">{pager}</footer>
  </main>
  <aside class="toc" aria-label="On this page">{toc}</aside>
</div>
<script src="search-index.js"></script>
<script src="search.js"></script>
</body>
</html>
"#,
        title = escape(&title),
        content = made.html,
    )
}

/// The search's index, as a script setting `IMAGO_INDEX` (a page opened from
/// the disk cannot fetch a file): per section its page, the page's title, the
/// heading's anchor and words, and its text.
fn index(pages: &[Page], made: &[Made], titles: &[String]) -> String {
    let quote = |s: &str| {
        let mut q = String::with_capacity(s.len() + 2);
        q.push('"');
        for c in s.chars() {
            match c {
                '"' => q.push_str("\\\""),
                '\\' => q.push_str("\\\\"),
                '\n' | '\r' | '\t' => q.push(' '),
                '<' => q.push_str("\\u003c"),
                c if (c as u32) < 0x20 => {}
                c => q.push(c),
            }
        }
        q.push('"');
        q
    };
    let mut out = String::from("var IMAGO_INDEX = [\n");
    for ((p, m), title) in pages.iter().zip(made).zip(titles) {
        for (id, heading, text) in &m.sections {
            let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let _ = writeln!(
                out,
                "[{},{},{},{},{}],",
                quote(&p.file),
                quote(title),
                quote(id),
                quote(heading),
                quote(&text)
            );
        }
    }
    out.push_str("];\n");
    out
}

/// Make the pages from the repository at `root` into `out`, over what is
/// there (nothing else in it is removed). Pages made inside the repository
/// (`docs/html`) show the images where they are; see `build_standalone`.
pub fn build(root: &Path, out: &Path) -> std::io::Result<Built> {
    build_with(root, out, false)
}

/// `build`, every image copied beside the pages wherever they are made: for
/// the website, which has the pages and not the repository.
pub fn build_standalone(root: &Path, out: &Path) -> std::io::Result<Built> {
    build_with(root, out, true)
}

fn build_with(root: &Path, out: &Path, standalone: bool) -> std::io::Result<Built> {
    let refs = [operators(root, Set::Scene), operators(root, Set::Ice)];
    let pages = pages(root, &refs);
    let by_source: HashMap<String, String> = pages.iter().map(|p| (p.source.clone(), p.file.clone())).collect();
    std::fs::create_dir_all(out)?;
    let up = out
        .canonicalize()?
        .strip_prefix(root.canonicalize()?)
        .ok()
        .filter(|_| !standalone)
        .map(|inside| "../".repeat(inside.components().count()));
    let mut links = Links {
        by_source: &by_source,
        images: HashSet::new(),
        anchors: vec![],
        up,
    };
    let mut problems = vec![];
    let mut made = vec![];
    // The Markdown of every page: read, or made from the node reference.
    let mut sources: Vec<String> = vec![];
    for p in &pages {
        sources.push(match p.from {
            Source::File => std::fs::read_to_string(root.join(&p.source))?,
            _ => String::new(),
        });
    }
    for (k, p) in pages.iter().enumerate() {
        match &p.from {
            Source::File => {}
            Source::Nodes(set) => sources[k] = nodes_md(*set, &refs[*set as usize], &pages),
            Source::Category(set, c) => sources[k] = category_md(*set, c, &refs[*set as usize], &pages),
            Source::Node(set, n) => {
                let (set, ops) = (*set, &refs[*set as usize]);
                let o = &ops[*n];
                let name = text(o, "name");
                let others: Vec<&str> = ops.iter().map(|x| text(x, "name")).collect();
                // The guide's pages that cover it: at its heading when they
                // have one. Not the changelog: what changed is not how it
                // works.
                let seen_in: Vec<(String, String)> = pages
                    .iter()
                    .zip(&sources)
                    .enumerate()
                    .filter(|(i, (g, _))| {
                        *i > 0
                            && matches!(g.from, Source::File)
                            && !NOT_ABOUT.contains(&(name, g.source.as_str()))
                            && !matches!(g.part.as_str(), "For developers" | "Release notes")
                            && !matches!(g.source.as_str(), "XMS_CORE_OPS_SPEC.md" | "docs/dev/vocabulary.md")
                    })
                    .filter_map(|(_, (g, md))| {
                        let at = covers(md, name, &others)?;
                        let path = match g.source.strip_prefix("docs/") {
                            Some(rest) => format!("../../{rest}"),
                            None => format!("../../../{}", g.source),
                        };
                        Some(match at {
                            Some(id) => (
                                format!("{}: {}", g.title, heading_text(md, &id).unwrap_or_default()),
                                format!("{path}#{id}"),
                            ),
                            None => (g.title.clone(), path),
                        })
                    })
                    .collect();
                // None: where the guide covers its category (ICE graphs, for
                // an ICE node).
                let seen_in = if !seen_in.is_empty() {
                    seen_in
                } else if set == Set::Ice {
                    vec![("ICE graphs".to_string(), "../../ice.md".to_string())]
                } else {
                    CATEGORY_GUIDE
                        .iter()
                        .filter(|g| g.0 == text(o, "category"))
                        .map(|g| (g.1.to_string(), format!("../../{}", g.2)))
                        .collect()
                };
                let extra = std::fs::read_to_string(root.join(&p.source)).ok();
                let category = pages
                    .iter()
                    .find(|c| matches!(&c.from, Source::Category(s, x) if *s == set && x == text(o, "category")))
                    .map(|c| c.source.rsplit('/').next().unwrap_or("").to_string())
                    .unwrap_or_default();
                sources[k] = node_md(set, o, extra.as_deref(), &seen_in, &category);
            }
        }
    }
    for (p, md) in pages.iter().zip(&sources) {
        made.push(make(root, p, md, &mut links, &mut problems));
    }
    // The contents name a guide page as docs/README.md does, a reference page
    // by its first heading.
    let titles: Vec<String> = pages
        .iter()
        .zip(&made)
        .map(|(p, m)| {
            if p.title.is_empty() {
                m.title.clone()
            } else {
                p.title.clone()
            }
        })
        .collect();

    for (from, to, anchor) in &links.anchors {
        let Some(k) = pages.iter().position(|p| &p.file == to) else {
            continue;
        };
        let found =
            made[k].sections.iter().any(|s| &s.0 == anchor) || made[k].html.contains(&format!("id=\"{anchor}\""));
        if !found {
            problems.push(format!("{from}: no heading #{anchor} in {to}"));
        }
    }

    if !links.images.is_empty() {
        std::fs::create_dir_all(out.join("img"))?;
    }
    for (k, m) in made.iter().enumerate() {
        std::fs::write(out.join(&pages[k].file), frame(&pages, k, m, &titles))?;
    }
    std::fs::write(out.join("style.css"), STYLE)?;
    if root.join("assets/icon.png").is_file() {
        std::fs::copy(root.join("assets/icon.png"), out.join("icon.png"))?;
    }
    std::fs::write(out.join("search.js"), SEARCH)?;
    std::fs::write(out.join("search-index.js"), index(&pages, &made, &titles))?;
    for path in &links.images {
        let name = path.rsplit('/').next().unwrap_or(path);
        if root.join(path).is_file() {
            std::fs::copy(root.join(path), out.join("img").join(name))?;
        }
    }
    let fonts = root.join("site/fonts");
    for font in [
        "michroma-latin-400-normal.woff2",
        "archivo-narrow-latin-700-normal.woff2",
        // Anisette, for the name at the top, when a licensed copy is there:
        // it cannot be shipped, so the pages fall back to an installed one,
        // then to Michroma.
        "anisette.woff2",
        "anisette.otf",
    ] {
        if fonts.join(font).is_file() {
            std::fs::create_dir_all(out.join("fonts"))?;
            std::fs::copy(fonts.join(font), out.join("fonts").join(font))?;
        }
    }
    problems.sort();
    problems.dedup();
    Ok(Built {
        pages: pages.len(),
        problems,
    })
}

/// The repository's root: the nearest folder above `from` (or `from`) with
/// `docs/README.md` in it.
pub fn find_root(from: &Path) -> Option<std::path::PathBuf> {
    from.ancestors()
        .find(|d| d.join("docs/README.md").is_file() && d.join("README.md").is_file())
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_are_githubs() {
        let mut used = HashMap::new();
        assert_eq!(slug("Big stages: boxes first", &mut used), "big-stages-boxes-first");
        assert_eq!(
            slug("Set Variable: values for everything below", &mut used),
            "set-variable-values-for-everything-below"
        );
        assert_eq!(slug("`Geo` and mesh", &mut used), "geo-and-mesh");
        assert_eq!(slug("Lights", &mut used), "lights");
        assert_eq!(slug("Lights", &mut used), "lights-1");
    }

    #[test]
    fn links_are_found_from_their_folder() {
        assert_eq!(in_repository("docs", "../README.md").as_deref(), Some("README.md"));
        assert_eq!(in_repository("docs", "usd.md").as_deref(), Some("docs/usd.md"));
        assert_eq!(in_repository("", "docs/x.png").as_deref(), Some("docs/x.png"));
        assert_eq!(in_repository("", "../out.md"), None);
    }

    /// The repository's own documentation makes every page, each link and
    /// image leading somewhere.
    #[test]
    fn the_repositorys_documentation_builds_with_every_link_found() {
        let root = find_root(Path::new(env!("CARGO_MANIFEST_DIR"))).expect("the repository");
        let out = std::env::temp_dir().join("xms_docs_test");
        let built = build(&root, &out).unwrap();
        assert!(built.pages > 10, "{} pages", built.pages);
        assert!(built.problems.is_empty(), "{}", built.problems.join("\n"));
        let index = std::fs::read_to_string(out.join("index.html")).unwrap();
        assert!(index.contains("usd.html") && index.contains("operators.html"));
        // The node reference: its first page, a category's and an
        // operator's, each where the contents put it.
        let nodes = std::fs::read_to_string(out.join("node-reference.html")).unwrap();
        assert!(nodes.contains("node-cube.html") && nodes.contains("nodes-create.html"));
        let cube = std::fs::read_to_string(out.join("node-cube.html")).unwrap();
        assert!(cube.contains("id=\"parameters\"") && cube.contains("Primitive Location"));
        assert!(cube.contains("class=\"crumbs\"") && cube.contains("<details open>"));
        let get = std::fs::read_to_string(out.join("ice-node-get-data.html")).unwrap();
        assert!(get.contains("id=\"settings\"") && get.contains("Resample"));
        let usd = std::fs::read_to_string(out.join("usd.html")).unwrap();
        assert!(usd.contains("id=\"big-stages\""));
        assert!(usd.contains("<code>"), "code spans stay code");
        assert!(!usd.contains(".md\""), "links between the pages are to the pages");
        let interface = std::fs::read_to_string(out.join("interface.html")).unwrap();
        assert!(
            interface.contains("<a class=\"full\" href="),
            "a picture opens at full size"
        );
    }
}
