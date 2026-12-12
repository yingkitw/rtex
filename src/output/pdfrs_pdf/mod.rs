//! LaTeX AST → [pdfrs](https://crates.io/crates/pdfrs) element conversion and PDF rendering.
//!
//! Public surface: [`tex_to_pdfrs_elements`]/[`tex_to_pdfrs_document_with_base`]
//! for AST→element mapping, [`PdfRenderOptions`] + [`render_pdf_bytes`] /
//! [`render_pdfrs_element_bytes`] for PDF bytes. The mapping internals live in
//! [`map`]; SVG rasterization in [`svg`].

mod map;
mod svg;

use std::path::PathBuf;

pub use pdfrs::elements::Element;
use pdfrs::optimization::{OptimizationProfile, OptimizedPdfGenerator};
pub use pdfrs::pdf_generator::{AccessibilityOptions, PageLayout};

use crate::error::LatexError;
use crate::parser::TexElement;

/// Maximum mapped element count allowed by the pdfrs renderer.
pub const PDFRS_MAX_ELEMENTS: usize = 5_000;

/// Identifies the pdfrs PDF engine as the only PDF backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfBackend {
    /// Vendored [pdfrs](https://crates.io/crates/pdfrs) layout engine.
    Pdfrs,
}

impl PdfBackend {
    pub fn producer_label(self) -> &'static str {
        "rtex/pdfrs"
    }
}

/// Document metadata extracted from `\title`, `\author`, `\date`.
#[derive(Debug, Default, Clone)]
pub struct DocumentPdfMeta {
    pub title: Option<String>,
    pub author: Option<String>,
    pub date: Option<String>,
}

