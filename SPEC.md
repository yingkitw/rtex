# rtex Specification

## Scope

rtex is a **native** TeX-to-document converter written in Rust. It parses a practical subset of LaTeX and produces output **without** requiring an external TeX distribution (pdflatex, xelatex, etc.).

### In scope

- CLI conversion of `.tex` files to PDF, HTML, DOCX, or EPUB
- Library API for in-process and WASM embedding
- 450+ LaTeX commands, 618 math symbols, PDF generation via pdfrs engine
- Bibliography, cross-references, tables, graphics, macros
- Incremental compilation, watch mode, LSP editor support
- On-demand CTAN package fetching for missing `.sty`/`.cls` files
- Multi-line math environments (`align`, `gather`, `multline`, `cases`)
- `description` lists for term/definition pairs
- Theorem-like environments (`theorem`, `lemma`, `proof`, etc.)
- `\href{url}{text}` for hyperlinks
- Unnumbered sections (`\section*`, `\subsection*`)
- `\binom`, `\tfrac`, `\dfrac` binomial and sized fractions
- Ellipsis symbols `\ldots`, `\cdots`, `\vdots`, `\ddots`
- Cross-reference variants: `\eqref`, `\autoref`, `\nameref`, `\cref`, `\Cref`, `\nocite`
- 19 math accent commands with Unicode combining characters
- Math style switches: `\displaystyle`, `\textstyle`, `\scriptstyle`, `\scriptscriptstyle`
- Math text commands: `\boldsymbol`, `\pmb`, `\operatorname`
- 50+ additional math symbols: negated relations, arrows, operators, function names, geometry, sized delimiters
- MathML dispatch: `\mod`, `\pod`, `\boxed`, `\substack`, `\limits`/`\nolimits`, `\boldsymbol` with `mathvariant="bold"`
- Text commands: `\textcircled`, `\hl`, `\st`, `\uline`, `\uuline`, `\uwave`, `\dotuline`, `\color`, `\normalcolor`
- 30+ additional skip commands: `\let`, `\edef`, `\xdef`, `\global`, `\parindent`, `\parskip`, `\floatsep`, etc.
- Biblatex citation commands: `\textcite`, `\parencite`, `\footcite`, `\citeauthor`, `\citeyear`, `\citetitle`, `\fullcite`, `\autocite`, `\autocite*`, `\cite*`, `\citeauthor*`, `\citeyear*`, `\notecite`, `\supercite`, `\fnotecite`, `\volcite`, `\smartcite` with kind-aware rendering
- `\printbibliography` (with optional `[...]` args), `\addbibresource{file.bib}`
- Missing common environments: `tabular*`, `tabularx`, `array`, `comment`, `subfigure`/`subfig`, `table*`
- Table and figure commands: `\multirow`, `\rowcolor`, `\cellcolor`, `\caption*`, `\floatplacement`, `\floatbarrier`
- Additional environments: `multicols`, `wrapfigure`, `wraptable`, `tabbing`, `algorithm`/`algorithm*`, `algorithmic`, `alltt`
- Penalty and hyphenation skip commands: `\widowpenalty`, `\clubpenalty`, `\interlinepenalty`, `\hyphenpenalty`, `\exhyphenpenalty`, `\brokenpenalty`, `\floatingpenalty`, `\hyphenation`, `\tolerance`, `\pretolerance`, `\emergencystretch`, `\hbadness`, `\vbadness`

### Out of scope (current)

- Full TeX compatibility (TikZ, PGF, raw `\catcode` execution)
- xelatex/lualatex engine emulation
- PDF/A, ICC color profiles
- Web UI and GUI (library/CLI only)

## Technical Stack

