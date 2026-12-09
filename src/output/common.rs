//! Shared helpers for multi-format document rendering.

use crate::math_formatter::MathFormatter;
use crate::parser::{BibEntry, TexElement};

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

pub fn render_elements_html(elements: &[TexElement], out: &mut String) {
    for element in elements {
        render_element_html(element, out);
    }
}

pub fn render_element_html(element: &TexElement, out: &mut String) {
    match element {
        TexElement::Text(text) => out.push_str(&escape_html(text)),
        TexElement::Command { name, args } => render_command_html(name, args, out),
        TexElement::Section { level, title } => {
            let tag = match level {
                0 | 6 => "h1",
                1 => "h2",
                2 => "h3",
                3 => "h4",
                4 => "h5",
                _ => "h6",
            };
            out.push_str(&format!("<{tag}>{}</{tag}>\n", escape_html(title)));
        }
        TexElement::Paragraph => out.push_str("<p></p>\n"),
        TexElement::MathInline(math) => {
            let mathml = crate::math::mathml::inline_mathml(math);
            let fallback = escape_html(&format_math_inline(math));
            out.push_str(&mathml);
            out.push_str("<span class=\"math inline\" aria-hidden=\"true\">");
            out.push_str(&fallback);
            out.push_str("</span>");
        }
        TexElement::MathDisplay(math) => {
            let mathml = crate::math::mathml::display_mathml(math);
            let fallback = escape_html(&format_math_display(math));
            out.push_str(&mathml);
            out.push_str("<div class=\"math display\" aria-hidden=\"true\">");
            out.push_str(&fallback);
            out.push_str("</div>\n");
        }
        TexElement::MathLines { lines, .. } => {
            out.push_str("<div class=\"math display multi\">");
            for (idx, line) in lines.iter().enumerate() {
                if idx > 0 {
                    out.push_str("<br />");
                }
                let mathml = crate::math::mathml::display_mathml(line);
                let fallback = escape_html(&format_math_display(line));
                out.push_str(&mathml);
                out.push_str("<span aria-hidden=\"true\">");
                out.push_str(&fallback);
                out.push_str("</span>");
            }
            out.push_str("</div>\n");
        }
        TexElement::ItemList {
            ordered,
            labels,
            items,
        } => {
            let tag = if *ordered { "ol" } else { "ul" };
            out.push_str(&format!("<{tag}>\n"));
            for (idx, item) in items.iter().enumerate() {
                out.push_str("<li>");
                if let Some(label) = labels.get(idx).and_then(|l| l.as_ref()) {
                    out.push_str(&format!(
                        "<span class=\"label\">{}</span> ",
                        escape_html(label)
                    ));
                }
                render_elements_html(item, out);
                out.push_str("</li>\n");
            }
            out.push_str(&format!("</{tag}>\n"));
        }
        TexElement::DescriptionList { items } => {
            out.push_str("<dl>\n");
            for item in items {
                if !item.term.is_empty() {
                    out.push_str(&format!("<dt>{}</dt>\n", escape_html(&item.term)));
                }
                out.push_str("<dd>");
                render_elements_html(&item.body, out);
                out.push_str("</dd>\n");
            }
            out.push_str("</dl>\n");
        }
        TexElement::Theorem { kind, title, body } => {
            let mut heading = kind[..1].to_uppercase() + &kind[1..];
            if let Some(t) = title {
                heading.push_str(&format!(" ({})", t));
            }
            out.push_str(&format!(
                "<section class=\"theorem\"><h3 class=\"theorem-heading\">{}</h3>",
                escape_html(&heading)
            ));
            render_elements_html(body, out);
            out.push_str("</section>\n");
        }
        TexElement::CodeBlock(code) => {
            out.push_str("<pre><code>");
            out.push_str(&escape_html(code));
            out.push_str("</code></pre>\n");
        }
        TexElement::Image {
            path,
            width,
            height,
        } => {
            let mut attrs = format!(
                "src=\"{}\" alt=\"{}\"",
                escape_html(path),
                escape_html(path)
            );
            if let Some(w) = width {
                attrs.push_str(&format!(" width=\"{}\"", escape_html(w)));
            }
            if let Some(h) = height {
                attrs.push_str(&format!(" height=\"{}\"", escape_html(h)));
            }
            out.push_str(&format!("<img {attrs} />\n"));
        }
        TexElement::Table(table) => render_table_html(table, out),
        TexElement::ColoredText { color, text } => {
            out.push_str(&format!(
                "<span style=\"color:{}\">{}</span>",
                escape_html(color),
                escape_html(text)
            ));
        }
        TexElement::Citation { keys, kind } => {
            let joined = escape_html(&keys.join(", "));
            match kind.as_str() {
                "nocite" => {}
                "parencite" => out.push_str(&format!("({joined})")),
                "footcite" => {
                    out.push_str("<sup class=\"footnote\">");
                    out.push_str(&joined);
                    out.push_str("</sup>");
                }
                "fnotecite" => {
                    out.push_str("<sup class=\"footnote\">");
                    out.push_str(&joined);
                    out.push_str("</sup>");
                }
                "citeauthor" | "citeauthor*" => out.push_str(&joined),
                "citeyear" | "citeyear*" => out.push_str(&joined),
                "citetitle" => out.push_str(&joined),
                "fullcite" => out.push_str(&joined),
                "autocite" | "autocite*" | "smartcite" => out.push_str(&format!("({joined})")),
                "notecite" => out.push_str(&joined),
                "supercite" => {
                    out.push_str("<sup>");
                    out.push_str(&joined);
                    out.push_str("</sup>");
                }
                "volcite" => out.push_str(&joined),
                "cite*" => out.push_str(&format!("[{joined}]")),
                _ => out.push_str(&format!("[{joined}]")),
            }
        }
        TexElement::Bibliography { entries } => render_bibliography_html(entries, out),
        TexElement::Label { key } => {
            out.push_str(&format!("<span id=\"{}\"></span>", escape_html(key)));
        }
        TexElement::Ref { key } => out.push_str(&escape_html(key)),
        TexElement::PageRef { key } => {
            out.push_str(&format!("page {}", escape_html(key)));
        }
        TexElement::Center(content) => {
            out.push_str("<div class=\"center\">");
            render_elements_html(content, out);
            out.push_str("</div>\n");
        }
        TexElement::TableOfContents => {
            out.push_str("<nav class=\"toc\"><em>Table of Contents</em></nav>\n")
        }
        TexElement::ListOfFigures => {
            out.push_str("<section class=\"lof\"><em>List of Figures</em></section>\n")
        }
        TexElement::ListOfTables => {
            out.push_str("<section class=\"lot\"><em>List of Tables</em></section>\n")
        }
        TexElement::Footnote { text } => {
            out.push_str("<sup class=\"footnote\">");
            out.push_str(&escape_html(text));
            out.push_str("</sup>");
        }
        TexElement::Caption { text } => {
            out.push_str("<figcaption>");
            out.push_str(&escape_html(text));
            out.push_str("</figcaption>\n");
        }
        TexElement::Quote(content) => {
            out.push_str("<blockquote>");
            render_elements_html(content, out);
            out.push_str("</blockquote>\n");
        }
        TexElement::Abstract(content) => {
            out.push_str("<section class=\"abstract\"><h2>Abstract</h2>");
            render_elements_html(content, out);
            out.push_str("</section>\n");
        }
        TexElement::LineBreak => out.push_str("<br />\n"),
        TexElement::FlushLeft(content) => {
            out.push_str("<div style=\"text-align:left\">");
            render_elements_html(content, out);
            out.push_str("</div>\n");
        }
        TexElement::FlushRight(content) => {
            out.push_str("<div style=\"text-align:right\">");
            render_elements_html(content, out);
            out.push_str("</div>\n");
        }
    }
}

