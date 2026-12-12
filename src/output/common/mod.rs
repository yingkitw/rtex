//! Shared helpers for multi-format document rendering.

use crate::math_formatter::MathFormatter;
use crate::parser::TexElement;

/// Document metadata extracted from parsed elements.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentMeta {
    pub title: Option<String>,
    pub author: Option<String>,
    pub date: Option<String>,
}

pub fn extract_metadata(elements: &[TexElement]) -> DocumentMeta {
    let mut meta = DocumentMeta::default();
    for element in elements {
        if let TexElement::Command { name, args } = element {
            match name.as_str() {
                "title" if !args.is_empty() => meta.title = Some(args[0].clone()),
                "author" if !args.is_empty() => meta.author = Some(args[0].clone()),
                "date" if !args.is_empty() => meta.date = Some(args[0].clone()),
                _ => {}
            }
        }
    }
    meta
}

/// Map common Babel language names to BCP-47 tags.
fn babel_language_tag(name: &str) -> Option<&'static str> {
    let normalized = name.trim().to_ascii_lowercase();
    Some(match normalized.as_str() {
        "english" | "ukenglish" | "british" | "canadian" | "australian" | "newzealand" => "en",
        "american" | "usenglish" => "en-US",
        "french" | "francais" | "acadian" | "canadien" => "fr",
        "german" | "ngerman" | "austrian" | "swissgerman" => "de",
        "spanish" | "spanish-mexico" => "es",
        "italian" => "it",
        "dutch" => "nl",
        "portuguese" | "portuges" => "pt",
        "brazil" | "brazilian" => "pt-BR",
        "russian" => "ru",
        "ukrainian" => "uk",
        "polish" => "pl",
        "czech" => "cs",
        "slovak" => "sk",
        "slovene" | "slovenian" => "sl",
        "croatian" => "hr",
        "serbian" | "serbianc" => "sr",
        "bulgarian" => "bg",
        "danish" => "da",
        "swedish" => "sv",
        "norsk" | "norwegian" => "nb",
        "nynorsk" => "nn",
        "finnish" => "fi",
        "hungarian" | "magyar" => "hu",
        "romanian" => "ro",
        "greek" => "el",
        "turkish" => "tr",
        "japanese" => "ja",
        "chinese" | "pinyin" => "zh",
        "korean" => "ko",
        "arabic" | "arabic-algol" => "ar",
        "hebrew" => "he",
        "thai" => "th",
        "vietnamese" => "vi",
        "indonesian" | "bahasa" | "bahasai" => "id",
        "welsh" => "cy",
        "irish" | "irishgaelic" => "ga",
        _ => return None,
    })
}

/// Detect the document language from `\usepackage[<lang>]{babel}` in the preamble.
///
/// Returns the first recognized Babel language option mapped to a BCP-47 tag.
/// `\usepackage{babel}` without options, unrecognized options (e.g. `utf8`),
/// and other packages return `None`.
pub fn detect_babel_language(tex: &str) -> Option<String> {
    let preamble = tex.split("\\begin{document}").next().unwrap_or(tex);
    let mut search_from = 0usize;
    while let Some(rel) = preamble[search_from..].find("\\usepackage") {
        let start = search_from + rel;
        let after = preamble[start + "\\usepackage".len()..].trim_start();
        let (options, rest) = match after.strip_prefix('[') {
            Some(stripped) => match stripped.find(']') {
                Some(end) => (Some(&stripped[..end]), &stripped[end + 1..]),
                None => (None, stripped),
            },
            None => (None, after),
        };
        let packages = match rest.trim_start().strip_prefix('{') {
            Some(stripped) => match stripped.find('}') {
                Some(end) => &stripped[..end],
                None => stripped,
            },
            None => "",
        };
        if packages
            .split(',')
            .any(|p| p.trim().eq_ignore_ascii_case("babel"))
            && let Some(opts) = options
        {
            for opt in opts.split(',') {
                if let Some(tag) = babel_language_tag(opt) {
                    return Some(tag.to_string());
                }
            }
        }
        search_from = start + "\\usepackage".len();
    }
    None
}

