//! Multi-format output renderers.
//!
//! Converts parsed [`TexElement`] trees into HTML, DOCX, EPUB, or PDF bytes.

pub mod common;
mod docx;
mod epub;
mod html;
pub mod pdfrs_pdf;

use crate::error::LatexError;
use crate::parser::TexElement;
pub use pdfrs_pdf::{PdfBackend, PdfRenderOptions, render_pdf_bytes};

pub use common::DocumentMeta;

/// Supported output formats for LaTeX conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputFormat {
    #[default]
    Pdf,
    Html,
    Docx,
    Epub,
}

impl OutputFormat {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "pdf" => Some(Self::Pdf),
            "html" | "htm" => Some(Self::Html),
            "docx" | "word" => Some(Self::Docx),
            "epub" => Some(Self::Epub),
            _ => None,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Html => "html",
            Self::Docx => "docx",
            Self::Epub => "epub",
        }
    }

    pub fn mime_type(self) -> &'static str {
        match self {
            Self::Pdf => "application/pdf",
            Self::Html => "text/html",
            Self::Docx => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            Self::Epub => "application/epub+zip",
        }
    }
}

impl std::str::FromStr for OutputFormat {
    type Err = LatexError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| LatexError::ConfigError {
            message: format!("Unknown output format '{s}'. Use pdf, html, docx, or epub."),
        })
    }
}

/// Render parsed elements to bytes in the requested format.
pub fn render_elements(
    elements: Vec<TexElement>,
    format: OutputFormat,
) -> Result<Vec<u8>, LatexError> {
    render_elements_in_dir(elements, format, None, None, false, None)
}

/// Like [`render_elements`] with an optional base directory for relative images (PDF),
/// an optional document language (BCP-47 tag, from `\usepackage[lang]{babel}`),
/// and a tagged-PDF (PDF/UA) request.
pub fn render_elements_in_dir(
    elements: Vec<TexElement>,
    format: OutputFormat,
    image_base: Option<&std::path::Path>,
    language: Option<&str>,
    tagged_pdf: bool,
    tolerance: Option<f32>,
) -> Result<Vec<u8>, LatexError> {
    match format {
        OutputFormat::Pdf => render_pdf(elements, image_base, language, tagged_pdf, tolerance),
        OutputFormat::Html => html::render(&elements, language),
        OutputFormat::Docx => docx::render(&elements, language),
        OutputFormat::Epub => epub::render(&elements, language),
    }
}

