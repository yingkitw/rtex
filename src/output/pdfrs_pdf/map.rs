//! LaTeX element → pdfrs element mapping.
//!
//! `ElementWriter` accumulates inline text into `RichParagraph`s and
//! `push_tex_element` dispatches each `TexElement` variant to the right
//! pdfrs `Element`. This is the only module that knows both type systems.

use std::path::Path;

use pdfrs::elements::{Element, TableAlignment, TextSegment};

use crate::parser::{MathLineKind, TexElement};
use crate::table::{Align, Table};

use super::svg::rasterize_svg_if_needed;

/// Map a LaTeX element tree to pdfrs document elements.
pub(super) fn map_elements(elements: &[TexElement], image_base_dir: Option<&Path>) -> Vec<Element> {
    let mut writer = ElementWriter::new();
    for element in elements {
        push_tex_element(element, &mut writer, 0, image_base_dir);
    }
    writer.finish()
}

struct ElementWriter {
    out: Vec<Element>,
    segments: Vec<TextSegment>,
    /// Per-paragraph first-line indent override (`\noindent` → `Some(0.0)`).
    next_indent_em: Option<f32>,
}

impl ElementWriter {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            segments: Vec::new(),
            next_indent_em: None,
        }
    }

    fn finish(mut self) -> Vec<Element> {
        self.flush_rich();
        self.out
    }

    fn flush_rich(&mut self) {
        if self.segments.is_empty() {
            return;
        }
        let segments = merge_plain_segments(std::mem::take(&mut self.segments));
        let indent_em = self.next_indent_em.take();
        self.out.push(Element::RichParagraph {
            segments,
            indent_em,
        });
    }

    fn push_plain(&mut self, text: &str) {
        let normalized: String = text
            .chars()
            .map(|c| if c == '\n' { ' ' } else { c })
            .collect();
        if normalized.trim().is_empty() {
            return;
        }
        if let Some(TextSegment::Plain(last)) = self.segments.last_mut() {
            if !last.ends_with(' ') && !normalized.starts_with(' ') {
                last.push(' ');
            }
            last.push_str(&normalized);
        } else {
            self.segments.push(TextSegment::Plain(normalized));
        }
    }

    fn push_segment(&mut self, segment: TextSegment) {
        self.segments.push(segment);
    }

    fn empty_line(&mut self) {
        self.flush_rich();
        self.out.push(Element::EmptyLine);
    }

    fn push_block(&mut self, element: Element) {
        self.flush_rich();
        self.out.push(element);
    }
}

fn merge_plain_segments(segments: Vec<TextSegment>) -> Vec<TextSegment> {
    let mut merged = Vec::new();
    for segment in segments {
        match segment {
            TextSegment::Plain(text) => {
                if let Some(TextSegment::Plain(last)) = merged.last_mut() {
                    if !last.ends_with(' ') && !text.starts_with(' ') {
                        last.push(' ');
                    }
                    last.push_str(&text);
                } else {
                    merged.push(TextSegment::Plain(text));
                }
            }
            other => merged.push(other),
        }
    }
    merged
}