/// Scan for `\tolerance=<number>` register assignments and return the last
/// value in TeX badness units (typically 0–10000). Later assignments win,
/// matching TeX's sequential evaluation closely enough for document-wide
/// layout. Like [`detect_babel_language`] this is a raw-source scan (the
/// parser consumes register assignments silently); comments/verbatim are
/// not excluded. Returns `None` when no assignment parses.
pub fn detect_tolerance(tex: &str) -> Option<f32> {
    const NEEDLE: &str = "\\tolerance";
    let bytes = tex.as_bytes();
    let mut result = None;
    let mut search_from = 0usize;
    while let Some(rel) = tex[search_from..].find(NEEDLE) {
        let start = search_from + rel;
        let after = start + NEEDLE.len();
        // Word boundary: `\toleranceX` is a different command.
        if tex[after..]
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic())
        {
            search_from = after;
            continue;
        }
        let mut i = after;
        while i < bytes.len() && bytes[i] == b' ' {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i] == b' ' {
                i += 1;
            }
        }
        let num_start = i;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
            i += 1;
        }
        if i > num_start
            && let Ok(v) = tex[num_start..i].parse::<f32>()
            && v.is_finite()
            && v >= 0.0
        {
            result = Some(v);
        }
        search_from = after;
    }
    result
}

pub fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn escape_xml(text: &str) -> String {
    escape_html(text)
}

pub fn format_math_inline(math: &str) -> String {
    MathFormatter::format(math)
}

pub fn format_math_display(math: &str) -> String {
    MathFormatter::format(math)
}

mod plain_text;
mod render_html;

