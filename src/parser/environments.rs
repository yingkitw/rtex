//! LaTeX environment parsing — `\begin{...}...\end{...}` blocks
//! and the math/table/list environments they dispatch to.

use super::{BibEntry, DescItem, MathLineKind, TexElement, TexParser};
use crate::table::Table;
use crate::utils::extract_braced;

impl TexParser {
    /// Parse a `\begin{center} … \end{center}` block.
    pub(super) fn parse_center(&mut self) -> Option<TexElement> {
        let end_marker = "\\end{center}";
        let body_start = self.position;
        let body_end = self.content[self.position..].find(end_marker)?;
        let body = self.content[body_start..body_start + body_end].to_string();
        self.position = body_start + body_end + end_marker.len();

        let mut inner_parser = TexParser::new(body);
        let elements = inner_parser.parse();
        Some(TexElement::Center(elements))
    }

    /// Parse a `\begin{quote}` or `\begin{quotation}` block.
    pub(super) fn parse_quote(&mut self, env_name: &str) -> Option<TexElement> {
        let end_marker = format!("\\end{{{}}}", env_name);
        let body_start = self.position;
        let body_end = self.content[self.position..].find(&end_marker)?;
        let body = self.content[body_start..body_start + body_end].to_string();
        self.position = body_start + body_end + end_marker.len();

        let mut inner_parser = TexParser::new(body);
        let elements = inner_parser.parse();
        Some(TexElement::Quote(elements))
    }

    /// Parse a `\begin{abstract}` block.
    pub(super) fn parse_abstract(&mut self) -> Option<TexElement> {
        let end_marker = "\\end{abstract}";
        let body_start = self.position;
        let body_end = self.content[self.position..].find(end_marker)?;
        let body = self.content[body_start..body_start + body_end].to_string();
        self.position = body_start + body_end + end_marker.len();

        let mut inner_parser = TexParser::new(body);
        let elements = inner_parser.parse();
        Some(TexElement::Abstract(elements))
    }

    /// Parse a `\begin{figure} … \end{figure}` block.
    /// Returns the inner content as a `Center` element.
    pub(super) fn parse_figure(&mut self) -> Option<TexElement> {
        let end_marker = "\\end{figure}";
        let body_start = self.position;
        let body_end = self.content[self.position..].find(end_marker)?;
        let body = self.content[body_start..body_start + body_end].to_string();
        self.position = body_start + body_end + end_marker.len();

        let mut inner_parser = TexParser::new(body);
        let elements = inner_parser.parse();
        Some(TexElement::Center(elements))
    }

    /// Parse a `\begin{flushleft} … \end{flushleft}` block.
    pub(super) fn parse_flushleft(&mut self) -> Option<TexElement> {
        let end_marker = "\\end{flushleft}";
        let body_start = self.position;
        let body_end = self.content[self.position..].find(end_marker)?;
        let body = self.content[body_start..body_start + body_end].to_string();
        self.position = body_start + body_end + end_marker.len();

        let mut inner_parser = TexParser::new(body);
        let elements = inner_parser.parse();
        Some(TexElement::FlushLeft(elements))
    }

    /// Parse a `\begin{flushright} … \end{flushright}` block.
    pub(super) fn parse_flushright(&mut self) -> Option<TexElement> {
        let end_marker = "\\end{flushright}";
        let body_start = self.position;
        let body_end = self.content[self.position..].find(end_marker)?;
        let body = self.content[body_start..body_start + body_end].to_string();
        self.position = body_start + body_end + end_marker.len();

        let mut inner_parser = TexParser::new(body);
        let elements = inner_parser.parse();
        Some(TexElement::FlushRight(elements))
    }

    /// Parse a `\begin{minipage}[alignment]{width} … \end{minipage}` block.
    pub(super) fn parse_minipage(&mut self) -> Option<TexElement> {
        // Skip optional [alignment] argument
        self.skip_whitespace_and_comments();
        if self.position < self.content.len() && self.content[self.position..].starts_with('[') {
            self.position += 1;
            let _ = self.read_until(']');
            self.position += 1;
        }
        // Skip {width} argument
        self.skip_whitespace_and_comments();
        if self.position < self.content.len() && self.content[self.position..].starts_with('{') {
            let _ = self.parse_braced_content();
        }

        let end_marker = "\\end{minipage}";
        let body_start = self.position;
        let body_end = self.content[self.position..].find(end_marker)?;
        let body = self.content[body_start..body_start + body_end].to_string();
        self.position = body_start + body_end + end_marker.len();

        let mut inner_parser = TexParser::new(body);
        let elements = inner_parser.parse();
        Some(TexElement::Center(elements))
    }

