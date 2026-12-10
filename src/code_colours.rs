//! Colours for code, as a code editor gives them: ISL in snippets, Python in
//! the Script Editor. One forgiving pass over the text: half-typed code is the
//! usual case, so nothing here is an error (a string left open runs to the end
//! of its line, a comment left open to the end of the text). `layout` gives a
//! `TextEdit` the colours, through its `layouter`.

use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Isl,
    Python,
}

/// What a run of characters is. Text in none of these is plain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Keyword,
    Type,
    Number,
    Str,
    Comment,
    /// ISL's `@P`, Python's `@decorator`
    Attribute,
    /// A name called, or being defined: `noise(`, `def build`
    Call,
}

/// The words ISL's parser reads as keywords (`xms_ice::lang::parse`).
const ISL_KEYWORDS: [&str; 7] = ["snippet", "output", "if", "else", "for", "while", "return"];
/// ISL's types (`xms_ice::lang::parse::Type::of`).
const ISL_TYPES: [&str; 13] = [
    "int", "float", "point", "vector", "normal", "color", "vector2", "vector4", "quat", "matrix", "string", "geometry",
    "void",
];
const PYTHON_KEYWORDS: [&str; 38] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
    "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal",
    "not", "or", "pass", "raise", "return", "try", "while", "with", "yield", "match", "case", "self",
];
const PYTHON_TYPES: [&str; 9] = ["int", "float", "str", "bool", "list", "dict", "tuple", "set", "bytes"];

/// The coloured runs of `text`, in order, as byte ranges.
pub fn spans(text: &str, lang: Lang) -> Vec<(Range<usize>, Kind)> {
    let b = text.as_bytes();
    let python = lang == Lang::Python;
    let mut out = vec![];
    // After `def`, `class` or `snippet`: what the next name is
    let mut naming: Option<Kind> = None;
    let mut i = 0;
    while i < b.len() {
        let start = i;
        let rest = &text[i..];
        let c = b[i];
        let kind = if (python && c == b'#') || (!python && rest.starts_with("//")) {
            i = line_end(b, i);
            Some(Kind::Comment)
        } else if !python && rest.starts_with("/*") {
            i = rest[2..].find("*/").map_or(b.len(), |k| i + 2 + k + 2);
            Some(Kind::Comment)
        } else if c == b'"' || (python && c == b'\'') {
            i = string_end(text, i, python);
            Some(Kind::Str)
        } else if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) {
            i = number_end(b, i);
            Some(Kind::Number)
        } else if c == b'@' && (!python || text[line_start(b, i)..i].trim().is_empty()) {
            i = word_end(text, i + 1);
            // `@intrinsic:name`, `@xms.callback`
            while b.get(i) == Some(if python { &b'.' } else { &b':' }) {
                i = word_end(text, i + 1);
            }
            Some(Kind::Attribute)
        } else if c == b'_' || rest.chars().next().is_some_and(char::is_alphabetic) {
            i = word_end(text, i);
            let word = &text[start..i];
            if python && matches!(b.get(i), Some(b'"' | b'\'')) && is_string_prefix(word) {
                i = string_end(text, i, python);
                Some(Kind::Str)
            } else if let Some(k) = naming.take() {
                Some(k)
            } else if (if python {
                &PYTHON_KEYWORDS[..]
            } else {
                &ISL_KEYWORDS[..]
            })
            .contains(&word)
            {
                naming = match word {
                    "def" | "snippet" => Some(Kind::Call),
                    "class" => Some(Kind::Type),
                    _ => None,
                };
                Some(Kind::Keyword)
            } else if (if python { &PYTHON_TYPES[..] } else { &ISL_TYPES[..] }).contains(&word) {
                Some(Kind::Type)
            } else if text[i..].trim_start().starts_with('(') {
                Some(Kind::Call)
            } else {
                None
            }
        } else {
            i += rest.chars().next().map_or(1, char::len_utf8);
            if !c.is_ascii_whitespace() {
                naming = None;
            }
            None
        };
        if let Some(kind) = kind {
            out.push((start..i, kind));
        }
    }
    out
}