pub use plain_text::plain_text_from_elements;
pub use render_html::render_elements_html;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::TexElement;

    #[test]
    fn test_escape_html_basic() {
        assert_eq!(escape_html("hello"), "hello");
        assert_eq!(escape_html("a & b"), "a &amp; b");
        assert_eq!(escape_html("a < b > c"), "a &lt; b &gt; c");
        assert_eq!(escape_html("\"quote\""), "&quot;quote&quot;");
        assert_eq!(escape_html("it's"), "it&#39;s");
    }

    #[test]
    fn test_escape_html_empty() {
        assert_eq!(escape_html(""), "");
    }

    #[test]
    fn test_escape_xml_same_as_html() {
        assert_eq!(escape_xml("a & b"), "a &amp; b");
    }

    #[test]
    fn test_detect_tolerance_forms() {
        assert_eq!(detect_tolerance("\\tolerance=200"), Some(200.0));
        assert_eq!(detect_tolerance("\\tolerance 500"), Some(500.0));
        assert_eq!(detect_tolerance("\\tolerance = 300"), Some(300.0));
        assert_eq!(detect_tolerance("\\tolerance-50"), None);
        assert_eq!(detect_tolerance("no assignment"), None);
        // \pretolerance must not match \tolerance.
        assert_eq!(detect_tolerance("\\pretolerance=100"), None);
        // Last assignment wins.
        assert_eq!(
            detect_tolerance("\\tolerance=100 text \\tolerance=400"),
            Some(400.0)
        );
        // Word boundary: \toleranceX is a different command.
        assert_eq!(detect_tolerance("\\tolerancefoo=9"), None);
    }

    #[test]
    fn test_detect_babel_language_basic() {
        let tex = r#"\documentclass{article}
\usepackage[french]{babel}
\begin{document}
Bonjour.
\end{document}
"#;
        assert_eq!(detect_babel_language(tex), Some("fr".to_string()));
    }

    #[test]
    fn test_detect_babel_language_ignores_other_packages() {
        let tex = r#"\documentclass{article}
\usepackage[utf8]{inputenc}
\usepackage{amsmath,graphicx}
\begin{document}
Hi.
\end{document}
"#;
        assert_eq!(detect_babel_language(tex), None);
    }

    #[test]
    fn test_detect_babel_language_babel_without_options() {
        let tex = r#"\usepackage{babel}
\begin{document}
Hi.
\end{document}
"#;
        assert_eq!(detect_babel_language(tex), None);
    }

    #[test]
    fn test_detect_babel_language_first_recognized_option_wins() {
        let tex = r#"\usepackage[T1,ngerman]{babel}
\begin{document}
Hi.
\end{document}
"#;
        assert_eq!(detect_babel_language(tex), Some("de".to_string()));
    }

    #[test]
    fn test_detect_babel_language_unrecognized_option_is_none() {
        let tex = r#"\usepackage[T1]{babel}
\begin{document}
Hi.
\end{document}
"#;
        assert_eq!(detect_babel_language(tex), None);
    }

    #[test]
    fn test_detect_babel_language_ignores_body() {
        let tex = r#"\documentclass{article}
\begin{document}
\usepackage[french]{babel}
\end{document}
"#;
        assert_eq!(detect_babel_language(tex), None);
    }

    #[test]
    fn test_detect_babel_language_multiline_options() {
        let tex = "\\documentclass{article}\n\\usepackage\n  [french]\n  {babel}\n\\begin{document}\nHi.\n\\end{document}\n";
        assert_eq!(detect_babel_language(tex), Some("fr".to_string()));
    }

    #[test]
    fn test_extract_metadata_full() {
        let elements = vec![
            TexElement::Command {
                name: "title".into(),
                args: vec!["My Doc".into()],
            },
            TexElement::Command {
                name: "author".into(),
                args: vec!["Alice".into()],
            },
            TexElement::Command {
                name: "date".into(),
                args: vec!["2024".into()],
            },
        ];
        let meta = extract_metadata(&elements);
        assert_eq!(meta.title, Some("My Doc".to_string()));
        assert_eq!(meta.author, Some("Alice".to_string()));
        assert_eq!(meta.date, Some("2024".to_string()));
    }

    #[test]
    fn test_extract_metadata_empty() {
        let meta = extract_metadata(&[]);
        assert_eq!(meta.title, None);
        assert_eq!(meta.author, None);
        assert_eq!(meta.date, None);
    }

    #[test]
    fn test_extract_metadata_partial() {
        let elements = vec![TexElement::Command {
            name: "title".into(),
            args: vec!["T".into()],
        }];
        let meta = extract_metadata(&elements);
        assert_eq!(meta.title, Some("T".to_string()));
        assert_eq!(meta.author, None);
    }

    #[test]
    fn test_format_math_inline_greek() {
        let result = format_math_inline("\\alpha + \\beta");
        assert_eq!(result, "α + β");
    }

    #[test]
    fn test_format_math_inline_plain() {
        assert_eq!(format_math_inline("x + y"), "x + y");
    }

    #[test]
    fn test_plain_text_simple() {
        let elements = vec![
            TexElement::Text("Hello ".into()),
            TexElement::Text("world".into()),
        ];
        assert_eq!(plain_text_from_elements(&elements), "Hello world");
    }

    #[test]
    fn test_plain_text_with_section() {
        let elements = vec![
            TexElement::Section {
                level: 1,
                title: "Intro".into(),
            },
            TexElement::Text("Body text".into()),
        ];
        let result = plain_text_from_elements(&elements);
        assert!(result.contains("Intro"));
        assert!(result.contains("Body text"));
    }

    #[test]
    fn test_plain_text_with_math() {
        let elements = vec![TexElement::MathInline("\\alpha".into())];
        let result = plain_text_from_elements(&elements);
        assert!(result.contains('α'));
    }

    #[test]
    fn test_plain_text_with_citation() {
        let elements = vec![TexElement::Citation {
            keys: vec!["smith2020".into(), "jones2021".into()],
            kind: "cite".to_string(),
        }];
        let result = plain_text_from_elements(&elements);
        assert!(result.contains("smith2020"));
        assert!(result.contains("jones2021"));
    }

    #[test]
    fn test_plain_text_empty() {
        assert_eq!(plain_text_from_elements(&[]), "");
    }

    #[test]
    fn test_plain_text_with_line_break() {
        let elements = vec![
            TexElement::Text("Line 1".into()),
            TexElement::LineBreak,
            TexElement::Text("Line 2".into()),
        ];
        let result = plain_text_from_elements(&elements);
        assert!(result.contains("Line 1"));
        assert!(result.contains("Line 2"));
        assert!(result.contains('\n'));
    }

    #[test]
    fn plain_text_spacing_inserts_space() {
        // Regression: \, \: \; \  \quad \qquad were dropped by the
        // plain-text path (used by DOCX), concatenating adjacent words.
        for cmd in [
            "comma",
            "semicolon",
            "colon",
            "control_space",
            "quad",
            "qquad",
        ] {
            let elements = vec![
                TexElement::Text("Hello".into()),
                TexElement::Command {
                    name: cmd.into(),
                    args: vec![],
                },
                TexElement::Text("World".into()),
            ];
            let result = plain_text_from_elements(&elements);
            assert!(
                result.contains(' '),
                "{cmd}: expected a space, got {result:?}"
            );
            assert!(
                !result.contains("HelloWorld"),
                "{cmd}: words should not be concatenated, got {result:?}"
            );
        }
    }

    #[test]
    fn html_text_mode_spacing_inserts_space() {
        // Regression: \, \: \; \  produced no output in HTML, concatenating
        // surrounding words.
        for cmd in ["comma", "semicolon", "colon", "control_space"] {
            let mut out = String::new();
            super::render_html::render_command_html(cmd, &[], &mut out);
            assert_eq!(out, "\u{2009}", "{cmd}: expected thin space");
        }
        let mut out = String::new();
        super::render_html::render_command_html("quad", &[], &mut out);
        assert_eq!(out, " ");
        let mut out = String::new();
        super::render_html::render_command_html("bang", &[], &mut out);
        assert_eq!(out, "", "bang should be a no-op");
    }
}