    /// Parse a `\begin{displaymath} … \end{displaymath}` block.
    pub(super) fn parse_displaymath_env(&mut self) -> Option<TexElement> {
        let content = self.read_until_str("\\end{displaymath}");
        self.position += "\\end{displaymath}".len();
        Some(TexElement::MathDisplay(content.trim().to_string()))
    }

    /// Parse a `\begin{math} … \end{math}` block (inline math).
    pub(super) fn parse_math_env(&mut self) -> Option<TexElement> {
        let content = self.read_until_str("\\end{math}");
        self.position += "\\end{math}".len();
        Some(TexElement::MathInline(content.trim().to_string()))
    }

    /// Parse a `\begin{thebibliography} … \end{thebibliography}` block.
    pub(super) fn parse_thebibliography(&mut self) -> Option<TexElement> {
        // Skip optional argument {number}
        self.skip_whitespace_and_comments();
        if self.content[self.position..].starts_with('{')
            && let Some((_inner, end)) = extract_braced(&self.content, self.position)
        {
            self.position = end;
        }

        let mut entries = Vec::new();
        let end_marker = "\\end{thebibliography}";

        while self.position < self.content.len() {
            self.skip_whitespace_and_comments();
            let remaining = &self.content[self.position..];

            if remaining.starts_with(end_marker) {
                self.position += end_marker.len();
                break;
            }

            if remaining.starts_with("\\bibitem") {
                self.position += "\\bibitem".len();
                self.skip_whitespace_and_comments();

                let key = if self.content[self.position..].starts_with('{') {
                    self.parse_braced_content().unwrap_or_default()
                } else {
                    // Plain key (no braces)
                    let start = self.position;
                    while self.position < self.content.len() {
                        if let Some(ch) = self.content[self.position..].chars().next() {
                            if ch.is_whitespace() || ch == '\\' {
                                break;
                            }
                            self.position += ch.len_utf8();
                        } else {
                            break;
                        }
                    }
                    self.content[start..self.position].to_string()
                };
                self.skip_whitespace_and_comments();

                // Read text until next \bibitem or \end
                let text_start = self.position;
                while self.position < self.content.len() {
                    let rem = &self.content[self.position..];
                    if rem.starts_with("\\bibitem") || rem.starts_with(end_marker) {
                        break;
                    }
                    if let Some(ch) = rem.chars().next() {
                        self.position += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                let text = self.content[text_start..self.position].trim().to_string();
                entries.push(BibEntry { key, text });
            } else {
                // Skip unknown content
                if let Some(ch) = remaining.chars().next() {
                    self.position += ch.len_utf8();
                }
            }
        }

        Some(TexElement::Bibliography { entries })
    }

    /// Parse an environment: dispatch to the concrete parser based on the name.
    pub(super) fn parse_environment(&mut self) -> Option<TexElement> {
        self.position += "\\begin{".len();

        let env_name = self.read_until('}');
        self.position += 1;

        match env_name.as_str() {
            "itemize" => self.parse_itemize(false),
            "description" => self.parse_description(),
            "enumerate" => self.parse_itemize(true),
            "theorem" | "lemma" | "proof" | "definition" | "corollary" | "proposition"
            | "remark" | "example" => self.parse_theorem(&env_name),
            "equation" => self.parse_equation(),
            "equation*" => self.parse_equation(),
            "align" => self.parse_math_lines(&env_name, MathLineKind::Align),
            "align*" => self.parse_math_lines(&env_name, MathLineKind::Align),
            "gather" => self.parse_math_lines(&env_name, MathLineKind::Gather),
            "gather*" => self.parse_math_lines(&env_name, MathLineKind::Gather),
            "multline" => self.parse_math_lines(&env_name, MathLineKind::Multline),
            "multline*" => self.parse_math_lines(&env_name, MathLineKind::Multline),
            "cases" => self.parse_math_lines(&env_name, MathLineKind::Cases),
            "lstlisting" => self.parse_lstlisting(&env_name),
            "verbatim" => self.parse_lstlisting(&env_name),
            "tabular" => self.parse_tabular(),
            "tabular*" => self.parse_tabular_star(),
            "tabularx" => self.parse_tabularx(),
            "longtable" | "longtable*" => self.parse_tabular_named("longtable"),
            "array" => self.parse_array_env(),
            "table" => self.parse_table(),
            "table*" => self.parse_table(),
            "thebibliography" => self.parse_thebibliography(),
            "center" => self.parse_center(),
            "quote" | "quotation" => self.parse_quote(&env_name),
            "abstract" => self.parse_abstract(),
            "figure" => self.parse_figure(),
            "figure*" => self.parse_figure(),
            "subfigure" | "subfig" => self.parse_subfigure(&env_name),
            "flushleft" => self.parse_flushleft(),
            "flushright" => self.parse_flushright(),
            "minipage" => self.parse_minipage(),
            "displaymath" => self.parse_displaymath_env(),
            "math" => self.parse_math_env(),
            "eqnarray" | "eqnarray*" | "split" | "aligned" | "alignat" | "alignat*" | "flalign"
            | "flalign*" => self.parse_math_lines(&env_name, MathLineKind::Align),
            "gathered" => self.parse_math_lines(&env_name, MathLineKind::Gather),
            "comment" => self.parse_comment_env(),
            "multicols" => self.parse_multicols(),
            "wrapfigure" => self.parse_wrapfigure(),
            "wraptable" => self.parse_wraptable(),
            "tabbing" => self.parse_tabbing(),
            "algorithm" | "algorithm*" => self.parse_algorithm(&env_name),
            "algorithmic" => self.parse_algorithmic(),
            "alltt" => self.parse_alltt(),
            _ => {
                if let Some(elem) = self.try_plugin_environment(&env_name) {
                    return Some(elem);
                }
                self.skip_until(&format!("\\end{{{}}}", env_name));
                None
            }
        }
    }

    /// Parse `\begin{itemize}` / `\begin{enumerate}` and their `\item`s.
    pub(super) fn parse_itemize(&mut self, ordered: bool) -> Option<TexElement> {
        let mut items: Vec<Vec<TexElement>> = Vec::new();
        let mut labels: Vec<Option<String>> = Vec::new();
        let end_marker = if ordered {
            "\\end{enumerate}"
        } else {
            "\\end{itemize}"
        };

        while self.position < self.content.len() {
            self.skip_whitespace_and_comments();

            let remaining = &self.content[self.position..];

            if remaining.starts_with(end_marker) {
                self.position += end_marker.len();
                break;
            }

            if remaining.starts_with("\\item") {
                self.position += "\\item".len();
                self.skip_whitespace_and_comments();

                // Check for optional [label]
                let label = if self.content[self.position..].starts_with('[') {
                    self.position += 1;
                    let label_text = self.read_until(']');
                    self.position += 1; // skip ]
                    self.skip_whitespace_and_comments();
                    Some(label_text)
                } else {
                    None
                };

                let mut item_content = Vec::new();

                while self.position < self.content.len() {
                    let remaining = &self.content[self.position..];

                    if remaining.starts_with("\\item") || remaining.starts_with(end_marker) {
                        break;
                    }

                    if let Some(elem) = self.parse_next() {
                        item_content.push(elem);
                    } else {
                        break;
                    }
                }

                labels.push(label);
                items.push(item_content);
            } else {
                self.position += 1;
            }
        }

        Some(TexElement::ItemList {
            ordered,
            labels,
            items,
        })
    }

    /// Parse `\begin{description} … \end{description}`.
    ///
    /// Each `\item[term]` produces a (term, body) pair. `\item` without
    /// a label is permitted and gets an empty term.
    pub(super) fn parse_description(&mut self) -> Option<TexElement> {
        let end_marker = "\\end{description}";
        let mut items: Vec<DescItem> = Vec::new();

        while self.position < self.content.len() {
            self.skip_whitespace_and_comments();

            let remaining = &self.content[self.position..];

            if remaining.starts_with(end_marker) {
                self.position += end_marker.len();
                break;
            }

            if remaining.starts_with("\\item") {
                self.position += "\\item".len();
                self.skip_whitespace_and_comments();

                let term = if self.content[self.position..].starts_with('[') {
                    self.position += 1;
                    let label_text = self.read_until(']');
                    self.position += 1;
                    self.skip_whitespace_and_comments();
                    label_text
                } else {
                    String::new()
                };

                let mut body: Vec<TexElement> = Vec::new();
                while self.position < self.content.len() {
                    let remaining = &self.content[self.position..];

                    if remaining.starts_with("\\item") || remaining.starts_with(end_marker) {
                        break;
                    }

                    if let Some(elem) = self.parse_next() {
                        body.push(elem);
                    } else {
                        break;
                    }
                }

                items.push(DescItem { term, body });
            } else {
                self.position += 1;
            }
        }

        Some(TexElement::DescriptionList { items })
    }

    /// Parse `\begin{equation} … \end{equation}`.
    pub(super) fn parse_equation(&mut self) -> Option<TexElement> {
        let content = self.read_until_str("\\end{equation}");
        self.position += "\\end{equation}".len();

        Some(TexElement::MathDisplay(content.trim().to_string()))
    }

    /// Parse a theorem-like environment (`theorem`, `lemma`, `proof`,
    /// `definition`, `corollary`, `proposition`, `remark`, `example`).
    ///
    /// The optional `[title]` argument on the begin line is captured as
    /// `title`; otherwise the body is rendered with just the kind name.
    pub(super) fn parse_theorem(&mut self, kind: &str) -> Option<TexElement> {
        // Optional `[title]` argument.
        self.skip_whitespace_and_comments();
        let mut title: Option<String> = None;
        if self.content[self.position..].starts_with('[') {
            self.position += 1;
            let t = self.read_until(']');
            self.position += 1;
            self.skip_whitespace_and_comments();
            if !t.is_empty() {
                title = Some(t);
            }
        }

        let end_marker = format!("\\end{{{kind}}}");
        let body = self.read_until_str(&end_marker);
        self.position += end_marker.len();

        let mut inner = TexParser::new(body);
        let body_elements = inner.parse();
        Some(TexElement::Theorem {
            kind: kind.to_string(),
            title,
            body: body_elements,
        })
    }

    /// Parse a multi-line math environment (`align`, `gather`, `multline`,
    /// `cases`, and their starred variants).
    ///
    /// The body is split on `\\`. For each non-empty line:
    /// - `align`/`gather`/`multline`: `&` alignment markers are stripped.
    /// - `cases`: the `&` separator splits the value from the condition;
    ///   each line is rendered as `{ value  if  condition`.
    pub(super) fn parse_math_lines(
        &mut self,
        env_name: &str,
        kind: MathLineKind,
    ) -> Option<TexElement> {
        // The end marker MUST derive from the actual environment name:
        // `\begin{eqnarray}` ends at `\end{eqnarray}`, not `\end{align}`
        // (same lesson as the verbatim end-tag bug).
        let end_marker = format!("\\end{{{env_name}}}");
        if !self.content[self.position..].contains(&end_marker) {
            return None;
        }
        let body = self.read_until_str(&end_marker);
        self.position += end_marker.len();

        Some(Self::build_math_lines(&body, kind))
    }

    /// Build a `MathLines` element from a math environment body, splitting
    /// on `\\` and formatting each line for its environment kind. Pure
    /// function — does not touch `self`.
    pub(super) fn build_math_lines(body: &str, kind: MathLineKind) -> TexElement {
        let mut lines: Vec<String> = Vec::new();
        for raw_line in body.split("\\\\") {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            let formatted = match kind {
                MathLineKind::Cases => Self::format_cases_line(line),
                MathLineKind::Align => line.replace('&', " & "),
                _ => line.replace('&', "  "),
            };
            lines.push(formatted);
        }

        if lines.is_empty() {
            return TexElement::MathDisplay(String::new());
        }
        if lines.len() == 1 {
            return TexElement::MathDisplay(lines.into_iter().next().unwrap_or_default());
        }
        TexElement::MathLines { lines, kind }
    }

    /// Format a single `\begin{cases}` line: `{ value  if  condition`.
    /// If `rhs` already starts with `if`, the connector is omitted.
    pub(super) fn format_cases_line(line: &str) -> String {
        let parts: Vec<&str> = line.split('&').collect();
        let lhs = parts.first().copied().unwrap_or("").trim();
        let rhs = parts.get(1).copied().unwrap_or("").trim();
        if rhs.is_empty() {
            format!("{{ {lhs}")
        } else if rhs.starts_with("\\text{if") || rhs.to_ascii_lowercase().starts_with("if ") {
            format!("{{ {lhs}  {rhs}")
        } else {
            format!("{{ {lhs}  if  {rhs}")
        }
    }

    /// Handle display-math content (`\[...\]`) that contains a `\begin{cases}`
    /// block by splitting it into: prefix text + MathLines(cases) + suffix text.
    /// Since `parse_next` returns a single element, we fold the prefix onto
    /// the first case line so the cases environment renders with leading
    /// context.
    pub(super) fn split_display_math_with_cases(&mut self, content: &str) -> Option<TexElement> {
        self.split_math_with_cases(content, true)
    }

    /// Same as `split_display_math_with_cases`, for inline math `\(`...`\)`.
    pub(super) fn split_inline_math_with_cases(&mut self, content: &str) -> Option<TexElement> {
        self.split_math_with_cases(content, false)
    }

    pub(super) fn split_math_with_cases(
        &mut self,
        content: &str,
        _is_display: bool,
    ) -> Option<TexElement> {
        let begin = "\\begin{cases}";
        let end = "\\end{cases}";
        let begin_idx = content.find(begin)?;
        let after_begin = begin_idx + begin.len();
        let end_rel = content[after_begin..].find(end)?;
        let cases_body = &content[after_begin..after_begin + end_rel];

        let prefix = content[..begin_idx].trim();
        let suffix = content[after_begin + end_rel + end.len()..].trim();

        // Format the cases block as if encountered at top level.
        let cases_elem = Self::build_math_lines(cases_body, MathLineKind::Cases);

        // Merge prefix (and suffix) into the cases element so the renderer
        // sees a single element rather than a sequence.
        match cases_elem {
            TexElement::MathDisplay(text) => {
                let mut merged = String::new();
                if !prefix.is_empty() {
                    merged.push_str(prefix);
                    merged.push(' ');
                }
                merged.push_str(&text);
                if !suffix.is_empty() {
                    merged.push(' ');
                    merged.push_str(suffix);
                }
                Some(TexElement::MathDisplay(merged))
            }
            TexElement::MathLines { mut lines, kind } => {
                if !prefix.is_empty() {
                    if let Some(first) = lines.first_mut() {
                        let mut combined = String::with_capacity(prefix.len() + first.len() + 1);
                        combined.push_str(prefix);
                        combined.push(' ');
                        combined.push_str(first);
                        *first = combined;
                    } else {
                        lines.push(prefix.to_string());
                    }
                }
                if !suffix.is_empty() {
                    if let Some(last) = lines.last_mut() {
                        last.push(' ');
                        last.push_str(suffix);
                    } else {
                        lines.push(suffix.to_string());
                    }
                }
                Some(TexElement::MathLines { lines, kind })
            }
            other => Some(other),
        }
    }

    /// Parse `\begin{lstlisting}` or `\begin{verbatim}`.
    pub(super) fn parse_lstlisting(&mut self, env_name: &str) -> Option<TexElement> {
        // Strip the optional `[language=...]` argument on the begin line.
        self.skip_whitespace_and_comments();
        if self.content[self.position..].starts_with('[') {
            self.position += 1;
            let _ = self.read_until(']');
            self.position += 1;
            self.skip_whitespace_and_comments();
        }
        let end_marker = format!("\\end{{{env_name}}}");
        let content = self.read_until_str(&end_marker);
        self.position += end_marker.len();

        Some(TexElement::CodeBlock(content.trim().to_string()))
    }

    /// Parse `\begin{tabular} … \end{tabular}`.
    pub(super) fn parse_tabular(&mut self) -> Option<TexElement> {
        self.parse_tabular_named("tabular")
    }

    /// Parse a `tabular`-family body. The end marker MUST derive from
    /// the actual environment name (`longtable` ends at
    /// `\end{longtable}`), per the shared-end-marker anti-pattern.
    pub(super) fn parse_tabular_named(&mut self, env_name: &str) -> Option<TexElement> {
        let end_marker = format!("\\end{{{env_name}}}");
        let raw = self.read_until_str(&end_marker);
        self.position += end_marker.len();

        // Extract column spec from the start of raw content: {lc|r}...
        let (spec, body) = if let Some(end) = raw.find('}') {
            (&raw[..=end], &raw[end + 1..])
        } else {
            ("", raw.as_str())
        };

        Some(TexElement::Table(Table::parse(spec, body)))
    }

    /// Parse `\begin{tabular*}{width}{col spec} … \end{tabular*}`.
    pub(super) fn parse_tabular_star(&mut self) -> Option<TexElement> {
        // Skip the width argument {width}
        self.skip_whitespace_and_comments();
        let _ = self.parse_braced_content();
        let raw = self.read_until_str("\\end{tabular*}");
        self.position += "\\end{tabular*}".len();
        let (spec, body) = if let Some(end) = raw.find('}') {
            (&raw[..=end], &raw[end + 1..])
        } else {
            ("", raw.as_str())
        };
        Some(TexElement::Table(Table::parse(spec, body)))
    }

    /// Parse `\begin{tabularx}{width}{col spec} … \end{tabularx}`.
    pub(super) fn parse_tabularx(&mut self) -> Option<TexElement> {
        // Skip the width argument {width}
        self.skip_whitespace_and_comments();
        let _ = self.parse_braced_content();
        let raw = self.read_until_str("\\end{tabularx}");
        self.position += "\\end{tabularx}".len();
        let (spec, body) = if let Some(end) = raw.find('}') {
            (&raw[..=end], &raw[end + 1..])
        } else {
            ("", raw.as_str())
        };
        Some(TexElement::Table(Table::parse(spec, body)))
    }

    /// Parse `\begin{array}{col spec} … \end{array}` — math array environment.
    pub(super) fn parse_array_env(&mut self) -> Option<TexElement> {
        let raw = self.read_until_str("\\end{array}");
        self.position += "\\end{array}".len();
        let (spec, body) = if let Some(end) = raw.find('}') {
            (&raw[..=end], &raw[end + 1..])
        } else {
            ("", raw.as_str())
        };
        Some(TexElement::Table(Table::parse(spec, body)))
    }

    /// Parse `\begin{comment} … \end{comment}` — content is silently discarded.
    pub(super) fn parse_comment_env(&mut self) -> Option<TexElement> {
        self.skip_until("\\end{comment}");
        None
    }

    /// Parse `\begin{multicols}{n} … \end{multicols}` — multi-column layout.
    pub(super) fn parse_multicols(&mut self) -> Option<TexElement> {
        self.skip_whitespace_and_comments();
        let _ = self.parse_braced_content();
        let end_marker = "\\end{multicols}";
        let content = self.read_until_str(end_marker);
        self.position += end_marker.len();
        let mut sub_parser = TexParser::new(content);
        let inner = sub_parser.parse();
        Some(TexElement::Command {
            name: "multicols".to_string(),
            args: vec![
                inner
                    .iter()
                    .map(|e| format!("{e:?}"))
                    .collect::<Vec<_>>()
                    .join(""),
            ],
        })
    }

    /// Parse `\begin{wrapfigure}{pos}{width} … \end{wrapfigure}` — wrapping figure.
    pub(super) fn parse_wrapfigure(&mut self) -> Option<TexElement> {
        self.skip_whitespace_and_comments();
        let _ = self.parse_braced_content();
        self.skip_whitespace_and_comments();
        let _ = self.parse_braced_content();
        let end_marker = "\\end{wrapfigure}";
        let content = self.read_until_str(end_marker);
        self.position += end_marker.len();
        let mut sub_parser = TexParser::new(content);
        let inner = sub_parser.parse();
        Some(TexElement::Center(inner))
    }

    /// Parse `\begin{wraptable}{pos}{width} … \end{wraptable}` — wrapping table.
    pub(super) fn parse_wraptable(&mut self) -> Option<TexElement> {
        self.skip_whitespace_and_comments();
        let _ = self.parse_braced_content();
        self.skip_whitespace_and_comments();
        let _ = self.parse_braced_content();
        let end_marker = "\\end{wraptable}";
        let content = self.read_until_str(end_marker);
        self.position += end_marker.len();
        if let Some(tabular_start) = content.find("\\begin{tabular}") {
            let after_begin = &content[tabular_start + "\\begin{tabular}".len()..];
            let (spec, body_with_end) = if let Some(end) = after_begin.find('}') {
                (&after_begin[..=end], &after_begin[end + 1..])
            } else {
                ("", after_begin)
            };
            if let Some(tabular_end) = body_with_end.find("\\end{tabular}") {
                let body = &body_with_end[..tabular_end];
                return Some(TexElement::Table(Table::parse(spec, body)));
            }
        }
        Some(TexElement::Text(String::new()))
    }

    /// Parse `\begin{tabbing} … \end{tabbing}` — tab stop alignment.
    pub(super) fn parse_tabbing(&mut self) -> Option<TexElement> {
        let end_marker = "\\end{tabbing}";
        let content = self.read_until_str(end_marker);
        self.position += end_marker.len();
        let mut sub_parser = TexParser::new(content);
        let inner = sub_parser.parse();
        Some(TexElement::Center(inner))
    }

    /// Parse `\begin{algorithm} … \end{algorithm}` — algorithm float.
    pub(super) fn parse_algorithm(&mut self, env_name: &str) -> Option<TexElement> {
        let end_marker = format!("\\end{{{env_name}}}");
        let content = self.read_until_str(&end_marker);
        self.position += end_marker.len();
        let mut sub_parser = TexParser::new(content);
        let inner = sub_parser.parse();
        Some(TexElement::Center(inner))
    }

    /// Parse `\begin{algorithmic} … \end{algorithmic}` — algorithmic pseudocode.
    pub(super) fn parse_algorithmic(&mut self) -> Option<TexElement> {
        let end_marker = "\\end{algorithmic}";
        let content = self.read_until_str(end_marker);
        self.position += end_marker.len();
        let mut sub_parser = TexParser::new(content);
        let inner = sub_parser.parse();
        Some(TexElement::Center(inner))
    }

    /// Parse `\begin{alltt} … \end{alltt}` — like verbatim but allows commands.
    pub(super) fn parse_alltt(&mut self) -> Option<TexElement> {
        let end_marker = "\\end{alltt}";
        let content = self.read_until_str(end_marker);
        self.position += end_marker.len();
        let mut sub_parser = TexParser::new(content);
        let inner = sub_parser.parse();
        Some(TexElement::CodeBlock(
            inner
                .iter()
                .map(|e| match e {
                    TexElement::Text(t) => t.clone(),
                    _ => format!("{e:?}"),
                })
                .collect::<Vec<_>>()
                .join(""),
        ))
    }

    /// Parse `\begin{subfigure}{width} … \end{subfigure}` — sub-figure container.
    pub(super) fn parse_subfigure(&mut self, env_name: &str) -> Option<TexElement> {
        // Skip the width argument {width}
        self.skip_whitespace_and_comments();
        let _ = self.parse_braced_content();
        let end_marker = format!("\\end{{{env_name}}}");
        let content = self.read_until_str(&end_marker);
        self.position += end_marker.len();
        let mut sub_parser = TexParser::new(content);
        let inner = sub_parser.parse();
        Some(TexElement::Command {
            name: "subfigure".to_string(),
            args: vec![
                inner
                    .iter()
                    .map(|e| format!("{e:?}"))
                    .collect::<Vec<_>>()
                    .join(""),
            ],
        })
    }

    /// Parse `\begin{table} … \end{table}` (extracts the inner tabular).
    pub(super) fn parse_table(&mut self) -> Option<TexElement> {
        let content = self.read_until_str("\\end{table}");
        self.position += "\\end{table}".len();

        // Look for tabular, tabular*, or tabularx within table
        for (begin_marker, end_marker) in &[
            ("\\begin{tabular*}", "\\end{tabular*}"),
            ("\\begin{tabularx}", "\\end{tabularx}"),
            ("\\begin{tabular}", "\\end{tabular}"),
        ] {
            if let Some(tabular_start) = content.find(begin_marker) {
                let after_begin = &content[tabular_start + begin_marker.len()..];
                // For tabular* and tabularx, skip the width arg {width}
                let after_width = if begin_marker.contains('*') || begin_marker.contains('x') {
                    if let Some(width_end) = after_begin.find('}') {
                        &after_begin[width_end + 1..]
                    } else {
                        after_begin
                    }
                } else {
                    after_begin
                };
                let (spec, body_with_end) = if let Some(end) = after_width.find('}') {
                    (&after_width[..=end], &after_width[end + 1..])
                } else {
                    ("", after_width)
                };
                if let Some(tabular_end) = body_with_end.find(end_marker) {
                    let body = &body_with_end[..tabular_end];
                    return Some(TexElement::Table(Table::parse(spec, body)));
                }
            }
        }

        Some(TexElement::Text(String::new()))
    }
}
