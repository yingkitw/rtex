//! Command dispatch phases — the ordered `try_*` probes `parse_next` runs
//! before falling back to plain text. Each returns `Some(element)` when it
//! consumes input, `None` to let the next phase try.

use super::accents;
use super::{TexElement, TexParser};

/// Skip-commands that take a TeX register assignment value
/// (`\cmd=<dimen>` or `\cmd <number>`). After these, an optional
/// `=`/number/unit must be consumed or it leaks into the text as
/// literal output (`\tolerance=200` used to render "=200").
const NUMERIC_SKIPS: &[&str] = &[
    "\\baselinestretch",
    "\\linespread",
    "\\columnsep",
    "\\textwidth",
    "\\linewidth",
    "\\paperwidth",
    "\\paperheight",
    "\\textheight",
    "\\unitlength",
    "\\tabcolsep",
    "\\arraycolsep",
    "\\arrayrulewidth",
    "\\doublerulesep",
    "\\arraystretch",
    "\\baselineskip",
    "\\topskip",
    "\\bottomskip",
    "\\parindent",
    "\\parskip",
    "\\headheight",
    "\\headsep",
    "\\footskip",
    "\\topmargin",
    "\\bottommargin",
    "\\leftmargin",
    "\\rightmargin",
    "\\oddsidemargin",
    "\\evensidemargin",
    "\\marginparwidth",
    "\\marginparsep",
    "\\marginparpush",
    "\\floatsep",
    "\\intextsep",
    "\\textfloatsep",
    "\\abovecaptionskip",
    "\\belowcaptionskip",
    "\\widowpenalty",
    "\\clubpenalty",
    "\\interlinepenalty",
    "\\hyphenpenalty",
    "\\exhyphenpenalty",
    "\\brokenpenalty",
    "\\floatingpenalty",
    "\\tolerance",
    "\\pretolerance",
    "\\emergencystretch",
    "\\hbadness",
    "\\vbadness",
];