| Layer | Technology |
|-------|------------|
| Language | Rust 2024 (MSRV 1.90 — pinned in `rust-toolchain.toml`, declared via `rust-version`) |
| CLI | clap 4 |
| PDF | [pdfrs](https://crates.io/crates/pdfrs) — sole backend |
| Typesetting | Paragraph rendering via `Element::RichParagraph` with styled text segments; TeX operator spacing in math |
| Math | Unicode mapping (`src/math/`) + pdfrs display layout (`\frac`, `\sqrt` vinculum) |
| Alt formats | HTML/DOCX/EPUB (`src/output/`) |
| HTTP (packages) | ureq + rustls |
| SVG | resvg + usvg |
| WASM | wasm32-unknown-unknown + wasm-bindgen (optional) |

## Quality Bar

- `cargo build` and `cargo test` pass
- Zero clippy warnings (`cargo clippy --all-targets -- -D warnings`) and `cargo fmt --check` clean — verified locally before each ship (no CI workflow is used in this project)
- 804 automated tests passing, 3 ignored (2 golden-file generators, 1 example doctest)
- Public APIs documented with rustdoc
- User-facing docs in `README.md`, `docs/USER_GUIDE.md`, `ARCHITECTURE.md`
- Surgical changes: no speculative features beyond `TODO.md`
- PDF backend identifiable via `/Producer` (`rtex/pdfrs`)

## Success Criteria

1. A minimal `\documentclass{article}` document converts to valid PDF/HTML/DOCX/EPUB
2. Math documents render Unicode symbols via embedded DejaVu Sans
3. CLI flags (`--format`, `--watch`, `--fetch-packages`, `--keep-intermediate`) work end-to-end
4. WASM build succeeds with `cargo build --target wasm32-unknown-unknown --features wasm`

## CLI

`--format` accepts a comma-separated list of output formats; multiple formats emit one file each in `output/{stem}.{ext}`. `-o/--output` is ignored when multiple formats are requested.

`--tagged-pdf` generates a tagged PDF (PDF/UA accessibility structure): `/MarkInfo << /Marked true >>`, a `/StructTreeRoot` structure tree, `/Lang` from the babel document language, and `/Title` from `\title{...}` in the Info dictionary. Without the flag, output is untagged and carries no `/Lang`.

## Paragraph Typesetting

Paragraphs are set with TeX's horizontal-list model (pdfrs `typeset.rs`): words are boxes, interword spaces are glue (natural width, stretch `w/2`, shrink `w/3`), and hyphenation points are discretionary breaks at `\hyphenpenalty` 50. `break_lines` chooses breakpoints by minimum total demerits (Knuth–Plass total-fit DP with fitness classes; greedy first-fit fallback when the tolerance is unmeetable). Non-final lines justify to both margins; the final line is ragged (`\parfillskip`). Widow/club control keeps >= 2 lines on each side of a page break.

- `\parindent` — paragraphs indent by 1.5em (LaTeX article default); suppressed for the first paragraph after a sectioning heading
- `\noindent` — the following paragraph's first-line indent is suppressed (`Element::RichParagraph.indent_em = Some(0.0)`)
- `\tolerance=<n>` — honored for PDF output: the last assignment wins (badness units, TeX default 200) and is translated to a glue adjustment-ratio bound via `(n/100).cbrt()` (badness ≈ 100·ratio³); default stays 2.0 when unset. Other backends ignore it
- `\emergencystretch` — consumed; the third-pass emergency-stretch mechanism is not implemented

## Hyphenation

Text is hyphenated at line breaks with TeX pattern sets (Liang's algorithm, per-language `\lefthyphenmin`/`\righthyphenmin`): a word that does not fit on the current line is broken at the largest pattern-based hyphenation point that fits, and `-` is drawn at the line end. Mono/code runs and non-alphabetic words are never hyphenated.

Pattern languages (selected from the babel document language):

- English (ushyphmax, no-babel default, `en`/`en-US`) — `\lefthyphenmin` 2 / `\righthyphenmin` 3
- German (`de`, hyph-utf8 de-1996 reformed orthography) — 2 / 2
- French (`fr`) — 2 / 2
- Spanish (`es`) — 2 / 2
- Any other babel language → hyphenation off (no patterns; wrong hyphenation is worse than none)

Library API: `PdfRenderOptions.hyphenation: Option<pdfrs::hyphenate::HyphenationLang>` (default `Some(En)`).

## Document Language

`\usepackage[<lang>]{babel}` in the preamble sets the document language. The first recognized Babel language option is mapped to a BCP-47 tag (~35 common names: `french`→`fr`, `ngerman`→`de`, `american`→`en-US`, `brazil`→`pt-BR`, ...). Unrecognized options (`T1`, `utf8`) and option-less `\usepackage{babel}` are ignored — the language defaults to `en`.

Backend behavior:

- **HTML**: `<html lang="...">`
- **EPUB**: `<dc:language>` in `content.opf` and `lang` on the chapter XHTML
- **DOCX**: `<w:lang w:val="..."/>` in the `word/styles.xml` docDefaults (drives Word's spell-check language)
- **PDF**: the language is passed to pdfrs `AccessibilityOptions` and emitted as the `/Lang` catalog entry when `--tagged-pdf` is requested (pdfrs emits `/Lang` only for tagged PDFs)
