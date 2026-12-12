//! LaTeX parser - converts raw LaTeX source into structured elements.
//!
//! Handles document structure, environments, commands, inline math,
//! display math, lists, tables, and metadata extraction.

use crate::table::Table;
use serde::Serialize;
use std::path::{Path, PathBuf};

mod accents;
mod commands;
mod dispatch;
mod environments;
mod math;
mod text;

/// A structured element parsed from a LaTeX document.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum TexElement {
    /// Plain text content.
    Text(String),
    /// A LaTeX command such as `\title{...}`.
    Command { name: String, args: Vec<String> },
    /// A section or subsection heading.
    Section { level: usize, title: String },
    /// A paragraph break (`\n\n`).
    Paragraph,
    /// Inline math delimited by `$...$`.
    MathInline(String),
    /// Display math from `\begin{equation}` or `$$...$$`.
    MathDisplay(String),
    /// Multi-line display math (`align`, `gather`, `multline`, `cases`).
    /// `lines` contains the formatted per-line content; `kind` records the
    /// source environment for downstream formatting choices.
    MathLines {
        lines: Vec<String>,
        kind: MathLineKind,
    },
    /// A list (`itemize` or `enumerate`).
    ItemList {
        ordered: bool,
        labels: Vec<Option<String>>,
        items: Vec<Vec<TexElement>>,
    },
    /// A `description` list — each item is a (term, body) pair.
    DescriptionList { items: Vec<DescItem> },
    /// A theorem-like block (`theorem`, `lemma`, `proof`, `definition`,
    /// `corollary`, `proposition`, `remark`, `example`). `kind` is the
    /// environment name; `title` is set when `\begin{theorem}[name]` is used;
    /// `body` holds the inner parsed elements.
    Theorem {
        kind: String,
        title: Option<String>,
        body: Vec<TexElement>,
    },
    /// A code block from `lstlisting`.
    CodeBlock(String),
    /// An image inclusion (`\includegraphics`).
    Image {
        path: String,
        width: Option<String>,
        height: Option<String>,
    },
    /// A table from `tabular` or `table` environment.
    Table(Table),
    /// Colored text from `\textcolor{color}{text}`.
    ColoredText { color: String, text: String },
    /// A citation command `\cite{key1,key2}`.
    Citation { keys: Vec<String>, kind: String },
    /// A bibliography list from `thebibliography`.
    Bibliography { entries: Vec<BibEntry> },
    /// A label definition `\label{key}`.
    Label { key: String },
    /// A reference `\ref{key}`.
    Ref { key: String },
    /// A page reference `\pageref{key}`.
    PageRef { key: String },
    /// A centered block from `\begin{center}`.
    Center(Vec<TexElement>),
    /// A table of contents placeholder (`\tableofcontents`).
    TableOfContents,
    /// A list of figures placeholder (`\listoffigures`).
    ListOfFigures,
    /// A list of tables placeholder (`\listoftables`).
    ListOfTables,
    /// A footnote `\footnote{text}`.
    Footnote { text: String },
    /// A caption `\caption{text}` for tables or figures.
    Caption { text: String },
    /// A quote or quotation block (`\begin{quote}` or `\begin{quotation}`).
    Quote(Vec<TexElement>),
    /// An abstract block (`\begin{abstract}`).
    Abstract(Vec<TexElement>),
    /// A forced line break (`\\`).
    LineBreak,
    /// A flush-left block (`\begin{flushleft}`).
    FlushLeft(Vec<TexElement>),
    /// A flush-right block (`\begin{flushright}`).
    FlushRight(Vec<TexElement>),
}

/// A single bibliography entry for `thebibliography`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BibEntry {
    pub key: String,
    pub text: String,
}

/// One entry in a `description` list: a `term` and its body content.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DescItem {
    pub term: String,
    pub body: Vec<TexElement>,
}

/// Multi-line math environment flavour — affects per-line rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum MathLineKind {
    /// `align` / `align*` — lines aligned at `&` (rendered with `&` stripped for now).
    Align,
    /// `gather` / `gather*` — centered, each line independent.
    Gather,
    /// `multline` / `multline*` — first line flush left, last line flush right.
    Multline,
    /// `cases` — piecewise definition with a leading brace and 2-column body.
    Cases,
}

/// Stateful parser for a single LaTeX document.
pub struct TexParser {
    content: String,
    position: usize,
    plugins: Option<crate::plugins::PluginRegistry>,
    base_dir: Option<PathBuf>,
    search_paths: Vec<PathBuf>,
    /// Acronym/glossary entries from `\newacronym`/`\newglossaryentry`:
    /// key → (short form, long form).
    acronyms: std::collections::HashMap<String, (String, String)>,
}

