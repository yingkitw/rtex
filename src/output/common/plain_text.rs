//! Plain-text extraction from the LaTeX element tree — used where a
//! backend needs linear text (DOCX runs, plain-text fallbacks).

use crate::parser::TexElement;

use super::format_math_inline;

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