fn line_start(b: &[u8], i: usize) -> usize {
    b[..i].iter().rposition(|&c| c == b'\n').map_or(0, |k| k + 1)
}

fn line_end(b: &[u8], i: usize) -> usize {
    b[i..].iter().position(|&c| c == b'\n').map_or(b.len(), |k| i + k)
}

fn word_end(text: &str, i: usize) -> usize {
    text[i..]
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .map_or(text.len(), |k| i + k)
}

/// Python's `r"…"`, `f'…'`, `rb"…"`…
fn is_string_prefix(word: &str) -> bool {
    matches!(
        word.to_ascii_lowercase().as_str(),
        "r" | "b" | "f" | "u" | "rb" | "br" | "fr" | "rf"
    )
}

/// The end of the string opening at `i`: past its closing quote, or the end of
/// its line when it is left open. Python's triple quotes span lines.
fn string_end(text: &str, i: usize, python: bool) -> usize {
    let b = text.as_bytes();
    let quote = b[i];
    if python {
        let triple = if quote == b'"' { "\"\"\"" } else { "'''" };
        if text[i..].starts_with(triple) {
            return text[i + 3..].find(triple).map_or(b.len(), |k| i + 3 + k + 3);
        }
    }
    let mut j = i + 1;
    while let Some(&c) = b.get(j) {
        match c {
            b'\\' => j += 2,
            b'\n' => return j,
            _ if c == quote => return j + 1,
            _ => j += 1,
        }
    }
    b.len()
}

/// `12`, `0.5`, `.5`, `1e-3`, `0xff`, `1_000`, `2.0f`
fn number_end(b: &[u8], mut i: usize) -> usize {
    let hex = b[i..].starts_with(b"0x") || b[i..].starts_with(b"0X");
    while let Some(&c) = b.get(i) {
        let sign = matches!(c, b'+' | b'-') && !hex && matches!(b[i - 1], b'e' | b'E');
        if c.is_ascii_alphanumeric() || c == b'.' || c == b'_' || sign {
            i += 1;
        } else {
            break;
        }
    }
    i
}

/// A kind's colour: VS Code's Dark+ on a dark field, Light+ on a light one.
fn colour(kind: Kind, dark: bool) -> egui::Color32 {
    let (d, l) = match kind {
        Kind::Keyword => (0x569cd6, 0x0000ff),
        Kind::Type => (0x4ec9b0, 0x267f99),
        Kind::Number => (0xb5cea8, 0x098658),
        Kind::Str => (0xce9178, 0xa31515),
        Kind::Comment => (0x6a9955, 0x008000),
        Kind::Attribute => (0x9cdcfe, 0x001080),
        Kind::Call => (0xdcdcaa, 0x795e26),
    };
    let [_, r, g, b] = u32::to_be_bytes(if dark { d } else { l });
    egui::Color32::from_rgb(r, g, b)
}