/// Scan raw source for `\newacronym{key}{short}{long}` (with optional
/// `[...]` before the key) and `\newglossaryentry{key}{name=..., ...}`
/// so `\gls`/`\acr*` commands can render real terms.
fn extract_acronyms(content: &str) -> std::collections::HashMap<String, (String, String)> {
    let mut map = std::collections::HashMap::new();
    let mut rest = content;
    while let Some(pos) = rest.find("\\newacronym") {
        rest = &rest[pos + "\\newacronym".len()..];
        let mut fields = Vec::new();
        let mut cursor = rest.trim_start();
        // Optional [...] argument(s), then three {...} groups.
        while let Some(stripped) = cursor.strip_prefix('[') {
            if let Some(end) = stripped.find(']') {
                cursor = stripped[end + 1..].trim_start();
            } else {
                break;
            }
        }
        let mut ok = true;
        for _ in 0..3 {
            let Some(stripped) = cursor.strip_prefix('{') else {
                ok = false;
                break;
            };
            let Some(end) = stripped.find('}') else {
                ok = false;
                break;
            };
            fields.push(stripped[..end].to_string());
            cursor = stripped[end + 1..].trim_start();
        }
        if ok && fields.len() == 3 {
            map.insert(fields[0].clone(), (fields[1].clone(), fields[2].clone()));
        }
    }
    rest = content;
    while let Some(pos) = rest.find("\\newglossaryentry") {
        rest = &rest[pos + "\\newglossaryentry".len()..];
        let cursor = rest.trim_start();
        let Some(stripped) = cursor.strip_prefix('{') else {
            continue;
        };
        let Some(key_end) = stripped.find('}') else {
            continue;
        };
        let key = stripped[..key_end].to_string();
        let Some(opts) = stripped[key_end + 1..].strip_prefix('{') else {
            continue;
        };
        let Some(opts_end) = opts.find('}') else {
            continue;
        };
        // `name=Term` is the display form; the long description is the
        // rest of the option list up to the first top-level comma.
        let opts_body = &opts[..opts_end];
        let name = opts_body
            .split(',')
            .find_map(|f| f.trim().strip_prefix("name="))
            .map(str::trim)
            .unwrap_or("");
        if !name.is_empty() {
            map.insert(key, (name.to_string(), name.to_string()));
        }
    }
    map
}

impl TexParser {
    /// Create a new parser for the given LaTeX source.
    /// Macro definitions (`\newcommand`, `\def`) are extracted and
    /// all macro calls are expanded before structured parsing begins.
    pub fn new(content: String) -> Self {
        let mut store = crate::macros::MacroStore::new();
        let stripped = store.extract_definitions(&content);
        let expanded = store.expand_all(&stripped);
        let acronyms = extract_acronyms(&expanded);
        Self {
            content: expanded,
            position: 0,
            plugins: None,
            base_dir: None,
            search_paths: Vec::new(),
            acronyms,
        }
    }

    /// Create a parser with a plugin registry for custom command and
    /// environment handlers.
    pub fn with_plugins(content: String, plugins: crate::plugins::PluginRegistry) -> Self {
        let mut parser = Self::new(content);
        parser.plugins = Some(plugins);
        parser
    }

    /// Set the base directory for resolving relative paths in `\input`.
    pub fn with_base_dir(mut self, base_dir: &Path) -> Self {
        self.base_dir = Some(base_dir.to_path_buf());
        self
    }

    /// Add directories searched after `base_dir` when resolving `\input{...}`.
    pub fn with_search_paths(mut self, paths: Vec<PathBuf>) -> Self {
        self.search_paths = paths;
        self
    }

    /// Parse the entire document into a sequence of elements.
    pub fn parse(&mut self) -> Vec<TexElement> {
        let mut elements = Vec::new();

        // Extract metadata from preamble before skipping
        elements.extend(self.extract_preamble_metadata());

        self.skip_preamble();

        while self.position < self.content.len() {
            let start_position = self.position;
            if let Some(element) = self.parse_next() {
                // Source-adjacent text concatenates without a space
                // (TeX semantics): a symbol command like `\ss` inside
                // a word must not split it into "Stra ß e". Line and
                // sentence boundaries are already preserved inside the
                // Text content itself (parse_text keeps `\n`).
                match (elements.last_mut(), &element) {
                    (Some(TexElement::Text(prev)), TexElement::Text(next)) => {
                        prev.push_str(next);
                    }
                    _ => elements.push(element),
                }
            }

            if self.position == start_position {
                if let Some(ch) = self.content[self.position..].chars().next() {
                    self.position += ch.len_utf8();
                } else {
                    break;
                }
            }
        }

        elements
    }