/// Render PDF using the pdfrs backend.
fn render_pdf(
    elements: Vec<TexElement>,
    image_base: Option<&std::path::Path>,
    language: Option<&str>,
    tagged_pdf: bool,
    tolerance: Option<f32>,
) -> Result<Vec<u8>, LatexError> {
    let mut options = PdfRenderOptions {
        image_base_dir: image_base.map(std::path::Path::to_path_buf),
        // Map the babel language to an available pattern set: English (the
        // no-babel default) plus de/fr/es hyphenate; other languages get no
        // hyphenation (wrong patterns are worse than none).
        hyphenation: match language {
            None => Some(pdfrs::hyphenate::HyphenationLang::En),
            Some(l) => pdfrs::hyphenate::HyphenationLang::from_bcp47(l),
        },
        ..Default::default()
    };
    if let Some(badness) = tolerance {
        // TeX \tolerance is in badness units (badness ≈ 100·ratio³);
        // the breaker bounds the glue adjustment ratio directly.
        options.layout = options
            .layout
            .with_paragraph_tolerance((badness / 100.0).cbrt());
    }
    if language.is_some() || tagged_pdf {
        let mut accessibility = options.accessibility.unwrap_or_default();
        if let Some(lang) = language {
            accessibility = accessibility.with_language(lang.to_string());
        }
        if tagged_pdf {
            accessibility = accessibility.with_tagged_pdf(true);
        }
        options.accessibility = Some(accessibility);
    }
    let bytes = render_pdf_bytes(&elements, options)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::TexParser;

    fn sample_elements() -> Vec<TexElement> {
        let tex = r#"\documentclass{article}
\title{Sample}
\author{rtex}
\begin{document}
\section{Intro}
Hello \textbf{world} and $x^2$.
\end{document}
"#;
        let mut parser = TexParser::new(tex.to_string());
        parser.parse()
    }

    #[test]
    fn output_format_parse_and_extension() {
        assert_eq!(OutputFormat::parse("HTML"), Some(OutputFormat::Html));
        assert_eq!(OutputFormat::Html.extension(), "html");
        assert_eq!(
            OutputFormat::Docx.mime_type(),
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        );
    }

    #[test]
    fn render_html_contains_structure() {
        let bytes = render_elements(sample_elements(), OutputFormat::Html).unwrap();
        let html = String::from_utf8(bytes).unwrap();
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("<h2>Intro</h2>"));
        assert!(html.contains("<strong>world</strong>"));
    }

    #[test]
    fn render_html_language_defaults_to_en() {
        let bytes = render_elements(sample_elements(), OutputFormat::Html).unwrap();
        let html = String::from_utf8(bytes).unwrap();
        assert!(html.contains("<html lang=\"en\">"));
    }

    #[test]
    fn render_html_and_epub_use_document_language() {
        let html_bytes = render_elements_in_dir(
            sample_elements(),
            OutputFormat::Html,
            None,
            Some("fr"),
            false,
            None,
        )
        .unwrap();
        let html = String::from_utf8(html_bytes).unwrap();
        assert!(html.contains("<html lang=\"fr\">"));

        let epub_bytes = render_elements_in_dir(
            sample_elements(),
            OutputFormat::Epub,
            None,
            Some("fr"),
            false,
            None,
        )
        .unwrap();
        let opf = zip_entry(&epub_bytes, "OEBPS/content.opf");
        assert!(opf.contains("<dc:language>fr</dc:language>"));
        let chapter = zip_entry(&epub_bytes, "OEBPS/chapter.xhtml");
        assert!(chapter.contains("<html lang=\"fr\">"));
    }

    #[test]
    fn render_epub_language_defaults_to_en() {
        let bytes = render_elements(sample_elements(), OutputFormat::Epub).unwrap();
        let opf = zip_entry(&bytes, "OEBPS/content.opf");
        assert!(opf.contains("<dc:language>en</dc:language>"));
    }

    #[test]
    fn render_docx_carries_document_language() {
        let bytes = render_elements_in_dir(
            sample_elements(),
            OutputFormat::Docx,
            None,
            Some("fr"),
            false,
            None,
        )
        .unwrap();
        let styles = zip_entry(&bytes, "word/styles.xml");
        assert!(styles.contains("<w:lang w:val=\"fr\"/>"));
        let content_types = zip_entry(&bytes, "[Content_Types].xml");
        assert!(content_types.contains("word/styles.xml"));
        let doc_rels = zip_entry(&bytes, "word/_rels/document.xml.rels");
        assert!(doc_rels.contains("styles.xml"));
    }

    #[test]
    fn render_docx_language_defaults_to_en() {
        let bytes = render_elements(sample_elements(), OutputFormat::Docx).unwrap();
        let styles = zip_entry(&bytes, "word/styles.xml");
        assert!(styles.contains("<w:lang w:val=\"en\"/>"));
    }

    /// Read a decompressed entry from a zip archive (EPUB/DOCX) as a String.
    fn zip_entry(bytes: &[u8], name: &str) -> String {
        let cursor = std::io::Cursor::new(bytes.to_vec());
        let mut archive = zip::ZipArchive::new(cursor).expect("valid zip archive");
        let mut file = archive.by_name(name).expect("zip entry exists");
        let mut content = String::new();
        std::io::Read::read_to_string(&mut file, &mut content).expect("utf8 entry");
        content
    }

    #[test]
    fn render_docx_is_zip_archive() {
        let bytes = render_elements(sample_elements(), OutputFormat::Docx).unwrap();
        assert!(bytes.starts_with(b"PK"));
        assert!(bytes.windows(4).any(|w| w == b"word"));
    }

    #[test]
    fn render_epub_has_mimetype() {
        let bytes = render_elements(sample_elements(), OutputFormat::Epub).unwrap();
        assert!(bytes.starts_with(b"PK"));
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("application/epub+zip"));
        assert!(text.contains("chapter.xhtml"));
    }

    #[test]
    fn pdf_uses_pdfrs_backend() {
        let bytes = render_elements(sample_elements(), OutputFormat::Pdf).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        assert!(!bytes.is_empty());
    }

    #[test]
    fn pdf_backend_env_native_is_ignored_and_uses_pdfrs() {
        // SAFETY: This is test-only code that runs in a controlled environment.
        // The environment variable is set and restored within the same test,
        // ensuring no interference with other code.
        unsafe {
            std::env::set_var("RTEX_PDF_BACKEND", "native");
        }
        let bytes = render_elements(sample_elements(), OutputFormat::Pdf).unwrap();
        unsafe {
            std::env::remove_var("RTEX_PDF_BACKEND");
        }
        assert!(bytes.starts_with(b"%PDF"));
        assert!(!bytes.is_empty());
    }
}