impl TexParser {
    /// Consume an optional register-assignment value after a skip-command:
    /// `=` (optional), sign (optional), digits/decimal, unit letters
    /// (optional). Leaves `self.position` unchanged when no number follows.
    fn consume_assignment_value(&mut self) {
        let bytes = self.content.as_bytes();
        let mut i = self.position;
        while i < bytes.len() && bytes[i] == b' ' {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i] == b' ' {
                i += 1;
            }
        }
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let digits_start = i;
        while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
            i += 1;
        }
        if i == digits_start {
            return;
        }
        while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
            i += 1;
        }
        self.position = i;
    }

    /// Parse document structure: sections, title block, TOC placeholders, environments.
    ///
    /// Returns `None` when nothing matched, or when input was consumed
    /// that produces no element (skip commands); both fall through to
    /// the next dispatch phase.
    pub(super) fn try_structure_and_sections(&mut self) -> Option<TexElement> {
        let remaining = &self.content[self.position..];
        if remaining.starts_with("\\part") {
            return self.parse_section(0);
        }

        if remaining.starts_with("\\chapter") {
            return self.parse_section(6);
        }

        if remaining.starts_with("\\section") {
            return self.parse_section(1);
        }

        if remaining.starts_with("\\subsection") {
            return self.parse_section(2);
        }

        if remaining.starts_with("\\subsubsection") {
            return self.parse_section(3);
        }

        if remaining.starts_with("\\paragraph") {
            return self.parse_section(4);
        }

        if remaining.starts_with("\\subparagraph") {
            return self.parse_section(5);
        }

        if remaining.starts_with("\\title") {
            return self.parse_command("title");
        }

        if remaining.starts_with("\\author") {
            return self.parse_command("author");
        }

        if remaining.starts_with("\\date") {
            return self.parse_command("date");
        }

        if remaining.starts_with("\\maketitle") {
            self.position += "\\maketitle".len();
            return Some(TexElement::Command {
                name: "maketitle".to_string(),
                args: vec![],
            });
        }

        if remaining.starts_with("\\tableofcontents") {
            self.position += "\\tableofcontents".len();
            return Some(TexElement::TableOfContents);
        }

        if remaining.starts_with("\\listoffigures") {
            self.position += "\\listoffigures".len();
            return Some(TexElement::ListOfFigures);
        }

        if remaining.starts_with("\\listoftables") {
            self.position += "\\listoftables".len();
            return Some(TexElement::ListOfTables);
        }

        if remaining.starts_with("\\begin{") {
            return self.parse_environment();
        }

        None
    }

    /// Parse inline styling, citations, labels and cross-references.
    ///
    /// Returns `None` when nothing matched, or when input was consumed
    /// that produces no element (skip commands); both fall through to
    /// the next dispatch phase.
    pub(super) fn try_inline_and_citations(&mut self) -> Option<TexElement> {
        let remaining = &self.content[self.position..];
        if remaining.starts_with("\\textcolor") {
            return self.parse_textcolor();
        }

        if remaining.starts_with("\\texttt{")
            || remaining.starts_with("\\textbf{")
            || remaining.starts_with("\\textit{")
            || remaining.starts_with("\\emph{")
        {
            return self.parse_text_command();
        }

        if remaining.starts_with("\\includegraphics") {
            return self.parse_includegraphics();
        }

        if remaining.starts_with("\\nocite") {
            return self.parse_nocite();
        }

        // Biblatex citation variants — must be checked before \cite
        // since \citeauthor, \citeyear, \citetitle start with \cite.
        // Starred variants must be checked BEFORE their unstarred counterparts:
        // \citeauthor* starts with \citeauthor, and the unstarred check has a
        // `return` so it would swallow the input before the starred check runs.
        if remaining.starts_with("\\textcite") {
            return self.parse_cite_variant("\\textcite");
        }
        if remaining.starts_with("\\parencite") {
            return self.parse_cite_variant("\\parencite");
        }
        if remaining.starts_with("\\footcite") {
            return self.parse_cite_variant("\\footcite");
        }
        if remaining.starts_with("\\citeauthor*") {
            return self.parse_cite_variant("\\citeauthor*");
        }
        if remaining.starts_with("\\citeauthor") {
            return self.parse_cite_variant("\\citeauthor");
        }
        if remaining.starts_with("\\citeyear*") {
            return self.parse_cite_variant("\\citeyear*");
        }
        if remaining.starts_with("\\citeyear") {
            return self.parse_cite_variant("\\citeyear");
        }
        if remaining.starts_with("\\citetitle") {
            return self.parse_cite_variant("\\citetitle");
        }
        if remaining.starts_with("\\fullcite") {
            return self.parse_cite_variant("\\fullcite");
        }
        if remaining.starts_with("\\autocite*") {
            return self.parse_cite_variant("\\autocite*");
        }
        if remaining.starts_with("\\autocite") {
            return self.parse_cite_variant("\\autocite");
        }
        if remaining.starts_with("\\notecite") {
            return self.parse_cite_variant("\\notecite");
        }
        if remaining.starts_with("\\supercite") {
            return self.parse_cite_variant("\\supercite");
        }
        if remaining.starts_with("\\fnotecite") {
            return self.parse_cite_variant("\\fnotecite");
        }
        if remaining.starts_with("\\volcite") {
            return self.parse_cite_variant("\\volcite");
        }
        if remaining.starts_with("\\smartcite") {
            return self.parse_cite_variant("\\smartcite");
        }
        if remaining.starts_with("\\cite*") {
            return self.parse_cite_variant("\\cite*");
        }

        if remaining.starts_with("\\cite") {
            return self.parse_cite();
        }

        if remaining.starts_with("\\label") {
            return self.parse_label();
        }

        if remaining.starts_with("\\eqref")
            || remaining.starts_with("\\autoref")
            || remaining.starts_with("\\nameref")
            || remaining.starts_with("\\cref")
            || remaining.starts_with("\\Cref")
            || (remaining.starts_with("\\ref") && !remaining.starts_with("\\reflectbox"))
        {
            return self.parse_ref();
        }

        if remaining.starts_with("\\pageref") {
            return self.parse_pageref();
        }

        // Glossaries / acronyms — render from the scanned definitions
        // (`extract_acronyms`); unknown keys fall back to the key text.
        if remaining.starts_with("\\gls{")
            || remaining.starts_with("\\glspl{")
            || remaining.starts_with("\\Gls{")
            || remaining.starts_with("\\GLS{")
            || remaining.starts_with("\\acrshort{")
            || remaining.starts_with("\\acrlong{")
            || remaining.starts_with("\\acrfull{")
        {
            let name_end = remaining.find('{').unwrap_or(1);
            let name = remaining[1..name_end].to_string();
            self.position += name_end + 1;
            let key = self.read_until('}');
            self.position += 1;
            let (short, long) = match self.acronyms.get(&key) {
                Some((s, l)) => (s.clone(), l.clone()),
                None => (key.clone(), key),
            };
            let text = match name.as_str() {
                "acrlong" => long,
                "acrfull" => format!("{long} ({short})"),
                "Gls" => {
                    let mut c = short.chars();
                    match c.next() {
                        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                        None => short,
                    }
                }
                "GLS" => short.to_uppercase(),
                "glspl" => format!("{short}s"),
                _ => short,
            };
            return Some(TexElement::Text(text));
        }
        // Definitions appearing in the body are consumed silently (the
        // pre-parse scan already harvested them). Consume the optional
        // [...] and ALL braced groups, or leftovers leak as text.
        if remaining.starts_with("\\newacronym") || remaining.starts_with("\\newglossaryentry") {
            self.position += if remaining.starts_with("\\newacronym") {
                "\\newacronym".len()
            } else {
                "\\newglossaryentry".len()
            };
            self.skip_whitespace_and_comments();
            if self.content[self.position..].starts_with('[') {
                self.position += 1;
                let _ = self.read_until(']');
                self.position += 1;
                self.skip_whitespace_and_comments();
            }
            while self.content[self.position..].starts_with('{') {
                let _ = self.parse_braced_content();
                self.skip_whitespace_and_comments();
            }
            return None;
        }

        // \todo[...]{note} — todonotes margin note: consumed, no output.
        if remaining.starts_with("\\todo") {
            self.position += "\\todo".len();
            self.skip_whitespace_and_comments();
            if self.content[self.position..].starts_with('[') {
                self.position += 1;
                let _ = self.read_until(']');
                self.position += 1;
                self.skip_whitespace_and_comments();
            }
            if self.content[self.position..].starts_with('{') {
                let _ = self.parse_braced_content();
            }
            return None;
        }

        // \footref{key} — a reference to a footnote label.
        if remaining.starts_with("\\footref{") {
            self.position += "\\footref".len();
            self.skip_whitespace_and_comments();
            let key = self.parse_braced_content().unwrap_or_default();
            return Some(TexElement::Ref { key });
        }

        None
    }

    /// Parse dollar-delimited inline math and TeX-style display/inline math.
    ///
    /// Returns `None` when nothing matched, or when input was consumed
    /// that produces no element (skip commands); both fall through to
    /// the next dispatch phase.
    pub(super) fn try_math_delimiters(&mut self) -> Option<TexElement> {
        let remaining = &self.content[self.position..];
        if remaining.starts_with('$') {
            return self.parse_math();
        }

        // TeX-style math delimiters: \(...\) for inline, \[...\] for display.
        if remaining.starts_with("\\[") {
            self.position += "\\[".len();
            let content = self.read_until_str("\\]");
            self.position += "\\]".len();
            // If the content contains a `\begin{cases}` block, recurse on it
            // so the cases become a `MathLines` element rather than literal text.
            if content.contains("\\begin{cases}") {
                return self.split_display_math_with_cases(&content);
            }
            return Some(TexElement::MathDisplay(content));
        }
        if remaining.starts_with("\\(") {
            self.position += "\\(".len();
            let content = self.read_until_str("\\)");
            self.position += "\\)".len();
            // Same recursive handling for inline math.
            if content.contains("\\begin{cases}") {
                return self.split_inline_math_with_cases(&content);
            }
            return Some(TexElement::MathInline(content));
        }

        None
    }

    /// Parse text accent commands (`\'e`, `\"{u}`, `\c{c}`, `\v{s}`,
    /// `\H{o}`, `\t{oo}`, ...) into composed Unicode text.
    ///
    /// The control sequence NAME is extracted first so `\cline` (name
    /// `cline`) never matches the `\c` accent, mirroring TeX's
    /// longest-letters tokenization.
    pub(super) fn try_text_accents(&mut self) -> Option<TexElement> {
        let remaining = &self.content[self.position..];
        if !remaining.starts_with('\\') {
            return None;
        }
        let after_backslash = &remaining[1..];
        let first = after_backslash.chars().next()?;
        // Name: a run of letters, or a single non-letter character.
        let name_len: usize = if first.is_alphabetic() {
            after_backslash
                .char_indices()
                .take_while(|(_, c)| c.is_alphabetic())
                .map(|(_, c)| c.len_utf8())
                .sum()
        } else {
            1
        };
        if !accents::is_accent_command(&after_backslash[..name_len]) {
            return None;
        }
        let accent = after_backslash[..name_len].chars().next()?;
        self.position += 1 + name_len;

        // Argument: braced group, a single attached letter, or nothing.
        // A `\i`/`\j` dotless base inside the argument resolves first
        // (e.g. `\"{\i}` → "ï").
        let resolve_base = |group: &str| -> String {
            if let Some(rest) = group.strip_prefix("\\i") {
                format!("ı{rest}")
            } else if let Some(rest) = group.strip_prefix("\\j") {
                format!("ȷ{rest}")
            } else {
                group.to_string()
            }
        };
        let remaining = &self.content[self.position..];
        if remaining.starts_with('{') {
            self.position += 1;
            let group = self.read_until('}');
            self.position += 1; // closing brace
            let group = resolve_base(&group);
            let mut chars = group.chars();
            let out = match chars.next() {
                Some(base) => {
                    let mut text = accents::compose_accent(accent, base);
                    text.push_str(chars.as_str());
                    text
                }
                None => String::new(),
            };
            return Some(TexElement::Text(out));
        }
        if let Some(base) = remaining.chars().next()
            && base.is_alphabetic()
        {
            self.position += base.len_utf8();
            return Some(TexElement::Text(accents::compose_accent(accent, base)));
        }
        // Accent with no argument (e.g. `\'` before whitespace).
        Some(TexElement::Text(String::new()))
    }

    /// Parse page/paragraph flow controls, alignment declarations and today.
    ///
    /// Returns `None` when nothing matched, or when input was consumed
    /// that produces no element (skip commands); both fall through to
    /// the next dispatch phase.
    pub(super) fn try_flow_and_breaks(&mut self) -> Option<TexElement> {
        let remaining = &self.content[self.position..];
        // Page breaks
        if remaining.starts_with("\\newpage")
            || remaining.starts_with("\\clearpage")
            || remaining.starts_with("\\pagebreak")
        {
            return self.parse_pagebreak();
        }

        // Paragraph break — word-boundary guarded so `\parbox`, `\parskip`,
        // `\parindent`, etc. are not eaten as `\par` + trailing text.
        if remaining.starts_with("\\par")
            && !remaining["\\par".len()..]
                .chars()
                .next()
                .is_some_and(|c| c.is_alphabetic())
        {
            self.position += "\\par".len();
            return Some(TexElement::Paragraph);
        }

        // Alignment commands
        if remaining.starts_with("\\raggedright") || remaining.starts_with("\\flushleft") {
            self.position += if remaining.starts_with("\\raggedright") {
                "\\raggedright".len()
            } else {
                "\\flushleft".len()
            };
            return Some(TexElement::Command {
                name: "raggedright".to_string(),
                args: vec![],
            });
        }
        if remaining.starts_with("\\raggedleft") || remaining.starts_with("\\flushright") {
            self.position += if remaining.starts_with("\\raggedleft") {
                "\\raggedleft".len()
            } else {
                "\\flushright".len()
            };
            return Some(TexElement::Command {
                name: "raggedleft".to_string(),
                args: vec![],
            });
        }

        // No indent
        if remaining.starts_with("\\noindent") {
            self.position += "\\noindent".len();
            return Some(TexElement::Command {
                name: "noindent".to_string(),
                args: vec![],
            });
        }

        // Today
        if remaining.starts_with("\\today") {
            self.position += "\\today".len();
            return Some(TexElement::Command {
                name: "today".to_string(),
                args: vec![],
            });
        }

        None
    }

    /// Parse special text characters and logo commands.
    ///
    /// Returns `None` when nothing matched, or when input was consumed
    /// that produces no element (skip commands); both fall through to
    /// the next dispatch phase.
    pub(super) fn try_text_symbols(&mut self) -> Option<TexElement> {
        let remaining = &self.content[self.position..];
        // Special text characters (insert literal symbols)
        let text_chars = [
            // Escaped special characters — must precede other matching
            // so `\%` yields a literal percent instead of a comment and
            // `\$` does not open math mode.
            ("\\%", "%"),
            ("\\&", "&"),
            ("\\$", "$"),
            ("\\#", "#"),
            ("\\_", "_"),
            ("\\{", "{"),
            ("\\}", "}"),
            ("\\textasciicircum", "^"),
            ("\\textasciitilde", "~"),
            ("\\textbackslash", "\\"),
            ("\\textbar", "|"),
            ("\\textbraceleft", "{"),
            ("\\textbraceright", "}"),
            ("\\textdollar", "$"),
            ("\\textgreater", ">"),
            ("\\textless", "<"),
            ("\\textellipsis", "…"),
            ("\\textcopyright", "©"),
            ("\\textregistered", "®"),
            ("\\texttrademark", "™"),
            ("\\copyright", "©"),
            ("\\pounds", "£"),
            ("\\S", "§"),
            ("\\P", "¶"),
            ("\\dag", "†"),
            ("\\ddag", "‡"),
            ("\\ldots", "…"),
            ("\\dots", "…"),
            ("\\LaTeXe", "LaTeX2ε"),
            ("\\LaTeX", "LaTeX"),
            ("\\TeX", "TeX"),
            ("\\AA", "Å"),
            ("\\aa", "å"),
            ("\\AE", "Æ"),
            ("\\ae", "æ"),
            ("\\OE", "Œ"),
            ("\\oe", "œ"),
            ("\\ss", "ß"),
            ("\\L", "Ł"),
            ("\\l", "ł"),
            ("\\O", "Ø"),
            ("\\o", "ø"),
            ("\\i", "ı"),
            ("\\j", "ȷ"),
            ("\\textexclamdown", "¡"),
            ("\\textquestiondown", "¿"),
            ("\\textquotedblleft", "„"),
            ("\\textquotedblright", "''"),
            ("\\textquoteleft", "‘"),
            ("\\textquoteright", "’"),
            ("\\textendash", "–"),
            ("\\textemdash", "—"),
            ("\\textbullet", "•"),
            ("\\textperiodcentered", "·"),
            ("\\guillemotleft", "«"),
            ("\\guillemotright", "»"),
            ("\\guilsinglleft", "‹"),
            ("\\guilsinglright", "›"),
            ("\\textvisiblespace", "␣"),
            ("\\textcompwordmark", "\u{ad}"),
            ("\\euro", "€"),
            ("\\textunderscore", "_"),
            ("\\textdegree", "°"),
            ("\\textcelsius", "℃"),
            ("\\textmu", "µ"),
            ("\\textohm", "Ω"),
            ("\\textnumero", "№"),
            ("\\textestimated", "℮"),
            ("\\textbrokenbar", "¦"),
            ("\\textordfeminine", "ª"),
            ("\\textordmasculine", "º"),
            ("\\textacutedbl", "\u{34}"),
            ("\\textgravedbl", "\u{36}"),
            ("\\texttildelow", "\u{3f}"),
            ("\\textcent", "¢"),
            ("\\texteuro", "€"),
            ("\\textyen", "¥"),
            ("\\textcurrency", "¤"),
        ];
        for (prefix, ch) in &text_chars {
            if let Some(after) = remaining.strip_prefix(prefix) {
                // Guard only for control WORDS (alphabetic names):
                // `\i` must not match `\it`. Control SYMBOLS (`\{`,
                // `\%`, ...) are single-char names — `\{b` is `\{` + b.
                if prefix.ends_with(|c: char| c.is_ascii_alphabetic())
                    && after.starts_with(|c: char| c.is_alphabetic())
                {
                    continue;
                }
                self.position += prefix.len();
                // TeX tokenization: the space after a control WORD
                // (alphabetic name) is the name terminator and is
                // consumed; `\ss e` is "ße", while `\% x` keeps the
                // space (non-letter names have no terminator).
                if prefix.ends_with(|c: char| c.is_ascii_alphabetic()) {
                    self.skip_whitespace_and_comments();
                }
                return Some(TexElement::Text(ch.to_string()));
            }
        }

        None
    }

    /// Parse URLs, inline verbatim, and simple braced text commands.
    ///
    /// Returns `None` when nothing matched, or when input was consumed
    /// that produces no element (skip commands); both fall through to
    /// the next dispatch phase.
    pub(super) fn try_links_and_text_cmds(&mut self) -> Option<TexElement> {
        let remaining = &self.content[self.position..];
        // URL
        if remaining.starts_with("\\url{") {
            return self.parse_url();
        }
        if remaining.starts_with("\\href{") {
            return self.parse_href();
        }
        if remaining.starts_with("\\nolinkurl{") {
            return self.parse_simple_braced_command("nolinkurl", 11);
        }

        // \verb<delim>text<delim> — inline verbatim
        if remaining.starts_with("\\verb") && !remaining.starts_with("\\verbatim") {
            return self.parse_verb();
        }
        if remaining.starts_with("\\lstinline") {
            return self.parse_verb();
        }

        // Additional text formatting commands
        if remaining.starts_with("\\text{") {
            return self.parse_simple_braced_command("text", 6);
        }
        if remaining.starts_with("\\ensuremath{") {
            return self.parse_simple_braced_command("ensuremath", 12);
        }
        if remaining.starts_with("\\overline{") {
            return self.parse_simple_braced_command("overline", 10);
        }
        if remaining.starts_with("\\sout{") {
            return self.parse_simple_braced_command("sout", 6);
        }
        if remaining.starts_with("\\textsc{") {
            return self.parse_simple_braced_command("textsc", 8);
        }
        if remaining.starts_with("\\textrm{") {
            return self.parse_simple_braced_command("textrm", 8);
        }
        if remaining.starts_with("\\textsf{") {
            return self.parse_simple_braced_command("textsf", 8);
        }
        if remaining.starts_with("\\textsl{") {
            return self.parse_simple_braced_command("textsl", 8);
        }
        if remaining.starts_with("\\textup{") {
            return self.parse_simple_braced_command("textup", 8);
        }
        if remaining.starts_with("\\textmd{") {
            return self.parse_simple_braced_command("textmd", 8);
        }

        // Additional text commands
        if remaining.starts_with("\\textcircled{") {
            return self.parse_simple_braced_command("textcircled", 13);
        }
        if remaining.starts_with("\\hl{") {
            return self.parse_simple_braced_command("hl", 4);
        }
        if remaining.starts_with("\\st{") {
            return self.parse_simple_braced_command("st", 4);
        }
        if remaining.starts_with("\\uline{") {
            return self.parse_simple_braced_command("uline", 7);
        }
        if remaining.starts_with("\\uuline{") {
            return self.parse_simple_braced_command("uuline", 8);
        }
        if remaining.starts_with("\\uwave{") {
            return self.parse_simple_braced_command("uwave", 7);
        }
        if remaining.starts_with("\\dotuline{") {
            return self.parse_simple_braced_command("dotuline", 10);
        }

        // \color{name} — color declaration (switches color for subsequent text)
        if remaining.starts_with("\\color{") {
            return self.parse_simple_braced_command("color", 7);
        }

        // \normalcolor — reset color declaration
        if remaining.starts_with("\\normalcolor") {
            self.position += "\\normalcolor".len();
            return Some(TexElement::Command {
                name: "normalcolor".to_string(),
                args: vec![],
            });
        }

        // \hspace* already handled below, but also add \phantom* variants
        // Phantom commands (invisible spacing)
        if remaining.starts_with("\\phantom{") {
            return self.parse_simple_braced_command("phantom", 9);
        }
        if remaining.starts_with("\\vphantom{") {
            return self.parse_simple_braced_command("vphantom", 10);
        }
        if remaining.starts_with("\\hphantom{") {
            return self.parse_simple_braced_command("hphantom", 10);
        }
        if remaining.starts_with("\\smash{") {
            return self.parse_simple_braced_command("smash", 7);
        }

        // Raise box
        if remaining.starts_with("\\raisebox{") {
            return self.parse_raisebox();
        }

        // Rotate and scale boxes
        if remaining.starts_with("\\rotatebox{") {
            return self.parse_rotatebox();
        }
        if remaining.starts_with("\\scalebox{") {
            return self.parse_scalebox();
        }

        // Colored boxes
        if remaining.starts_with("\\colorbox{") {
            return self.parse_colorbox();
        }
        if remaining.starts_with("\\fcolorbox{") {
            return self.parse_fcolorbox();
        }

        // Superscript / subscript
        if remaining.starts_with("\\textsuperscript{") {
            return self.parse_simple_braced_command("textsuperscript", 17);
        }
        if remaining.starts_with("\\textsubscript{") {
            return self.parse_simple_braced_command("textsubscript", 15);
        }

        // Framed box
        if remaining.starts_with("\\fbox{") {
            return self.parse_simple_braced_command("fbox", 6);
        }

        // Rule / horizontal line
        if remaining.starts_with("\\rule{") {
            return self.parse_rule();
        }

        None
    }

    /// Parse spacing commands and file inclusion.
    ///
    /// Returns `None` when nothing matched, or when input was consumed
    /// that produces no element (skip commands); both fall through to
    /// the next dispatch phase.
    pub(super) fn try_spacing_and_files(&mut self) -> Option<TexElement> {
        let remaining = &self.content[self.position..];
        // Spacing commands
        let spacing_cmds = [
            ("\\hfill", "hfill"),
            ("\\vfill", "vfill"),
            ("\\hrulefill", "hrulefill"),
            ("\\dotfill", "dotfill"),
            ("\\fill", "fill"),
            ("\\medskip", "medskip"),
            ("\\bigskip", "bigskip"),
            ("\\smallskip", "smallskip"),
            ("\\strut", "strut"),
            ("\\mathstrut", "mathstrut"),
            ("\\qquad", "qquad"),
            ("\\quad", "quad"),
            ("\\;", "semicolon"),
            ("\\,", "comma"),
            ("\\!", "bang"),
            ("\\:", "colon"),
            ("\\ ", "control_space"),
        ];
        for (prefix, name) in &spacing_cmds {
            if remaining.starts_with(prefix) {
                self.position += prefix.len();
                return Some(TexElement::Command {
                    name: name.to_string(),
                    args: vec![],
                });
            }
        }

        // Include external file content inline
        if let Some(after) = remaining.strip_prefix("\\input") {
            // Ensure we don't match \input* or other longer commands
            if after.starts_with('{') || after.starts_with(|c: char| c.is_whitespace()) {
                return self.parse_input();
            }
        }

        // \include{filename} — like \input but with page breaks
        if remaining.starts_with("\\include{") {
            return self.parse_include();
        }

        // Vertical spacing
        if remaining.starts_with("\\vspace*{") {
            return self.parse_simple_braced_command("vspace*", 9);
        }
        if remaining.starts_with("\\vspace{") {
            return self.parse_vspace();
        }

        // Horizontal spacing
        if remaining.starts_with("\\hspace*{") {
            return self.parse_simple_braced_command("hspace*", 9);
        }
        if remaining.starts_with("\\hspace{") {
            return self.parse_simple_braced_command("hspace", 8);
        }

        None
    }

    /// Parse bibliography commands, skip commands and counter formatting.
    ///
    /// Returns `None` when nothing matched, or when input was consumed
    /// that produces no element (skip commands); both fall through to
    /// the next dispatch phase.
    pub(super) fn try_bibliography_and_skips(&mut self) -> Option<TexElement> {
        let remaining = &self.content[self.position..];
        // Bibliography commands
        if remaining.starts_with("\\bibliography{") {
            return self.parse_simple_braced_command("bibliography", 14);
        }
        if remaining.starts_with("\\bibliographystyle{") {
            return self.parse_simple_braced_command("bibliographystyle", 19);
        }
        // \addbibresource{file.bib} — biblatex resource declaration
        if remaining.starts_with("\\addbibresource{") {
            return self.parse_simple_braced_command("addbibresource", 16);
        }
        // \printbibliography — biblatex bibliography output (no args or optional args)
        if remaining.starts_with("\\printbibliography")
            && !remaining.starts_with("\\printbibliography{")
        {
            self.position += "\\printbibliography".len();
            // Consume optional [...] args
            self.skip_whitespace_and_comments();
            while self.position < self.content.len()
                && self.content[self.position..].starts_with('[')
            {
                // Skip until matching ]
                let rest = &self.content[self.position..];
                if let Some(end_rel) = rest.find(']') {
                    self.position += end_rel + 1;
                } else {
                    break;
                }
                self.skip_whitespace_and_comments();
            }
            return Some(TexElement::Command {
                name: "printbibliography".to_string(),
                args: vec![],
            });
        }
        if remaining.starts_with("\\printbibliography{") {
            return self.parse_simple_braced_command("printbibliography", 19);
        }

        // Appendix marker
        if remaining.starts_with("\\appendix") {
            self.position += "\\appendix".len();
            return Some(TexElement::Command {
                name: "appendix".to_string(),
                args: vec![],
            });
        }

        // Index and glossary entries
        if remaining.starts_with("\\index{") {
            return self.parse_simple_braced_command("index", 7);
        }
        if remaining.starts_with("\\glossary{") {
            return self.parse_simple_braced_command("glossary", 10);
        }

        // Underline
        if remaining.starts_with("\\underline{") {
            return self.parse_underline();
        }

        // Text normal font
        if remaining.starts_with("\\textnormal{") {
            return self.parse_simple_braced_command("textnormal", 12);
        }

        // Enquote (csquotes)
        if remaining.starts_with("\\enquote{") {
            return self.parse_simple_braced_command("enquote", 9);
        }

        // mbox — horizontal box
        if remaining.starts_with("\\mbox{") {
            return self.parse_simple_braced_command("mbox", 6);
        }

        // parbox[alignment]{width}{text}
        if remaining.starts_with("\\parbox") {
            return self.parse_parbox();
        }

        // makebox[width][position]{text}
        if remaining.starts_with("\\makebox") {
            return self.parse_makebox();
        }

        // \thanks{text} — title-page acknowledgment, rendered as a footnote
        if remaining.starts_with("\\thanks{") {
            self.position += "\\thanks".len();
            self.skip_whitespace_and_comments();
            let text = self.parse_braced_content().unwrap_or_default();
            return Some(TexElement::Footnote { text });
        }

        // \MakeUppercase{...} / \MakeLowercase{...}
        if remaining.starts_with("\\MakeUppercase{") {
            self.position += "\\MakeUppercase".len();
            self.skip_whitespace_and_comments();
            let text = self.parse_braced_content().unwrap_or_default();
            return Some(TexElement::Text(text.to_uppercase()));
        }
        if remaining.starts_with("\\MakeLowercase{") {
            self.position += "\\MakeLowercase".len();
            self.skip_whitespace_and_comments();
            let text = self.parse_braced_content().unwrap_or_default();
            return Some(TexElement::Text(text.to_lowercase()));
        }

        // \and — author separator (`\author{A \and B}`); word-boundary
        // guarded so commands like `\andothers` never match.
        if let Some(after) = remaining.strip_prefix("\\and")
            && !after.starts_with(|c: char| c.is_alphabetic())
        {
            self.position += "\\and".len();
            return Some(TexElement::Text(", ".to_string()));
        }

        // Footnote companions
        if remaining.starts_with("\\footnotemark") {
            self.position += "\\footnotemark".len();
            // Optional [number]
            self.skip_whitespace_and_comments();
            if self.position < self.content.len() && self.content[self.position..].starts_with('[')
            {
                self.position += 1;
                let _ = self.read_until(']');
                self.position += 1;
            }
            return Some(TexElement::Command {
                name: "footnotemark".to_string(),
                args: vec![],
            });
        }
        if remaining.starts_with("\\footnotetext{") {
            return self.parse_simple_braced_command("footnotetext", 13);
        }

        // \tag{...} and \tag*{...} — equation tags
        if remaining.starts_with("\\tag*{") {
            return self.parse_simple_braced_command("tag*", 6);
        }
        if remaining.starts_with("\\tag{") {
            return self.parse_simple_braced_command("tag", 5);
        }

        // \intertext{...} — text between align lines
        if remaining.starts_with("\\intertext{") {
            return self.parse_simple_braced_command("intertext", 11);
        }
        if remaining.starts_with("\\shortintertext{") {
            return self.parse_simple_braced_command("shortintertext", 15);
        }

        // \reflectbox{...} — reflect content
        if remaining.starts_with("\\reflectbox{") {
            return self.parse_simple_braced_command("reflectbox", 12);
        }

        // \resizebox{width}{height}{content}
        if remaining.starts_with("\\resizebox{") {
            return self.parse_resizebox();
        }

        // Table commands
        if remaining.starts_with("\\multicolumn{") {
            return self.parse_multicolumn();
        }
        if remaining.starts_with("\\cline{") {
            return self.parse_simple_braced_command("cline", 7);
        }

        // Page control commands (no-op, just consume)
        let page_cmds = [
            ("\\linebreak", "linebreak"),
            ("\\nolinebreak", "nolinebreak"),
            ("\\nopagebreak", "nopagebreak"),
            ("\\samepage", "samepage"),
            ("\\enlargethispage", "enlargethispage"),
        ];
        for (prefix, name) in &page_cmds {
            if remaining.starts_with(prefix) {
                self.position += prefix.len();
                self.skip_whitespace_and_comments();
                // Optional [length] argument
                if self.position < self.content.len()
                    && self.content[self.position..].starts_with('[')
                {
                    self.position += 1;
                    let _ = self.read_until(']');
                    self.position += 1;
                }
                return Some(TexElement::Command {
                    name: name.to_string(),
                    args: vec![],
                });
            }
        }

        // Skip commands — consume and produce no output
        let skip_cmds = [
            "\\setlength",
            "\\addtolength",
            "\\newlength",
            "\\setcounter",
            "\\newcounter",
            "\\stepcounter",
            "\\refstepcounter",
            "\\ignorespaces",
            "\\ignorespacesafterend",
            "\\protect",
            "\\typeout",
            "\\obeylines",
            "\\obeyspaces",
            "\\baselinestretch",
            "\\linespread",
            "\\selectfont",
            "\\resetfontparameters",
            "\\normalfont",
            "\\rmfamily",
            "\\sffamily",
            "\\ttfamily",
            "\\bfseries",
            "\\mdseries",
            "\\upshape",
            "\\itshape",
            "\\slshape",
            "\\scshape",
            "\\sloppy",
            "\\fussy",
            "\\raggedbottom",
            "\\flushbottom",
            "\\columnsep",
            "\\columnwidth",
            "\\textwidth",
            "\\linewidth",
            "\\pagewidth",
            "\\paperwidth",
            "\\paperheight",
            "\\textheight",
            "\\unitlength",
            "\\tabcolsep",
            "\\arraycolsep",
            "\\arrayrulewidth",
            "\\doublerulesep",
            "\\arraystretch",
            "\\pagestyle",
            "\\thispagestyle",
            "\\pagenumbering",
            "\\definecolor",
            "\\DeclareMathOperator",
            "\\numberwithin",
            "\\counterwithin",
            "\\renewcommand",
            "\\providecommand",
            "\\DeclareRobustCommand",
            "\\hypersetup",
            "\\urlstyle",
            "\\babelhyphenation",
            "\\frenchspacing",
            "\\nonfrenchspacing",
            "\\thicklines",
            "\\thinlines",
            "\\baselineskip",
            "\\topskip",
            "\\bottomskip",
            "\\parindent",
            "\\parskip",
            "\\headheight",
            "\\headsep",
            "\\footskip",
            "\\topmargin",
            "\\bottommargin",
            "\\leftmargin",
            "\\rightmargin",
            "\\oddsidemargin",
            "\\evensidemargin",
            "\\marginparwidth",
            "\\marginparsep",
            "\\marginparpush",
            "\\floatsep",
            "\\intextsep",
            "\\textfloatsep",
            "\\abovecaptionskip",
            "\\belowcaptionskip",
            "\\counterwithout",
            "\\let",
            "\\edef",
            "\\xdef",
            "\\global",
            "\\mathversion",
            "\\restoremathversion",
            "\\sloppypar",
            "\\endsloppypar",
            "\\nonumber",
            "\\notag",
            "\\qedhere",
            "\\theoremstyle",
            "\\swapnumbers",
            "\\qedsymbol",
            "\\theoremheaderfont",
            "\\theorembodyfont",
            "\\newtheoremstyle",
            "\\settowidth",
            "\\settodepth",
            "\\settoheight",
            "\\sbox",
            "\\savebox",
            "\\usebox",
            "\\adjustbox",
            "\\span",
            "\\hide",
            "\\captionof",
            "\\subfloat",
            "\\subcaption",
            "\\subcaptionbox",
            "\\stretch",
            "\\widowpenalty",
            "\\clubpenalty",
            "\\interlinepenalty",
            "\\hyphenpenalty",
            "\\exhyphenpenalty",
            "\\brokenpenalty",
            "\\floatingpenalty",
            "\\hyphenation",
            "\\tolerance",
            "\\pretolerance",
            "\\emergencystretch",
            "\\hbadness",
            "\\vbadness",
        ];
        for prefix in &skip_cmds {
            if remaining.starts_with(prefix) {
                self.position += prefix.len();
                self.skip_whitespace_and_comments();
                if NUMERIC_SKIPS.contains(prefix) {
                    self.consume_assignment_value();
                }
                // Consume any braced arguments
                while self.position < self.content.len()
                    && self.content[self.position..].starts_with('{')
                {
                    let _ = self.parse_braced_content();
                    self.skip_whitespace_and_comments();
                }
                // Consume optional [...] argument
                if self.position < self.content.len()
                    && self.content[self.position..].starts_with('[')
                {
                    self.position += 1;
                    let _ = self.read_until(']');
                    self.position += 1;
                }
                return None;
            }
        }

        // Counter formatting commands — consume and produce empty text
        let counter_cmds = [
            "\\value", "\\arabic", "\\roman", "\\Roman", "\\alph", "\\Alph",
        ];
        for prefix in &counter_cmds {
            if remaining.starts_with(prefix) {
                self.position += prefix.len();
                self.skip_whitespace_and_comments();
                let _ = self.parse_braced_content();
                return Some(TexElement::Text(String::new()));
            }
        }

        // \the<counter> — consume
        if remaining.starts_with("\\the") {
            self.position += 4;
            // Consume following alphabetic command name
            while self.position < self.content.len() {
                if let Some(ch) = self.content[self.position..].chars().next() {
                    if ch.is_alphabetic() {
                        self.position += ch.len_utf8();
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            return Some(TexElement::Text(String::new()));
        }

        None
    }

    /// Parse footnotes, captions, table helpers, font sizes and line breaks.
    ///
    /// Returns `None` when nothing matched, or when input was consumed
    /// that produces no element (skip commands); both fall through to
    /// the next dispatch phase.
    pub(super) fn try_misc_commands(&mut self) -> Option<TexElement> {
        let remaining = &self.content[self.position..];
        // Footnote
        if remaining.starts_with("\\footnote{") {
            return self.parse_footnote();
        }

        // Caption
        if remaining.starts_with("\\caption{") {
            return self.parse_caption();
        }
        // \caption*{text} — unnumbered caption
        if remaining.starts_with("\\caption*{") {
            return self.parse_simple_braced_command("caption*", 10);
        }

        // Table color commands — \rowcolor{color}, \cellcolor{color}
        if remaining.starts_with("\\rowcolor{") {
            return self.parse_simple_braced_command("rowcolor", 10);
        }
        if remaining.starts_with("\\cellcolor{") {
            return self.parse_simple_braced_command("cellcolor", 11);
        }

        // \multirow{num}{width}{text} — multi-row table cell
        if remaining.starts_with("\\multirow{") {
            self.position += "\\multirow".len();
            self.skip_whitespace_and_comments();
            let num = self.parse_braced_content()?;
            self.skip_whitespace_and_comments();
            let width = self.parse_braced_content()?;
            self.skip_whitespace_and_comments();
            let text = self.parse_braced_content()?;
            return Some(TexElement::Command {
                name: "multirow".to_string(),
                args: vec![num, width, text],
            });
        }

        // \floatplacement — skip with optional args
        if remaining.starts_with("\\floatplacement") {
            self.position += "\\floatplacement".len();
            self.skip_whitespace_and_comments();
            while self.position < self.content.len()
                && self.content[self.position..].starts_with('[')
            {
                let rest = &self.content[self.position..];
                if let Some(end_rel) = rest.find(']') {
                    self.position += end_rel + 1;
                } else {
                    break;
                }
                self.skip_whitespace_and_comments();
            }
            while self.position < self.content.len()
                && self.content[self.position..].starts_with('{')
            {
                let _ = self.parse_braced_content();
                self.skip_whitespace_and_comments();
            }
            return None;
        }
        // \floatbarrier — no args, no output
        if remaining.starts_with("\\floatbarrier") {
            self.position += "\\floatbarrier".len();
            return None;
        }

        // siunitx commands
        if remaining.starts_with("\\sisetup") {
            self.position += "\\sisetup".len();
            self.skip_whitespace_and_comments();
            let _ = self.parse_braced_content();
            return None;
        }
        if remaining.starts_with("\\SIrange{") {
            self.position += "\\SIrange".len();
            self.skip_whitespace_and_comments();
            let start = self.parse_braced_content().unwrap_or_default();
            self.skip_whitespace_and_comments();
            let end = self.parse_braced_content().unwrap_or_default();
            self.skip_whitespace_and_comments();
            let unit = self.parse_braced_content().unwrap_or_default();
            return Some(TexElement::Command {
                name: "SIrange".to_string(),
                args: vec![start, end, unit],
            });
        }
        if remaining.starts_with("\\SI{") {
            self.position += "\\SI".len();
            self.skip_whitespace_and_comments();
            let number = self.parse_braced_content().unwrap_or_default();
            self.skip_whitespace_and_comments();
            let unit = self.parse_braced_content().unwrap_or_default();
            return Some(TexElement::Command {
                name: "SI".to_string(),
                args: vec![number, unit],
            });
        }
        if remaining.starts_with("\\si{") {
            return self.parse_simple_braced_command("si", 4);
        }
        if remaining.starts_with("\\unit{") {
            return self.parse_simple_braced_command("unit", 6);
        }
        if remaining.starts_with("\\num{") {
            return self.parse_simple_braced_command("num", 5);
        }

        // Font size commands
        let sizes = [
            ("\\tiny", "tiny"),
            ("\\scriptsize", "scriptsize"),
            ("\\footnotesize", "footnotesize"),
            ("\\small", "small"),
            ("\\normalsize", "normalsize"),
            ("\\large", "large"),
            ("\\Large", "Large"),
            ("\\LARGE", "LARGE"),
            ("\\huge", "huge"),
            ("\\Huge", "Huge"),
        ];
        for (prefix, name) in &sizes {
            if remaining.starts_with(prefix) {
                self.position += prefix.len();
                return Some(TexElement::Command {
                    name: name.to_string(),
                    args: vec![],
                });
            }
        }

        // Centering declaration
        if remaining.starts_with("\\centering") {
            self.position += "\\centering".len();
            return Some(TexElement::Command {
                name: "centering".to_string(),
                args: vec![],
            });
        }

        // Page break commands
        let page_break_cmds = [
            ("\\newpage", "newpage"),
            ("\\clearpage", "clearpage"),
            ("\\pagebreak", "pagebreak"),
            ("\\noindent", "noindent"),
            ("\\indent", "indent"),
            ("\\newline", "newline"),
            ("\\raggedright", "raggedright"),
            ("\\raggedleft", "raggedleft"),
            ("\\onecolumn", "onecolumn"),
            ("\\twocolumn", "twocolumn"),
        ];
        for (prefix, name) in &page_break_cmds {
            if let Some(after) = remaining.strip_prefix(prefix) {
                // Ensure we don't match a prefix of a longer command
                if after.starts_with(|c: char| c.is_alphabetic()) {
                    continue;
                }
                self.position += prefix.len();
                // Optional [length] for \pagebreak and \newline
                self.skip_whitespace_and_comments();
                if self.position < self.content.len()
                    && self.content[self.position..].starts_with('[')
                {
                    self.position += 1;
                    let _ = self.read_until(']');
                    self.position += 1;
                }
                return Some(TexElement::Command {
                    name: name.to_string(),
                    args: vec![],
                });
            }
        }

        // Margin notes — consume braced argument, produce no output
        if remaining.starts_with("\\marginpar") {
            self.position += "\\marginpar".len();
            self.skip_whitespace_and_comments();
            // Optional [outer note] argument
            if self.position < self.content.len() && self.content[self.position..].starts_with('[')
            {
                self.position += 1;
                let _ = self.read_until(']');
                self.position += 1;
                self.skip_whitespace_and_comments();
            }
            if self.position < self.content.len() && self.content[self.position..].starts_with('{')
            {
                let _ = self.parse_braced_content();
            }
            return None;
        }

        // Reverse/normal margin par — skip
        if remaining.starts_with("\\reversemarginpar") || remaining.starts_with("\\normalmarginpar")
        {
            self.position += if remaining.starts_with("\\reversemarginpar") {
                "\\reversemarginpar".len()
            } else {
                "\\normalmarginpar".len()
            };
            return None;
        }

        // Deprecated font declarations (still widely used)
        let font_decls = [
            ("\\em", "em"),
            ("\\bf", "bf"),
            ("\\it", "it"),
            ("\\rm", "rm"),
            ("\\sf", "sf"),
            ("\\tt", "tt"),
            ("\\sc", "sc"),
            ("\\sl", "sl"),
        ];
        for (prefix, name) in &font_decls {
            if remaining.starts_with(prefix) {
                self.position += prefix.len();
                return Some(TexElement::Command {
                    name: name.to_string(),
                    args: vec![],
                });
            }
        }

        // Line break: \\  (possibly followed by [length] or *)
        if remaining.starts_with("\\\\") {
            self.position += 2;
            // Optional * (prevents page break)
            if self.position < self.content.len() && self.content[self.position..].starts_with('*')
            {
                self.position += 1;
            }
            // Optional [length] extra vertical space
            self.skip_whitespace_and_comments();
            if self.position < self.content.len() && self.content[self.position..].starts_with('[')
            {
                self.position += 1;
                let _ = self.read_until(']');
                self.position += 1;
            }
            return Some(TexElement::LineBreak);
        }

        None
    }
}