fn push_tex_element(
    element: &TexElement,
    writer: &mut ElementWriter,
    list_depth: u8,
    image_base_dir: Option<&std::path::Path>,
) {
    match element {
        TexElement::Text(text) => push_text_with_inline_math(writer, text),
        TexElement::Paragraph => writer.empty_line(),
        TexElement::Section { level, title } => {
            writer.push_block(Element::Heading {
                level: section_heading_level(*level),
                text: title.clone(),
            });
        }
        TexElement::MathInline(expr) => {
            push_inline_math_segment(writer, expr);
        }
        TexElement::MathDisplay(expr) => {
            writer.push_block(Element::MathBlock {
                expression: math_block_expression(expr),
            });
        }
        TexElement::MathLines { lines, kind } => {
            let processed: Vec<String> = lines
                .iter()
                .map(|l| match kind {
                    MathLineKind::Align => l.replace('&', " ").replace("  ", " "),
                    _ => l.replace('&', " "),
                })
                .collect();
            writer.push_block(Element::MathBlock {
                expression: math_block_expression(&processed.join("\n")),
            });
        }
        TexElement::ItemList {
            ordered,
            labels,
            items,
        } => {
            writer.flush_rich();
            for (idx, item) in items.iter().enumerate() {
                let inline: Vec<TexElement> = item
                    .iter()
                    .filter(|el| !matches!(el, TexElement::ItemList { .. }))
                    .cloned()
                    .collect();
                let nested: Vec<&TexElement> = item
                    .iter()
                    .filter(|el| matches!(el, TexElement::ItemList { .. }))
                    .collect();

                let (text, display_math) = split_item_content(&inline);
                if !inline.is_empty() {
                    if *ordered {
                        writer.out.push(Element::OrderedListItem {
                            number: (idx + 1) as u32,
                            text: text.clone(),
                            depth: list_depth,
                        });
                    } else {
                        let label = labels.get(idx).and_then(|l| l.as_ref());
                        let display = if let Some(lbl) = label {
                            if text.is_empty() {
                                lbl.clone()
                            } else {
                                format!("{lbl} {text}")
                            }
                        } else {
                            text
                        };
                        writer.out.push(Element::UnorderedListItem {
                            text: display,
                            depth: list_depth,
                        });
                    }
                }

                for expr in display_math {
                    writer.out.push(Element::MathBlock {
                        expression: math_block_expression(&expr),
                    });
                }

                for nested_list in nested {
                    push_tex_element(nested_list, writer, list_depth + 1, image_base_dir);
                }
            }
        }
        TexElement::DescriptionList { items } => {
            writer.flush_rich();
            for item in items {
                writer.out.push(Element::DefinitionItem {
                    term: item.term.clone(),
                    definition: flatten_item_text(&item.body),
                });
            }
        }
        TexElement::Theorem { kind, title, body } => {
            let mut heading = kind[..1].to_uppercase() + &kind[1..];
            if let Some(t) = title {
                heading.push_str(&format!(" ({t})"));
            }
            writer.push_block(Element::Heading {
                level: 4,
                text: heading,
            });
            push_children(body, writer, list_depth, image_base_dir);
        }
        TexElement::CodeBlock(code) => {
            writer.push_block(Element::CodeBlock {
                language: "latex".to_string(),
                code: code.clone(),
            });
        }
        TexElement::Image { path, .. } => {
            let resolved_path = rasterize_svg_if_needed(path, image_base_dir);
            writer.push_block(Element::Image {
                alt: String::new(),
                path: resolved_path,
            });
        }
        TexElement::Table(table) => {
            writer.flush_rich();
            push_table(table, &mut writer.out);
        }
        TexElement::ColoredText { text, .. } => {
            writer.push_plain(text);
        }
        TexElement::Citation { keys, kind } => {
            let label = match kind.as_str() {
                "nocite" => String::new(),
                "parencite" | "autocite" | "autocite*" | "smartcite" => {
                    format!("({})", keys.join(", "))
                }
                "footcite" | "fnotecite" => format!("[{}]", keys.join(", ")),
                "citeauthor" | "citeauthor*" | "citeyear" | "citeyear*" | "citetitle"
                | "fullcite" | "notecite" | "volcite" => keys.join(", "),
                "supercite" => format!("^{}", keys.join(", ")),
                _ => format!("[{}]", keys.join(", ")),
            };
            if !label.is_empty() {
                writer.push_plain(&label);
            }
        }
        TexElement::Bibliography { entries } => {
            writer.flush_rich();
            for entry in entries {
                writer.out.push(Element::CitationDef {
                    key: entry.key.clone(),
                    text: entry.text.clone(),
                });
            }
            writer.out.push(Element::Bibliography);
        }
        TexElement::Label { .. } => {}
        TexElement::Ref { key } | TexElement::PageRef { key } => {
            writer.push_plain(&format!("?? ({key})"));
        }
        TexElement::Center(inner) | TexElement::Quote(inner) | TexElement::Abstract(inner) => {
            if matches!(element, TexElement::Abstract(_)) {
                writer.push_block(Element::Heading {
                    level: 3,
                    text: "Abstract".to_string(),
                });
            }
            for child in inner {
                if matches!(child, TexElement::Text(t) if !t.trim().is_empty()) {
                    if let TexElement::Text(t) = child {
                        writer.push_block(Element::BlockQuote {
                            text: t.trim().to_string(),
                            depth: 0,
                        });
                    }
                } else {
                    push_tex_element(child, writer, list_depth, image_base_dir);
                }
            }
        }
        TexElement::LineBreak => {
            writer.push_plain("\n");
        }
        TexElement::FlushLeft(inner) | TexElement::FlushRight(inner) => {
            for child in inner {
                push_tex_element(child, writer, list_depth, image_base_dir);
            }
        }
        TexElement::Footnote { text } => {
            writer.push_block(Element::Footnote {
                label: String::new(),
                text: text.clone(),
            });
        }
        TexElement::Caption { text } => {
            writer.push_plain(text);
        }
        TexElement::TableOfContents => writer.push_block(Element::Toc),
        TexElement::ListOfFigures | TexElement::ListOfTables => {
            writer.push_block(Element::Heading {
                level: 2,
                text: if matches!(element, TexElement::ListOfFigures) {
                    "List of Figures".to_string()
                } else {
                    "List of Tables".to_string()
                },
            });
        }
        TexElement::Command { name, args } => match name.as_str() {
            "maketitle" => push_maketitle(writer),
            "title" | "author" | "date" | "newpage" | "clearpage" | "pagebreak" => {}
            "textbf" if !args.is_empty() => {
                writer.push_segment(TextSegment::Bold(args[0].clone()));
            }
            "textit" | "emph" if !args.is_empty() => {
                writer.push_segment(TextSegment::Italic(args[0].clone()));
            }
            "texttt" if !args.is_empty() => {
                writer.push_segment(TextSegment::Code(args[0].clone()));
            }
            "textcolor" if args.len() >= 2 => {
                writer.push_plain(&args[1]);
            }
            "href" if args.len() >= 2 => {
                writer.push_segment(TextSegment::Link {
                    text: args[1].clone(),
                    url: args[0].clone(),
                });
            }
            "url" if !args.is_empty() => {
                writer.push_segment(TextSegment::Link {
                    text: args[0].clone(),
                    url: args[0].clone(),
                });
            }
            "today" => {
                writer.push_plain(&chrono::Local::now().format("%B %d, %Y").to_string());
            }
            "hrulefill" => {
                writer.push_block(Element::HorizontalRule);
            }
            "hspace" | "hspace*" | "vspace" | "vspace*" | "footnotemark" | "cline" | "rule"
            | "linebreak" | "nopagebreak" | "samepage" | "enlargethispage" | "raggedright"
            | "raggedleft" | "centering" | "appendix" | "bibliography" | "bibliographystyle"
            | "index" | "glossary" => {}
            // Text-mode horizontal spacing commands. In LaTeX these insert
            // real horizontal space; emitting nothing would concatenate
            // the surrounding words ("a\,b" → "ab"). Use Unicode spaces so
            // the gap is visible without depending on layout measurements.
            "quad" => writer.push_plain("  "),
            "qquad" => writer.push_plain("    "),
            "comma" | "colon" | "semicolon" | "control_space" => {
                writer.push_plain("\u{2009}"); // thin space
            }
            "bang" => {} // negative thin space — no-op in text fallback
            "noindent" => {
                writer.flush_rich();
                writer.next_indent_em = Some(0.0);
            }
            "enquote" if !args.is_empty() => {
                writer.push_plain(&format!("\u{201c}{}\u{201d}", args[0]));
            }
            "textsc" if !args.is_empty() => {
                writer.push_segment(TextSegment::Italic(args[0].clone()));
            }
            "sout" | "underline" if !args.is_empty() => {
                writer.push_plain(&args[0]);
            }
            "textsuperscript" if !args.is_empty() => {
                writer.push_plain(&format!("^{}", args[0]));
            }
            "textsubscript" if !args.is_empty() => {
                writer.push_plain(&format!("_{}", args[0]));
            }
            "multicolumn" if args.len() >= 3 => {
                writer.push_plain(&args[2]);
            }
            "text" | "ensuremath" | "mbox" | "makebox" | "parbox" | "textrm" | "textsf"
            | "textsl" | "textup" | "textmd" | "textnormal" | "fbox" | "overline"
            | "footnotetext" | "phantom" | "vphantom" | "hphantom"
                if !args.is_empty() =>
            {
                writer.push_plain(&args[0]);
            }
            "SI" if args.len() >= 2 => {
                writer.push_plain(&args[0]);
                writer.push_plain(" ");
                writer.push_plain(&args[1]);
            }
            "SIrange" if args.len() >= 3 => {
                writer.push_plain(&args[0]);
                writer.push_plain("–");
                writer.push_plain(&args[1]);
                writer.push_plain(" ");
                writer.push_plain(&args[2]);
            }
            "si" | "unit" | "num" if !args.is_empty() => {
                writer.push_plain(&args[0]);
            }
            _ => {
                if let Some(text) = args.first() {
                    writer.push_plain(text);
                }
            }
        },
    }
}