/// `text` laid out in `font`, coloured as `lang`, for a `TextEdit`'s
/// `layouter`. Line `underline` (from 1), when given, is underlined in the
/// error colour: where the code does not parse.
pub fn layout(
    ui: &egui::Ui,
    text: &str,
    lang: Lang,
    font: egui::FontId,
    wrap_width: f32,
    underline: Option<u32>,
) -> Arc<egui::Galley> {
    let visuals = ui.visuals();
    let field = visuals.extreme_bg_color;
    let dark = u16::from(field.r()) + u16::from(field.g()) + u16::from(field.b()) < 3 * 128;
    let plain = egui::TextFormat::simple(font, visuals.text_color());
    let error = underline.and_then(|line| {
        let start = text
            .split_inclusive('\n')
            .take((line as usize).saturating_sub(1))
            .map(str::len)
            .sum::<usize>();
        (start < text.len()).then(|| start..line_end(text.as_bytes(), start))
    });
    let stroke = egui::Stroke::new(1.5, visuals.error_fg_color);
    let mut job = egui::text::LayoutJob::default();
    // Each run, split where it meets the underlined line
    let mut push = |range: Range<usize>, format: &egui::TextFormat| {
        let cuts = error.as_ref().map_or([range.start; 2], |e| {
            [e.start, e.end].map(|k| k.clamp(range.start, range.end))
        });
        for (k, part) in [range.start..cuts[0], cuts[0]..cuts[1], cuts[1]..range.end]
            .into_iter()
            .enumerate()
        {
            if !part.is_empty() {
                let underline = if k == 1 { stroke } else { egui::Stroke::NONE };
                job.append(
                    &text[part],
                    0.0,
                    egui::TextFormat {
                        underline,
                        ..format.clone()
                    },
                );
            }
        }
    };
    let mut at = 0;
    for (range, kind) in spans(text, lang) {
        push(at..range.start, &plain);
        let format = egui::TextFormat {
            color: colour(kind, dark),
            italics: kind == Kind::Comment,
            ..plain.clone()
        };
        at = range.end;
        push(range, &format);
    }
    push(at..text.len(), &plain);
    job.wrap.max_width = wrap_width;
    ui.ctx().fonts_mut(|f| f.layout_job(job))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coloured(text: &str, lang: Lang) -> Vec<(&str, Kind)> {
        spans(text, lang).into_iter().map(|(r, k)| (&text[r], k)).collect()
    }

    #[test]
    fn isl_reads_as_a_code_editor_colours_it() {
        let text = "snippet inflate (float amount = 0.1 [[ string label = \"Amount\" ]])\n\
                    { @P += normalize(@N) * amount * 1e-3; // push\n @intrinsic:ptnum; /* left open";
        assert_eq!(
            coloured(text, Lang::Isl),
            [
                ("snippet", Kind::Keyword),
                ("inflate", Kind::Call),
                ("float", Kind::Type),
                ("0.1", Kind::Number),
                ("string", Kind::Type),
                ("\"Amount\"", Kind::Str),
                ("@P", Kind::Attribute),
                ("normalize", Kind::Call),
                ("@N", Kind::Attribute),
                ("1e-3", Kind::Number),
                ("// push", Kind::Comment),
                ("@intrinsic:ptnum", Kind::Attribute),
                ("/* left open", Kind::Comment),
            ]
        );
    }

    #[test]
    fn python_reads_as_a_code_editor_colours_it() {
        let text = "@xms.callback\ndef build(n: int):\n    a @ b  # matmul\n    \
                    cube = xms.node(\"/\").create_node(f'Cube{n}')\n    s = '''two\nlines'''\nclass Rig: pass";
        assert_eq!(
            coloured(text, Lang::Python),
            [
                ("@xms.callback", Kind::Attribute),
                ("def", Kind::Keyword),
                ("build", Kind::Call),
                ("int", Kind::Type),
                ("# matmul", Kind::Comment),
                ("node", Kind::Call),
                ("\"/\"", Kind::Str),
                ("create_node", Kind::Call),
                ("f'Cube{n}'", Kind::Str),
                ("'''two\nlines'''", Kind::Str),
                ("class", Kind::Keyword),
                ("Rig", Kind::Type),
                ("pass", Kind::Keyword),
            ]
        );
    }

    #[test]
    fn open_strings_stop_at_their_line_and_nothing_breaks_on_odd_text() {
        assert_eq!(coloured("x = \"open\ny = 1", Lang::Python)[0], ("\"open", Kind::Str));
        for text in ["", "@", "\"", "'''", "/*", "0x", "1e", "é = ü(", "→ x", "\\", "\"\\"] {
            spans(text, Lang::Isl);
            spans(text, Lang::Python);
        }
    }
}