fn render_command_html(name: &str, args: &[String], out: &mut String) {
    match name {
        // Document metadata commands are surfaced via the <header> block
        // emitted by `render_elements_html`. Skip them in body output so
        // they don't appear twice.
        "title" | "author" | "date" => (),
        "textbf" | "bf" if !args.is_empty() => {
            out.push_str("<strong>");
            out.push_str(&escape_html(&args[0]));
            out.push_str("</strong>");
        }
        "textit" | "it" | "emph" if !args.is_empty() => {
            out.push_str("<em>");
            out.push_str(&escape_html(&args[0]));
            out.push_str("</em>");
        }
        "texttt" | "tt" if !args.is_empty() => {
            out.push_str("<code>");
            out.push_str(&escape_html(&args[0]));
            out.push_str("</code>");
        }
        "underline" if !args.is_empty() => {
            out.push_str("<u>");
            out.push_str(&escape_html(&args[0]));
            out.push_str("</u>");
        }
        "url" if !args.is_empty() => {
            let url = &args[0];
            out.push_str(&format!(
                "<a href=\"{}\">{}</a>",
                escape_html(url),
                escape_html(url)
            ));
        }
        "href" if args.len() >= 2 => {
            let url = &args[0];
            let text = &args[1];
            out.push_str(&format!(
                "<a href=\"{}\">{}</a>",
                escape_html(url),
                escape_html(text)
            ));
        }
        "newline" | "linebreak" => out.push_str("<br />\n"),
        "hfill" | "fill" => out.push_str("<span class=\"hfill\"></span>"),
        "hrulefill" => out.push_str("<hr />\n"),
        "dotfill" => out.push_str("<span class=\"dotfill\">…</span>"),
        "strut" | "mathstrut" => {}
        "textsc" if !args.is_empty() => {
            out.push_str("<span style=\"font-variant:small-caps\">");
            out.push_str(&escape_html(&args[0]));
            out.push_str("</span>");
        }
        "textrm" | "textnormal" if !args.is_empty() => {
            out.push_str("<span style=\"font-family:serif\">");
            out.push_str(&escape_html(&args[0]));
            out.push_str("</span>");
        }
        "textsf" if !args.is_empty() => {
            out.push_str("<span style=\"font-family:sans-serif\">");
            out.push_str(&escape_html(&args[0]));
            out.push_str("</span>");
        }
        "textsl" | "textit" | "emph" | "it" if !args.is_empty() => {
            out.push_str("<em>");
            out.push_str(&escape_html(&args[0]));
            out.push_str("</em>");
        }
        "textup" | "textmd" | "textrm" | "textnormal" if !args.is_empty() => {
            out.push_str(&escape_html(&args[0]));
        }
        "sout" if !args.is_empty() => {
            out.push_str("<s>");
            out.push_str(&escape_html(&args[0]));
            out.push_str("</s>");
        }
        "text" | "ensuremath" | "mbox" | "makebox" | "parbox" if !args.is_empty() => {
            out.push_str(&escape_html(&args[0]));
        }
        "enquote" if !args.is_empty() => {
            out.push_str("&ldquo;");
            out.push_str(&escape_html(&args[0]));
            out.push_str("&rdquo;");
        }
        "overline" if !args.is_empty() => {
            out.push_str("<span style=\"text-decoration:overline\">");
            out.push_str(&escape_html(&args[0]));
            out.push_str("</span>");
        }
        "textsuperscript" if !args.is_empty() => {
            out.push_str("<sup>");
            out.push_str(&escape_html(&args[0]));
            out.push_str("</sup>");
        }
        "textsubscript" if !args.is_empty() => {
            out.push_str("<sub>");
            out.push_str(&escape_html(&args[0]));
            out.push_str("</sub>");
        }
        "fbox" if !args.is_empty() => {
            out.push_str("<span style=\"border:1px solid #ccc;padding:0.2em\">");
            out.push_str(&escape_html(&args[0]));
            out.push_str("</span>");
        }
        "multicolumn" if args.len() >= 3 => {
            out.push_str(&escape_html(&args[2]));
        }
        "footnotetext" if !args.is_empty() => {
            out.push_str("<sup class=\"footnote\">");
            out.push_str(&escape_html(&args[0]));
            out.push_str("</sup>");
        }
        "hspace" | "hspace*" | "vspace" | "vspace*" | "quad" | "qquad" => {
            out.push(' ');
        }
        // Thin text-mode spaces: \, \: \; \  — emit a thin space so
        // surrounding words don't concatenate. \! (negative thin space)
        // is a no-op in this fallback.
        "comma" | "colon" | "semicolon" | "control_space" => {
            out.push('\u{2009}');
        }
        "bang" => {}
        "SI" if args.len() >= 2 => {
            out.push_str(&escape_html(&args[0]));
            out.push(' ');
            out.push_str(&escape_html(&args[1]));
        }
        "SIrange" if args.len() >= 3 => {
            out.push_str(&escape_html(&args[0]));
            out.push('–');
            out.push_str(&escape_html(&args[1]));
            out.push(' ');
            out.push_str(&escape_html(&args[2]));
        }
        "si" | "unit" if !args.is_empty() => {
            out.push_str(&escape_html(&args[0]));
        }
        "num" if !args.is_empty() => {
            out.push_str(&escape_html(&args[0]));
        }
        "footnotemark" | "cline" | "rule" | "phantom" | "vphantom" | "hphantom" => {}
        "raisebox" if args.len() >= 2 => {
            out.push_str(&escape_html(&args[1]));
        }
        "rotatebox" if args.len() >= 2 => {
            out.push_str(&escape_html(&args[1]));
        }
        "scalebox" if args.len() >= 2 => {
            out.push_str(&escape_html(&args[1]));
        }
        "colorbox" if args.len() >= 2 => {
            out.push_str(&escape_html(&args[1]));
        }
        "fcolorbox" if args.len() >= 3 => {
            out.push_str(&escape_html(&args[2]));
        }
        "today" => {
            out.push_str(&chrono::Local::now().format("%B %d, %Y").to_string());
        }
        _ if !args.is_empty() => {
            out.push_str(&escape_html(&args[0]));
        }
        _ => {}
    }
}