fn push_children(
    children: &[TexElement],
    writer: &mut ElementWriter,
    depth: u8,
    image_base_dir: Option<&std::path::Path>,
) {
    for child in children {
        push_tex_element(child, writer, depth, image_base_dir);
    }
}

/// Split plain text that embeds `$...$` into rich inline segments.
fn push_text_with_inline_math(writer: &mut ElementWriter, text: &str) {
    let mut plain = String::new();
    let mut in_math = false;
    let mut math_buf = String::new();

    for ch in text.chars() {
        if ch == '$' {
            if in_math {
                flush_plain_buffer(writer, &mut plain);
                push_inline_math_segment(writer, &math_buf);
                math_buf.clear();
                in_math = false;
            } else {
                flush_plain_buffer(writer, &mut plain);
                in_math = true;
            }
        } else if in_math {
            math_buf.push(ch);
        } else {
            plain.push(ch);
        }
    }

    if in_math {
        plain.push('$');
        plain.push_str(&math_buf);
    }
    flush_plain_buffer(writer, &mut plain);
}

fn flush_plain_buffer(writer: &mut ElementWriter, plain: &mut String) {
    if !plain.trim().is_empty() {
        writer.push_plain(plain);
    }
    plain.clear();
}

/// Push inline math using display layout for fractions, otherwise formatted Unicode.
fn push_inline_math_segment(writer: &mut ElementWriter, expr: &str) {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return;
    }
    if inline_uses_display_math(trimmed) {
        writer.push_block(Element::MathBlock {
            expression: math_block_expression(trimmed),
        });
        return;
    }
    writer.push_segment(TextSegment::Plain(format_math_for_text(trimmed)));
}