    fn extract_preamble_metadata(&mut self) -> Vec<TexElement> {
        let mut metadata = Vec::new();
        let original_position = self.position;

        if let Some(begin_doc) = self.content.find("\\begin{document}") {
            let preamble = &self.content[..begin_doc];

            // Extract all metadata commands using a helper
            for (cmd, offset) in &[("title", 7), ("author", 8), ("date", 6)] {
                if let Some(element) = self.extract_metadata_command(preamble, cmd, *offset) {
                    metadata.push(element);
                }
            }
        }

        self.position = original_position;
        metadata
    }

    fn extract_metadata_command(
        &self,
        preamble: &str,
        cmd: &str,
        offset: usize,
    ) -> Option<TexElement> {
        let search_str = format!("\\{}{{", cmd);
        if let Some(start) = preamble.find(&search_str) {
            let after_cmd = &preamble[start + offset..];
            if let Some(content) = crate::utils::extract_braced_inner(after_cmd) {
                return Some(TexElement::Command {
                    name: cmd.to_string(),
                    args: vec![content],
                });
            }
        }
        None
    }

    /// Skip the document preamble (everything before `\begin{document}`).
    fn skip_preamble(&mut self) {
        if let Some(begin_doc) = self.content.find("\\begin{document}") {
            self.position = begin_doc + "\\begin{document}".len();
        }
    }