fn render_table_html(table: &crate::table::Table, out: &mut String) {
    out.push_str("<table>\n");
    for row in &table.rows {
        if row.is_separator {
            continue;
        }
        out.push_str("<tr>");
        for cell in &row.cells {
            out.push_str("<td>");
            out.push_str(&escape_html(cell));
            out.push_str("</td>");
        }
        out.push_str("</tr>\n");
    }
    out.push_str("</table>\n");
}

fn render_bibliography_html(entries: &[BibEntry], out: &mut String) {
    out.push_str("<section class=\"bibliography\"><h2>References</h2><ol>\n");
    for (idx, entry) in entries.iter().enumerate() {
        out.push_str(&format!(
            "<li id=\"bib-{}\"><span class=\"label\">[{}]</span> {}</li>\n",
            escape_html(&entry.key),
            idx + 1,
            escape_html(&entry.text)
        ));
    }
    out.push_str("</ol></section>\n");
}

pub fn plain_text_from_elements(elements: &[TexElement]) -> String {
    let mut out = String::new();
    collect_plain_text(elements, &mut out);
    out
}

fn collect_plain_text(elements: &[TexElement], out: &mut String) {
    for element in elements {
        match element {
            TexElement::Text(text) => out.push_str(text),
            TexElement::Command { args, .. } if !args.is_empty() => out.push_str(&args[0]),
            // Text-mode spacing commands have no args; emit a space so the
            // DOCX plain-text fallback doesn't concatenate surrounding words.
            TexElement::Command { name, .. }
                if matches!(
                    name.as_str(),
                    "comma" | "colon" | "semicolon" | "control_space" | "quad" | "qquad"
                ) =>
            {
                out.push(' ');
            }
            TexElement::Command { .. } => {}
            TexElement::Section { title, .. } => {
                out.push_str(title);
                out.push('\n');
            }
            TexElement::Paragraph => out.push_str("\n\n"),
            TexElement::MathInline(math) | TexElement::MathDisplay(math) => {
                out.push_str(&format_math_inline(math));
            }
            TexElement::MathLines { lines, .. } => {
                for (idx, line) in lines.iter().enumerate() {
                    if idx > 0 {
                        out.push('\n');
                    }
                    out.push_str(&format_math_inline(line));
                }
            }
            TexElement::ItemList { items, .. } => {
                for item in items {
                    out.push_str("• ");
                    collect_plain_text(item, out);
                    out.push('\n');
                }
            }
            TexElement::DescriptionList { items } => {
                for item in items {
                    if !item.term.is_empty() {
                        out.push_str(&item.term);
                        out.push_str(": ");
                    }
                    collect_plain_text(&item.body, out);
                    out.push('\n');
                }
            }
            TexElement::CodeBlock(code) => {
                out.push_str(code);
                out.push('\n');
            }
            TexElement::Image { path, .. } => {
                out.push_str(path);
                out.push('\n');
            }
            TexElement::Table(table) => {
                for row in &table.rows {
                    if !row.is_separator {
                        out.push_str(&row.cells.join("\t"));
                        out.push('\n');
                    }
                }
            }
            TexElement::ColoredText { text, .. } => out.push_str(text),
            TexElement::Citation { keys, kind } => {
                if kind == "nocite" {
                    // nocite produces no visible text
                } else if kind == "parencite"
                    || kind == "autocite"
                    || kind == "autocite*"
                    || kind == "smartcite"
                {
                    out.push('(');
                    out.push_str(&keys.join(", "));
                    out.push(')');
                } else if kind == "footcite" || kind == "fnotecite" {
                    out.push('[');
                    out.push_str(&keys.join(", "));
                    out.push(']');
                } else if matches!(
                    kind.as_str(),
                    "citeauthor"
                        | "citeauthor*"
                        | "citeyear"
                        | "citeyear*"
                        | "citetitle"
                        | "fullcite"
                        | "notecite"
                        | "volcite"
                ) {
                    out.push_str(&keys.join(", "));
                } else if kind == "supercite" {
                    out.push_str(&format!("^{}", keys.join(", ")));
                } else {
                    out.push('[');
                    out.push_str(&keys.join(", "));
                    out.push(']');
                }
            }
            TexElement::Bibliography { entries } => {
                for entry in entries {
                    out.push_str(&entry.text);
                    out.push('\n');
                }
            }
            TexElement::Ref { key } | TexElement::PageRef { key } => out.push_str(key),
            TexElement::Center(content)
            | TexElement::Quote(content)
            | TexElement::Abstract(content)
            | TexElement::FlushLeft(content)
            | TexElement::FlushRight(content) => collect_plain_text(content, out),
            TexElement::Theorem { kind, title, body } => {
                out.push_str(&kind.to_uppercase());
                if let Some(t) = title {
                    out.push_str(&format!(" ({t})"));
                }
                out.push_str(": ");
                collect_plain_text(body, out);
                out.push('\n');
            }
            TexElement::Footnote { text } | TexElement::Caption { text } => out.push_str(text),
            TexElement::LineBreak => out.push('\n'),
            TexElement::Label { .. }
            | TexElement::TableOfContents
            | TexElement::ListOfFigures
            | TexElement::ListOfTables => {}
        }
    }
}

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
            render_command_html(cmd, &[], &mut out);
            assert_eq!(out, "\u{2009}", "{cmd}: expected thin space");
        }
        let mut out = String::new();
        render_command_html("quad", &[], &mut out);
        assert_eq!(out, " ");
        let mut out = String::new();
        render_command_html("bang", &[], &mut out);
        assert_eq!(out, "", "bang should be a no-op");
    }
}