fn inline_uses_display_math(expr: &str) -> bool {
    expr.contains("\\frac")
        || expr.contains("\\dfrac")
        || expr.contains("\\tfrac")
        || expr.contains("\\sqrt")
}

fn math_block_expression(expr: &str) -> String {
    format_matrix_envs(expr)
}

/// Convert `\begin{pmatrix}…\end{pmatrix}` and friends into multi-line
/// bracketed/parenthesised text so that pdfrs's `emit_display_math` (which
/// splits on newlines) renders each matrix row on its own line.
fn format_matrix_envs(expr: &str) -> String {
    let mut s = expr.to_string();
    for &(env, left, right) in &[
        ("pmatrix", "(", ")"),
        ("bmatrix", "[", "]"),
        ("vmatrix", "|", "|"),
        ("matrix", "", ""),
    ] {
        let open = format!("\\begin{{{}}}", env);
        let close = format!("\\end{{{}}}", env);
        while let Some(start) = s.find(&open) {
            let body_start = start + open.len();
            let Some(rel_end) = s[body_start..].find(&close) else {
                break;
            };
            let body = s[body_start..body_start + rel_end].trim();
            let rows: Vec<String> = body
                .split("\\\\")
                .map(|r| {
                    r.trim()
                        .split('&')
                        .map(str::trim)
                        .filter(|c| !c.is_empty())
                        .collect::<Vec<_>>()
                        .join("  ")
                })
                .filter(|r| !r.is_empty())
                .map(|r| format!("{} {} {}", left, r, right))
                .collect();
            let replacement = rows.join("\n");
            let end = body_start + rel_end + close.len();
            s.replace_range(start..end, &replacement);
        }
    }
    s
}