    /// Scan the next syntactic construct and return a [`TexElement`].
    fn parse_next(&mut self) -> Option<TexElement> {
        self.skip_comments();

        if self.position >= self.content.len() {
            return None;
        }

        // Terminate parsing at the end of the document body.
        if self.content[self.position..].starts_with("\\end{document}") {
            self.position = self.content.len();
            return None;
        }

        // Bare brace groups: `{}` terminates a command scope
        // (`\LaTeX{} rocks`); a non-empty group scopes its contents,
        // which are parsed normally.
        if self.content[self.position..].starts_with('{') {
            let base = self.position;
            let mut depth = 0usize;
            let mut close = None;
            for (i, ch) in self.content[base..].char_indices() {
                match ch {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            close = Some(base + i);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            self.position += 1; // consume '{'
            let limit = close.unwrap_or(self.content.len());
            while self.position < limit {
                let before = self.position;
                self.skip_comments();
                if self.content[self.position..].starts_with('}') {
                    self.position += 1;
                    return None;
                }
                match self.parse_next() {
                    Some(element) => return Some(element),
                    None => {
                        if self.position == before {
                            self.position += 1;
                        }
                    }
                }
            }
            if close.is_some() && self.content[self.position..].starts_with('}') {
                self.position += 1;
            }
            return None;
        }

        // Ordered dispatch phases. Order is significant: many command
        // prefixes overlap (for example `\cite` must be checked after
        // `\citeauthor`). A phase returning `None` falls through to the
        // next phase ONLY while the position is unchanged; if the phase
        // consumed input (skip commands, `\input` splicing, unknown
        // environments), dispatch stops and the driver re-enters
        // `parse_next` so all phases see the updated content again.
        macro_rules! dispatch {
            ($phase:ident) => {{
                let before = self.position;
                match self.$phase() {
                    Some(element) => return Some(element),
                    None if self.position > before => return None,
                    None => {}
                }
            }};
        }
        dispatch!(try_structure_and_sections);
        dispatch!(try_inline_and_citations);
        dispatch!(try_math_delimiters);
        dispatch!(try_text_accents);
        dispatch!(try_flow_and_breaks);
        dispatch!(try_text_symbols);
        dispatch!(try_links_and_text_cmds);
        dispatch!(try_spacing_and_files);
        dispatch!(try_bibliography_and_skips);
        dispatch!(try_misc_commands);

        // Fallback: plugin commands, unknown commands, blank lines, text.
        let remaining = &self.content[self.position..];
        if remaining.starts_with('\\') {
            if let Some(elem) = self.try_plugin_command() {
                return Some(elem);
            }
            self.parse_unknown_command();
            return None;
        }

        if remaining.starts_with("\n\n") {
            self.position += 2;
            return Some(TexElement::Paragraph);
        }

        self.parse_text()
    }

    /// Advance past `%` comments only (not whitespace).
    fn skip_comments(&mut self) {
        while self.position < self.content.len() {
            let remaining = &self.content[self.position..];
            if remaining.starts_with('%') {
                if let Some(newline) = remaining.find('\n') {
                    self.position += newline + 1;
                } else {
                    self.position = self.content.len();
                }
            } else {
                break;
            }
        }
    }

    /// Advance past whitespace characters and `%` comments.
    fn skip_whitespace_and_comments(&mut self) {
        while self.position < self.content.len() {
            let remaining = &self.content[self.position..];

            if remaining.starts_with('%') {
                if let Some(newline) = remaining.find('\n') {
                    self.position += newline + 1;
                } else {
                    self.position = self.content.len();
                }
            } else if remaining.starts_with(|c: char| c.is_whitespace() && c != '\n') {
                self.position += 1;
            } else {
                break;
            }
        }
    }

    #[allow(clippy::question_mark)]
    fn try_plugin_command(&mut self) -> Option<TexElement> {
        if self.plugins.is_none() {
            return None;
        }

        // Peek command name without advancing.
        let start = self.position + 1; // skip '\'
        let mut name_end = start;
        while name_end < self.content.len() {
            let ch = self.content[name_end..].chars().next()?;
            if ch.is_alphabetic() || ch == '*' {
                name_end += ch.len_utf8();
            } else {
                break;
            }
        }
        let name = self.content[start..name_end].to_string();
        if name.is_empty() {
            return None;
        }

        // Temporarily advance to collect arguments.
        let saved = self.position;
        self.position = name_end;
        self.skip_whitespace_and_comments();

        let mut args = Vec::new();
        while let Some(arg) = self.parse_braced_content() {
            args.push(arg);
            self.skip_whitespace_and_comments();
        }

        // Now borrow plugins mutably, after all self-borrows are done.
        if let Some(plugins) = self.plugins.as_mut()
            && let Some(elem) = plugins.try_command(&name, &args)
        {
            return Some(elem);
        }

        // No plugin handled it — restore position.
        self.position = saved;
        None
    }

    #[allow(clippy::question_mark)]
    fn try_plugin_environment(&mut self, env_name: &str) -> Option<TexElement> {
        if self.plugins.is_none() {
            return None;
        }
        let end_marker = format!("\\end{{{}}}", env_name);
        let body_start = self.position;
        let body_end = self.content[self.position..].find(&end_marker)?;
        let body = self.content[body_start..body_start + body_end].to_string();

        if let Some(plugins) = self.plugins.as_mut()
            && let Some(elem) = plugins.try_environment(env_name, &body)
        {
            self.position = body_start + body_end + end_marker.len();
            return Some(elem);
        }
        None
    }
    /// Read text between matching `{…}` braces and return the inner content.
    fn parse_braced_content(&mut self) -> Option<String> {
        if self.position >= self.content.len() {
            return None;
        }

        let remaining = &self.content[self.position..];

        if !remaining.starts_with('{') {
            return None;
        }

        self.position += 1;
        let content = self.read_until('}');
        self.position += 1;

        Some(content)
    }

    /// Read characters until `delimiter` is found, returning the text before it.
    fn read_until(&mut self, delimiter: char) -> String {
        let start = self.position;
        let mut depth = 0;

        while self.position < self.content.len() {
            if let Some(ch) = self.content[self.position..].chars().next() {
                if ch == '{' {
                    depth += 1;
                } else if ch == '}' {
                    if depth == 0 && delimiter == '}' {
                        break;
                    }
                    if depth > 0 {
                        depth -= 1;
                    }
                } else if ch == delimiter && depth == 0 {
                    break;
                }

                self.position += ch.len_utf8();
            } else {
                break;
            }
        }

        self.content[start..self.position].to_string()
    }

    /// Read characters until `delimiter` is found, returning the text before it.
    fn read_until_str(&mut self, delimiter: &str) -> String {
        let start = self.position;

        while self.position < self.content.len() {
            if self.content[self.position..].starts_with(delimiter) {
                break;
            }
            self.position += self.content[self.position..]
                .chars()
                .next()
                .map(char::len_utf8)
                .unwrap_or(0);
        }

        self.content[start..self.position].to_string()
    }

    /// Advance past everything up to and including `marker`.
    fn skip_until(&mut self, marker: &str) {
        if let Some(pos) = self.content[self.position..].find(marker) {
            self.position += pos + marker.len();
        } else {
            self.position = self.content.len();
        }
    }
}

#[cfg(test)]
mod tests;