/// Extract title/author/date from the element stream.
pub fn extract_document_meta(elements: &[TexElement]) -> DocumentPdfMeta {
    let mut meta = DocumentPdfMeta::default();
    for elem in elements {
        if let TexElement::Command { name, args } = elem {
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

/// Map a LaTeX element tree to pdfrs document elements.
pub fn tex_to_pdfrs_elements(
    elements: &[TexElement],
    image_base_dir: Option<&std::path::Path>,
) -> Vec<Element> {
    map::map_elements(elements, image_base_dir)
}

/// Map elements and prepend title-page metadata for pdfrs.
#[cfg_attr(not(test), allow(dead_code))]
pub fn tex_to_pdfrs_document(elements: &[TexElement]) -> Vec<Element> {
    tex_to_pdfrs_document_with_base(elements, None)
}

/// Like [`tex_to_pdfrs_document`] but resolves/rasterizes SVG images using `image_base_dir`.
pub fn tex_to_pdfrs_document_with_base(
    elements: &[TexElement],
    image_base_dir: Option<&std::path::Path>,
) -> Vec<Element> {
    let meta = extract_document_meta(elements);
    let mut out = tex_to_pdfrs_elements(elements, image_base_dir);
    prepend_document_meta(&mut out, &meta);
    out
}

fn prepend_document_meta(out: &mut Vec<Element>, meta: &DocumentPdfMeta) {
    let mut header = Vec::new();
    if let Some(title) = &meta.title {
        header.push(Element::Heading {
            level: 1,
            text: title.clone(),
        });
    }
    if let Some(author) = &meta.author {
        header.push(Element::Paragraph {
            text: author.clone(),
        });
    }
    if let Some(date) = &meta.date {
        let date_text = if date == "\\today" {
            chrono::Local::now().format("%B %d, %Y").to_string()
        } else {
            date.clone()
        };
        header.push(Element::Paragraph { text: date_text });
    }
    if !header.is_empty() {
        header.push(Element::EmptyLine);
        header.append(out);
        *out = header;
    }
}

/// Hyphenation pattern language for PDF line breaking.
///
/// rtex-owned mirror of the pdfrs pattern sets; converted internally at the
/// pdfrs boundary so the public API does not expose `pdfrs::` types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HyphenationLang {
    /// American English patterns.
    En,
    /// German (reformed orthography) patterns.
    De,
    /// French patterns.
    Fr,
    /// Spanish patterns.
    Es,
}

impl HyphenationLang {
    /// Resolve a BCP-47-ish tag (`en`, `en-US`, `de`, `fr`, `es`, ...) to a
    /// pattern language. Returns `None` for languages without patterns.
    pub fn from_bcp47(tag: &str) -> Option<Self> {
        let primary = tag.split(['-', '_']).next().unwrap_or(tag);
        match primary.to_ascii_lowercase().as_str() {
            "en" => Some(Self::En),
            "de" => Some(Self::De),
            "fr" => Some(Self::Fr),
            "es" => Some(Self::Es),
            _ => None,
        }
    }

    fn to_pdfrs(self) -> pdfrs::hyphenate::HyphenationLang {
        match self {
            Self::En => pdfrs::hyphenate::HyphenationLang::En,
            Self::De => pdfrs::hyphenate::HyphenationLang::De,
            Self::Fr => pdfrs::hyphenate::HyphenationLang::Fr,
            Self::Es => pdfrs::hyphenate::HyphenationLang::Es,
        }
    }
}

/// Options passed to the pdfrs PDF backend.
#[derive(Debug, Clone)]
pub struct PdfRenderOptions {
    pub layout: PageLayout,
    pub font: String,
    pub base_font_size: f32,
    pub image_base_dir: Option<PathBuf>,
    pub accessibility: Option<AccessibilityOptions>,
    /// Hyphenation pattern language at line breaks (Liang patterns).
    /// TeX hyphenates English by default, so this defaults to `Some(En)`;
    /// the render path maps the babel language to the available pattern
    /// sets (`None` = hyphenation off).
    pub hyphenation: Option<HyphenationLang>,
}

impl Default for PdfRenderOptions {
    fn default() -> Self {
        Self {
            // LaTeX article class indents paragraphs by ~1.5em (15pt at
            // 10pt type); suppressed for the first paragraph after a
            // heading, as in LaTeX.
            layout: PageLayout::portrait().with_paragraph_indent_em(1.5),
            font: "Helvetica".to_string(),
            base_font_size: 11.0,
            image_base_dir: None,
            accessibility: None,
            hyphenation: Some(HyphenationLang::En),
        }
    }
}

/// Render LaTeX elements to PDF bytes using pdfrs.
pub fn render_pdf_bytes(
    elements: &[TexElement],
    mut options: PdfRenderOptions,
) -> Result<Vec<u8>, LatexError> {
    let meta = extract_document_meta(elements);
    if let Some(title) = meta.title {
        options.accessibility = Some(options.accessibility.unwrap_or_default().with_title(title));
    }
    let pdfrs_elements =
        tex_to_pdfrs_document_with_base(elements, options.image_base_dir.as_deref());
    if pdfrs_elements.len() > PDFRS_MAX_ELEMENTS {
        return Err(LatexError::PdfError {
            message: format!(
                "pdfrs element count {} exceeds limit {PDFRS_MAX_ELEMENTS}",
                pdfrs_elements.len()
            ),
            context: None,
        });
    }
    render_pdfrs_element_bytes(&pdfrs_elements, options)
}

/// Render pre-built pdfrs elements to PDF bytes.
pub fn render_pdfrs_element_bytes(
    elements: &[Element],
    options: PdfRenderOptions,
) -> Result<Vec<u8>, LatexError> {
    let mut generator = OptimizedPdfGenerator::new(OptimizationProfile::Archive)
        .with_layout(options.layout)
        .with_font(&options.font)
        .with_font_size(options.base_font_size)
        .with_hyphenation(options.hyphenation.map(HyphenationLang::to_pdfrs));
    if let Some(base) = options.image_base_dir {
        generator = generator.with_image_base_dir(base);
    }
    if let Some(accessibility) = options.accessibility {
        generator = generator.with_accessibility(accessibility);
    }
    generator
        .generate_bytes(elements)
        .map_err(|e| LatexError::PdfError {
            message: e.to_string(),
            context: None,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdfrs::elements::TextSegment;

    /// Plain text of a paragraph-like element (justified, rich, or plain).
    fn paragraph_text(elem: &Element) -> Option<String> {
        match elem {
            Element::Paragraph { text } => Some(text.clone()),
            Element::RichParagraph { segments, .. } => {
                let mut text = String::new();
                for seg in segments {
                    match seg {
                        TextSegment::Plain(t) => text.push_str(t),
                        TextSegment::Bold(t)
                        | TextSegment::Italic(t)
                        | TextSegment::BoldItalic(t)
                        | TextSegment::Code(t)
                        | TextSegment::Strikethrough(t) => text.push_str(t),
                        TextSegment::MathInline(expr) => text.push_str(expr),
                        TextSegment::Link { text: t, url } => {
                            text.push_str(t);
                            text.push_str(&format!(" ({url})"));
                        }
                        TextSegment::Citation { key } => text.push_str(key),
                    }
                }
                Some(text)
            }
            _ => None,
        }
    }

    #[test]
    fn maps_section_to_heading() {
        let elements = vec![TexElement::Section {
            level: 1,
            title: "Intro".to_string(),
        }];
        let mapped = tex_to_pdfrs_elements(&elements, None);
        assert!(matches!(
            mapped.first(),
            Some(Element::Heading { level: 1, text }) if text == "Intro"
        ));
    }

    #[test]
    fn tagged_pdf_options_emit_lang_and_markinfo() {
        let elements = vec![TexElement::Text("Tagged test".to_string())];
        let options = PdfRenderOptions {
            accessibility: Some(
                AccessibilityOptions::new()
                    .with_tagged_pdf(true)
                    .with_language("fr".to_string())
                    .with_title("Tagged Doc".to_string()),
            ),
            ..Default::default()
        };
        let bytes = render_pdf_bytes(&elements, options).expect("tagged render must succeed");
        let content = String::from_utf8_lossy(&bytes);
        assert!(
            content.contains("/Lang (fr)"),
            "language must reach the catalog"
        );
        assert!(content.contains("/MarkInfo"), "tagged PDF must be marked");
        assert!(content.contains("/StructTreeRoot"));
        assert!(content.contains("/Title"));
    }

    #[test]
    fn untagged_pdf_options_omit_lang() {
        let elements = vec![TexElement::Text("Plain test".to_string())];
        let bytes = render_pdf_bytes(&elements, PdfRenderOptions::default())
            .expect("plain render must succeed");
        let content = String::from_utf8_lossy(&bytes);
        assert!(
            !content.contains("/Lang"),
            "untagged output must not carry /Lang"
        );
    }

    #[test]
    fn coalesces_consecutive_text_into_one_paragraph() {
        let elements = vec![
            TexElement::Text("Hello".to_string()),
            TexElement::Text("world".to_string()),
            TexElement::Paragraph,
            TexElement::Text("Next".to_string()),
            TexElement::Text("line".to_string()),
        ];
        let mapped = tex_to_pdfrs_elements(&elements, None);
        assert_eq!(mapped.len(), 3);
        assert_eq!(
            paragraph_text(&mapped[0]).as_deref(),
            Some("Hello world"),
            "consecutive text coalesces into one justified paragraph"
        );
        assert!(matches!(mapped[1], Element::EmptyLine));
        assert_eq!(paragraph_text(&mapped[2]).as_deref(), Some("Next line"));
    }

    #[test]
    fn renders_nested_lists_with_pdfrs() {
        let content = std::fs::read_to_string("examples/lists.tex").expect("lists.tex");
        let mut parser = crate::TexParser::new(content);
        let elements = parser.parse();
        let pdf = render_pdf_bytes(&elements, PdfRenderOptions::default()).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        assert!(
            pdf.len() < 100_000,
            "lists.tex should render via pdfrs (<100KB), got {} bytes",
            pdf.len()
        );
    }

    #[test]
    fn prepends_document_metadata() {
        let elements = vec![
            TexElement::Command {
                name: "title".to_string(),
                args: vec!["My Doc".to_string()],
            },
            TexElement::Command {
                name: "author".to_string(),
                args: vec!["Alice".to_string()],
            },
            TexElement::Text("Body".to_string()),
        ];
        let mapped = tex_to_pdfrs_document(&elements);
        assert!(matches!(
            mapped.first(),
            Some(Element::Heading { level: 1, text }) if text == "My Doc"
        ));
        assert!(
            mapped
                .iter()
                .any(|e| paragraph_text(e).as_deref() == Some("Alice"))
        );
    }

    #[test]
    fn renders_minimal_document_to_pdf() {
        let elements = vec![
            TexElement::Command {
                name: "title".to_string(),
                args: vec!["Test".to_string()],
            },
            TexElement::Text("Hello world".to_string()),
        ];
        let pdf = render_pdf_bytes(&elements, PdfRenderOptions::default()).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
    }

    #[test]
    fn math_example_renders_via_pdfrs() {
        let content = std::fs::read_to_string("examples/math.tex").expect("math.tex");
        let mut parser = crate::TexParser::new(content);
        let elements = parser.parse();
        let pdf = render_pdf_bytes(&elements, PdfRenderOptions::default()).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        assert!(
            pdf.len() < 500_000,
            "math.tex should use pdfrs (<500KB), got {} bytes",
            pdf.len()
        );
    }

    #[test]
    fn simple_test_embedded_math_renders_without_dollar_delimiters() {
        let content = std::fs::read_to_string("examples/simple_test.tex").expect("simple_test.tex");
        let mut parser = crate::TexParser::new(content);
        let elements = parser.parse();
        let mapped = tex_to_pdfrs_document(&elements);
        let has_rendered_math = mapped
            .iter()
            .any(|e| paragraph_text(e).is_some_and(|t| t.contains('α') || t.contains('∑')));
        assert!(
            has_rendered_math,
            "expected rendered inline math, got: {mapped:?}"
        );
        assert!(
            !mapped
                .iter()
                .any(|e| { paragraph_text(e).is_some_and(|t| t.contains('$')) }),
            "literal $ delimiters should not appear in output"
        );
    }

    #[test]
    fn advanced_math_example_renders_greek_symbols() {
        let content =
            std::fs::read_to_string("examples/advanced_math.tex").expect("advanced_math.tex");
        let mut parser = crate::TexParser::new(content);
        let elements = parser.parse();
        let pdf = render_pdf_bytes(&elements, PdfRenderOptions::default()).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        assert!(
            pdf.len() < 200_000,
            "advanced_math PDF should be reasonable, got {} bytes",
            pdf.len()
        );
        let mapped = tex_to_pdfrs_document(&elements);
        assert!(
            mapped
                .iter()
                .any(|e| paragraph_text(e).is_some_and(|t| t.contains('α') || t.contains('β'))),
            "expected rendered Greek letters in mapped output"
        );
    }

    #[test]
    fn features_example_renders_with_pdfrs() {
        let content = std::fs::read_to_string("examples/features.tex").expect("features.tex");
        let mut parser = crate::TexParser::new(content);
        let elements = parser.parse();
        let mapped = tex_to_pdfrs_document(&elements);
        assert!(
            mapped
                .iter()
                .any(|e| matches!(e, Element::DefinitionItem { .. })),
            "expected description list items"
        );
        assert!(
            mapped
                .iter()
                .any(|e| matches!(e, Element::MathBlock { .. })),
            "expected display math blocks"
        );
        assert!(
            mapped
                .iter()
                .any(|e| matches!(e, Element::RichParagraph { .. })),
            "expected inline rich/justified paragraphs for texttt/href"
        );
        let pdf = render_pdf_bytes(&elements, PdfRenderOptions::default()).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        assert!(
            pdf.len() < 200_000,
            "features.tex PDF should be reasonable size, got {} bytes",
            pdf.len()
        );
    }

    #[test]
    fn inline_formatting_uses_rich_paragraph() {
        let elements = vec![
            TexElement::Text("Use ".to_string()),
            TexElement::Command {
                name: "texttt".to_string(),
                args: vec!["align".to_string()],
            },
            TexElement::Text(" for equations.".to_string()),
        ];
        let mapped = tex_to_pdfrs_elements(&elements, None);
        assert!(matches!(
            mapped.first(),
            Some(Element::RichParagraph { segments, .. })
            if segments.len() >= 3
        ));
    }

    #[test]
    fn noindent_marks_next_paragraph_unindented() {
        let elements = vec![
            TexElement::Text("First paragraph.".to_string()),
            TexElement::Paragraph,
            TexElement::Command {
                name: "noindent".to_string(),
                args: vec![],
            },
            TexElement::Text("Second paragraph.".to_string()),
            TexElement::Paragraph,
            TexElement::Text("Third paragraph.".to_string()),
        ];
        let mapped = tex_to_pdfrs_elements(&elements, None);
        let indents: Vec<Option<f32>> = mapped
            .iter()
            .filter_map(|e| match e {
                Element::RichParagraph { indent_em, .. } => Some(*indent_em),
                _ => None,
            })
            .collect();
        assert_eq!(
            indents,
            vec![None, Some(0.0), None],
            "only the paragraph after \\noindent should carry the override"
        );
    }

    #[test]
    fn text_mode_spacing_inserts_space_not_concatenated() {
        // Regression: \, \: \; \  \quad \qquad produced no output, so
        // surrounding words concatenated ("Hello\,World" → "HelloWorld").
        for cmd in [
            "comma",
            "semicolon",
            "colon",
            "control_space",
            "quad",
            "qquad",
        ] {
            let elements = vec![
                TexElement::Text("Hello".to_string()),
                TexElement::Command {
                    name: cmd.to_string(),
                    args: vec![],
                },
                TexElement::Text("World".to_string()),
            ];
            let mapped = tex_to_pdfrs_elements(&elements, None);
            let text = paragraph_text(mapped.first().unwrap())
                .expect("spacing commands should land in a paragraph");
            assert!(
                text.contains(' '),
                "{cmd}: expected a space between Hello and World, got {text:?}"
            );
            assert!(
                !text.contains("HelloWorld"),
                "{cmd}: words should not be concatenated, got {text:?}"
            );
        }
    }

    #[test]
    fn text_mode_bang_is_noop_in_text() {
        // \! is a negative thin space — in the text fallback it produces
        // nothing (no thin space, no extra space). The surrounding "a" and
        // "b" Text segments are joined by the paragraph writer, which is
        // independent of the \! command.
        let elements = vec![
            TexElement::Text("a".to_string()),
            TexElement::Command {
                name: "bang".to_string(),
                args: vec![],
            },
            TexElement::Text("b".to_string()),
        ];
        let mapped = tex_to_pdfrs_elements(&elements, None);
        let text = paragraph_text(mapped.first().unwrap()).unwrap();
        assert!(
            !text.contains('\u{2009}'),
            "bang should not emit a thin space, got {text:?}"
        );
        assert!(
            !text.contains("  "),
            "bang should not add an extra space, got {text:?}"
        );
    }

    #[test]
    fn unicode_math_pdf_stays_small_with_subset_fonts() {
        use pdfrs::elements::Element;
        let formatted = crate::math_formatter::MathFormatter::format(
            "x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}",
        );
        let elements = vec![Element::Paragraph { text: formatted }];
        let pdf = render_pdfrs_element_bytes(&elements, PdfRenderOptions::default()).unwrap();
        assert!(
            pdf.len() < 500_000,
            "subset Unicode PDF should be <500KB, got {} bytes",
            pdf.len()
        );
    }

    #[test]
    fn display_math_paragraph_stays_small() {
        let elements = vec![TexElement::MathDisplay(
            "x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}".to_string(),
        )];
        let pdf = render_pdf_bytes(&elements, PdfRenderOptions::default()).unwrap();
        assert!(pdf.len() < 500_000, "got {} bytes", pdf.len());
    }

    #[test]
    fn list_item_sqrt_emits_math_block() {
        let elements = vec![TexElement::ItemList {
            ordered: false,
            labels: vec![],
            items: vec![vec![TexElement::Text("Root $\\sqrt{x^2+y^2}$".to_string())]],
        }];
        let mapped = tex_to_pdfrs_elements(&elements, None);
        assert!(
            mapped.iter().any(|e| matches!(
                e,
                Element::MathBlock { expression } if expression.contains("\\sqrt")
            )),
            "expected MathBlock with raw \\sqrt for pdfrs vinculum rendering, got: {mapped:?}"
        );
    }

    #[test]
    fn renders_math_inline() {
        let elements = vec![
            TexElement::Text("Angle ".to_string()),
            TexElement::MathInline("\\alpha".to_string()),
        ];
        let mapped = tex_to_pdfrs_elements(&elements, None);
        assert_eq!(
            paragraph_text(mapped.first().unwrap()).as_deref(),
            Some("Angle α"),
            "inline math renders as Unicode inside a justified paragraph"
        );
    }

    #[test]
    fn sqrt_in_expression_uses_math_block_with_vinculum() {
        let elements = vec![TexElement::Text(
            "Square root: $\\sqrt{x^2 + y^2}$".to_string(),
        )];
        let mapped = tex_to_pdfrs_elements(&elements, None);
        assert!(
            mapped.iter().any(|e| matches!(
                e,
                Element::MathBlock { expression } if expression.contains("\\sqrt")
            )),
            "expected MathBlock with raw \\sqrt for pdfrs vinculum rendering, got: {mapped:?}"
        );
    }

    #[test]
    fn frac_in_inline_math_uses_math_block() {
        let elements = vec![TexElement::Text("Formula: $x = \\frac{1}{2}$".to_string())];
        let mapped = tex_to_pdfrs_elements(&elements, None);
        assert!(
            mapped
                .iter()
                .any(|e| matches!(e, Element::MathBlock { .. })),
            "expected display math block for inline fraction, got: {mapped:?}"
        );
    }

    #[test]
    fn math_lines_join_with_newlines_not_backslashes() {
        use crate::parser::MathLineKind;
        let elements = vec![TexElement::MathLines {
            lines: vec!["a = b + c".to_string(), "d = e".to_string()],
            kind: MathLineKind::Align,
        }];
        let mapped = tex_to_pdfrs_elements(&elements, None);
        let block = mapped
            .iter()
            .find(|e| matches!(e, Element::MathBlock { .. }));
        assert!(block.is_some(), "expected MathBlock for MathLines");
        if let Some(Element::MathBlock { expression }) = block {
            assert!(
                expression.contains('\n'),
                "expected newline-separated lines, got: {expression:?}"
            );
            assert!(
                !expression.contains("\\\\"),
                "expected no literal backslash-backslash, got: {expression:?}"
            );
        }
    }

    #[test]
    fn math_lines_align_strips_ampersands() {
        use crate::parser::MathLineKind;
        let elements = vec![TexElement::MathLines {
            lines: vec!["a & = b".to_string()],
            kind: MathLineKind::Align,
        }];
        let mapped = tex_to_pdfrs_elements(&elements, None);
        if let Some(Element::MathBlock { expression }) = mapped
            .iter()
            .find(|e| matches!(e, Element::MathBlock { .. }))
        {
            assert!(
                !expression.contains('&'),
                "expected & stripped for Align, got: {expression:?}"
            );
        }
    }

    #[test]
    fn pmatrix_renders_as_multiline_with_parens() {
        let elements = vec![TexElement::MathDisplay(
            "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}".to_string(),
        )];
        let mapped = tex_to_pdfrs_elements(&elements, None);
        let block = mapped
            .iter()
            .find(|e| matches!(e, Element::MathBlock { .. }));
        assert!(block.is_some(), "expected MathBlock for pmatrix");
        if let Some(Element::MathBlock { expression }) = block {
            assert!(
                expression.contains("( a  b )"),
                "expected first row with parens, got: {expression:?}"
            );
            assert!(
                expression.contains("( c  d )"),
                "expected second row with parens, got: {expression:?}"
            );
            assert!(
                !expression.contains("\\begin{pmatrix}"),
                "expected no raw begin pmatrix, got: {expression:?}"
            );
        }
    }

    #[test]
    fn sqrt_passes_raw_to_pdfrs_for_vinculum() {
        let elements = vec![TexElement::MathDisplay("\\sqrt{b^2 - 4ac}".to_string())];
        let mapped = tex_to_pdfrs_elements(&elements, None);
        if let Some(Element::MathBlock { expression }) = mapped
            .iter()
            .find(|e| matches!(e, Element::MathBlock { .. }))
        {
            assert!(
                expression.contains("\\sqrt"),
                "expected raw \\sqrt for pdfrs vinculum rendering, got: {expression:?}"
            );
        }
    }
}