fn push_maketitle(_writer: &mut ElementWriter) {
    // Title block is usually emitted via preceding \title/\author/\date commands;
    // maketitle itself is a no-op marker in the pdfrs stream.
    _writer.empty_line();
}

fn push_table(table: &Table, out: &mut Vec<Element>) {
    let alignments: Vec<TableAlignment> = table
        .columns
        .iter()
        .map(|a| match a {
            Align::Left => TableAlignment::Left,
            Align::Center => TableAlignment::Center,
            Align::Right => TableAlignment::Right,
        })
        .collect();

    for row in &table.rows {
        if row.is_separator {
            out.push(Element::HorizontalRule);
            continue;
        }
        out.push(Element::TableRow {
            cells: row.cells.clone(),
            is_separator: false,
            alignments: alignments.clone(),
            colspans: Vec::new(),
            rowspans: Vec::new(),
        });
    }
}

fn flatten_item_text(items: &[TexElement]) -> String {
    split_item_content(items).0
}

/// Split list-item content into plain text and display-math expressions.
///
/// `\frac` / `\sqrt` go to display layout (vinculum / stacked fractions);
/// simple symbols stay as Unicode in the list item text.
fn split_item_content(items: &[TexElement]) -> (String, Vec<String>) {
    let mut parts = Vec::new();
    let mut display = Vec::new();

    for item in items {
        match item {
            TexElement::Text(t) => {
                collect_text_with_math(t, &mut parts, &mut display);
            }
            TexElement::MathInline(m) => {
                if inline_uses_display_math(m) {
                    display.push(m.clone());
                } else {
                    parts.push(format_math_for_text(m));
                }
            }
            TexElement::Command { name, args }
                if matches!(name.as_str(), "textbf" | "textit" | "emph" | "texttt") =>
            {
                if let Some(a) = args.first() {
                    parts.push(a.clone());
                }
            }
            TexElement::ColoredText { text, .. } => parts.push(text.clone()),
            _ => {}
        }
    }
    (parts.join(" "), display)
}

fn collect_text_with_math(text: &str, parts: &mut Vec<String>, display: &mut Vec<String>) {
    let mut plain = String::new();
    let mut in_math = false;
    let mut math_buf = String::new();

    for ch in text.chars() {
        if ch == '$' {
            if in_math {
                let trimmed = math_buf.trim().to_string();
                if !trimmed.is_empty() {
                    if inline_uses_display_math(&trimmed) {
                        flush_part(parts, &mut plain);
                        display.push(trimmed);
                    } else {
                        plain.push_str(&format_math_for_text(&trimmed));
                    }
                }
                math_buf.clear();
                in_math = false;
            } else {
                in_math = true;
            }
        } else if in_math {
            math_buf.push(ch);
        } else {
            plain.push(ch);
        }
    }
    if in_math {
        plain.push('$');
        plain.push_str(&math_buf);
    }
    flush_part(parts, &mut plain);
}

fn flush_part(parts: &mut Vec<String>, plain: &mut String) {
    let trimmed = plain.trim();
    if !trimmed.is_empty() {
        parts.push(trimmed.to_string());
    }
    plain.clear();
}

fn section_heading_level(level: usize) -> u8 {
    match level {
        0 => 1,
        1 => 1,
        2 => 2,
        3 => 3,
        4 => 4,
        5 => 5,
        _ => 6,
    }
}

/// Format inline math for plain-text contexts (list items, etc.).
fn format_math_for_text(expr: &str) -> String {
    crate::math_formatter::MathFormatter::format(expr)
}
