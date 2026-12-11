# TODO

## Completed

All foundational phases are done. Key milestones:

- **Native TeX parser** — recursive-descent parser, no pdflatex dependency
- **PDF generation** — pdfrs engine with DejaVu Sans font embedding and subsetting
- **Multi-format output** — PDF, HTML, DOCX, EPUB from single parsed AST
- **Math support** — 618 Unicode symbols, fractions, radicals, scripts, accents, alphabets, matrix environments, function names, MathML export
- **LaTeX coverage** — 450+ commands, multi-line math (`align`/`gather`/`multline`/`cases`), theorems, `description` lists, `\href`, unnumbered sections, `\binom`/`\tfrac`/`\dfrac`, 42+ special characters, 55+ skip-commands, counter formatting, `\input`/`\include` file splicing, page break commands (`\newpage`/`\clearpage`/`\pagebreak`/`\noindent`/`\newline`/`\raggedright`/`\raggedleft`/`\onecolumn`/`\twocolumn`), `\marginpar`
- **Bibliography & cross-references** — `thebibliography`, `\cite`, `\label`/`\ref`/`\pageref` with `RefStore`
- **Macros** — `\newcommand`, `\renewcommand`, `\def` with iterative expansion
- **Images** — PNG/JPEG/SVG via `\includegraphics` with dimension parsing
- **Tables** — `tabular` with alignment, booktabs rules, `\multicolumn`/`\cline`
- **Colors** — 12 named colors, hex/RGB parsing, `\textcolor`, `\colorbox`/`\fcolorbox`
- **Layout** — automatic page breaks, multi-page PDFs, A4/Letter presets
- **Incremental compilation** — content-hash caching, source-hash + dependency mtime tracking
- **Watch mode** — file polling with dependency-aware rebuilds
- **Streaming** — chunked file reading with progress reporting
- **Plugin system** — `Plugin` trait with command/environment/transform hooks
- **LSP** — diagnostics, completion, hover, document symbols (`rtex-lsp` binary)
- **WASM** — `convert_tex_string_to_pdf_bytes()` + `wasm-bindgen` exports
- **CTAN package fetching** — on-demand `.sty`/`.cls` download from CTAN mirrors
- **Shell completions** — bash/zsh/fish/elvish/powershell via `clap_complete`
- **Intermediate artifacts** — `--keep-intermediate` writes expanded TeX, AST JSON, metadata
- **PDF optimization** — font subsetting, FlateDecode compression, minimal object graph
- **Code quality audit** — zero clippy warnings, dead code removed, `thiserror` v2, `anyhow` removed
- **Hygiene pass (2026-10-30)** — clippy back to 0 warnings (16 fixed: 11 collapsible-if via let-chains, 2 manual-strip, 2 duplicate symbol-table arms removed, 1 push_str), `cargo fmt` applied (196 hunks, 20 files), `rust-version = "1.90"` declared in Cargo.toml. No CI workflow — explicitly declined by the user (see MEMORY.md).
- **Expanded math accents** — 19 accent commands (`\vec`, `\hat`, `\tilde`, `\bar`, `\dot`, `\ddot`, `\check`, `\breve`, `\acute`, `\grave`, `\mathring`, `\widehat`, `\widetilde`, `\overrightarrow`, `\overleftarrow`, `\overline`, `\underline`, `\dddot`, `\ddddot`) with Unicode combining characters
- **Expanded ref/cite commands** — `\eqref`, `\autoref`, `\nameref`, `\cref`, `\Cref`, `\nocite`
- **Expanded skip commands** — `\pagestyle`, `\thispagestyle`, `\pagenumbering`, `\definecolor`
- **Math style switches** — `\displaystyle`, `\textstyle`, `\scriptstyle`, `\scriptscriptstyle` as no-ops
- **Math text commands** — `\boldsymbol`, `\pmb`, `\operatorname` strip braces and output content inline
- **Expanded math symbol table** — 50+ new symbols: negated relations (`\nleqslant`, `\ngeqslant`, `\nsubset`, `\nsupset`), arrows (`\dashrightarrow`, `\multimap`, `\upuparrows`, `\xrightarrow`), operators (`\dotminus`, `\bmod`, `\mod`, `\pod`), function names (`\arcsec`, `\arccsc`, `\arccot`, `\arcsinh`, `\arccosh`, `\arctanh`), geometry (`\vartriangle`, `\blacktriangle`, `\Box`, `\Diamond`), misc (`\checkmark`, `\ballotbox`, `\maltese`), sized delimiters (`\bigl`, `\bigr`, `\Bigl`, `\Bigr`)
- **Expanded MathML dispatch** — `\mod`, `\pod`, `\boxed`, `\substack`, `\boldsymbol`/`\pmb` with `mathvariant="bold"`, `\displaystyle`/`\textstyle`/`\scriptstyle`/`\scriptscriptstyle` no-ops, `\limits`/`\nolimits`/`\displaylimits` no-ops, additional function names
- **Expanded parser text commands** — `\textcircled`, `\hl`, `\st`, `\uline`, `\uuline`, `\uwave`, `\dotuline`, `\color` declaration, `\normalcolor`
- **Expanded skip commands** — `\let`, `\edef`, `\xdef`, `\global`, `\frenchspacing`, `\nonfrenchspacing`, `\thicklines`, `\thinlines`, `\baselineskip`, `\topskip`, `\bottomskip`, `\parindent`, `\parskip`, `\headheight`, `\headsep`, `\footskip`, `\topmargin`, `\bottommargin`, `\leftmargin`, `\rightmargin`, `\oddsidemargin`, `\evensidemargin`, `\marginparwidth`, `\marginparsep`, `\marginparpush`, `\floatsep`, `\intextsep`, `\textfloatsep`, `\abovecaptionskip`, `\belowcaptionskip`, `\counterwithout`, `\mathversion`, `\restoremathversion`, `\sloppypar`
- **Final command batch (400+ target reached)** — `\not`, `\limits`, `\nolimits`, `\displaylimits`, `\mathclap`/`\mathllap`/`\mathrlap`, `\boxed`, `\substack`, `\cr`, `\tag`/`\tag*`, `\intertext`/`\shortintertext`, `\reflectbox`, `\resizebox`, 20+ additional skip commands (`\nonumber`, `\notag`, `\theoremstyle`, `\qedhere`, `\swapnumbers`, `\qedsymbol`, `\settowidth`, `\settodepth`, `\settoheight`, `\sbox`, `\savebox`, `\usebox`, `\adjustbox`, `\captionof`, `\subfloat`, `\subcaption`)
- **Bug fix** — `\ref` check no longer shadows `\reflectbox` (prefix collision fix)
- **Biblatex citation commands** — `\textcite`, `\parencite`, `\footcite`, `\citeauthor`, `\citeyear`, `\citetitle`, `\fullcite`, `\autocite`, `\autocite*`, `\cite*`, `\citeauthor*`, `\citeyear*`, `\notecite`, `\supercite`, `\fnotecite`, `\volcite`, `\smartcite` with kind-aware rendering (parenthetical, footnote, superscript, author-only, etc.); `\printbibliography` with optional `[...]` arg consumption; `\addbibresource{file.bib}`
- **Missing common environments** — `tabular*`, `tabularx`, `array`, `comment`, `subfigure`/`subfig`, `table*`
- **Table and figure commands** — `\multirow`, `\rowcolor`, `\cellcolor`, `\caption*`, `\floatplacement`, `\floatbarrier`
- **Spacing and text commands** — `\fill` (spacing), `\stretch{n}` (skip), `\textellipsis` (Unicode ellipsis), HTML rendering for `\dotfill`, `\strut`, `\mathstrut`
- **Additional environments** — `multicols`, `wrapfigure`, `wraptable`, `tabbing`, `algorithm`/`algorithm*`, `algorithmic`, `alltt`
- **Penalty and hyphenation skip commands** — `\widowpenalty`, `\clubpenalty`, `\interlinepenalty`, `\hyphenpenalty`, `\exhyphenpenalty`, `\brokenpenalty`, `\floatingpenalty`, `\hyphenation`, `\tolerance`, `\pretolerance`, `\emergencystretch`, `\hbadness`, `\vbadness`
- **Text symbols** — `\textunderscore`, `\textdegree`, `\textcelsius`, `\textmu`, `\textohm`, `\textnumero`, `\textestimated`, `\textbrokenbar`, `\textordfeminine`, `\textordmasculine`, `\textacutedbl`, `\textgravedbl`, `\texttildelow`, `\textcent`, `\texteuro`, `\textyen`, `\textcurrency`
- **siunitx commands** — `\SI{num}{unit}`, `\si{unit}`, `\unit{unit}`, `\num{num}`, `\SIrange{start}{end}{unit}`, `\sisetup{opts}` (skip) with HTML and PDF rendering
- **Inline verbatim and misc commands** — `\verb<delim>text<delim>`, `\verb*`, `\lstinline<delim>text<delim>`, `\smash{text}`, `\nolinkurl{url}`
- **verbatim end-tag fix (2026-09-06)** — `parse_lstlisting` now derives the end marker from the environment name, so `\begin{verbatim}` stops at `\end{verbatim}` instead of swallowing the rest of the document
- **endsloppypar skip fix (2026-09-06)** — added the missing backslash so `\endsloppypar` is now consumed by the skip-command list
- **`\renewcommand` support (2026-09-06)** — the macro engine now extracts `\renewcommand` and overrides existing definitions
- **`\providecommand` support (2026-09-06)** — the macro engine now extracts `\providecommand`, defining only when the name is absent
- **Table `*{n}{spec}` column repetition (2026-09-06)** — `parse_column_spec` expands `*{n}{spec}` (incl. nesting) before parsing, e.g. `*{3}{l}` → `lll`
- **Table `\multicolumn` in rows (2026-09-06)** — `Table::parse` now expands `\multicolumn{n}{align}{content}` into content + (n-1) empty cells, keeping row cell counts aligned with the column count; full-width multicolumn rows (no `&`) are no longer silently skipped
- **Table column spec `m`/`b`/`X`/`>`/`<` (2026-09-06)** — `parse_column_spec` now handles `m{...}`/`b{...}` (array package), `X` (tabularx), and `>{...}`/`<{...}` decorators; fixes spurious columns from inner `l`/`c`/`r` chars leaking out of unconsumed braces
- **`\let` aliasing (2026-09-06)** — the macro engine now handles `\let\new\old` and `\let\new=\old`; `\new` expands to `\old`, so aliasing to built-ins (e.g. `\let\oldsection\section`) works
- **`parse_next()` split (2026-09-13)** — the 1015-line god-function is now a ~60-line ordered dispatcher over 9 `try_*` phase methods; the long-standing "borrow checker blocks splitting" debt is resolved (each phase re-derives `remaining` internally). Covered by regression tests for skip-command and `\input` fall-through
- **Text command coverage (2026-09-13)** — text accents (`\'e`, `\"{u}`, `\c{c}`, `\v{s}`, `\H{o}`, ... → composed Unicode with combining-mark fallback and `\i`/`\j` dotless bases), escaped control symbols (`\% \& \$ \# \_ \{ \}` — `\%` no longer eats the document as a comment, `\$` no longer opens math), control-word space eating (`\ss e` → "ße"), bare brace groups (`\LaTeX{}` no longer leaks `{`), `~` → space, source-adjacent text concatenation (words never split around symbol commands), `\thanks`/`\and`/`\MakeUppercase`/`\MakeLowercase`/`\euro`/`\nolinebreak`. 15 new regression tests
- **`\left...\right` delimiter scaling (2026-09-13)** — new `MathPiece::Group` with depth-counted matching, nesting, invisible `.` delims, `\{ \} \langle \rangle \lvert \rvert` tokens; delimiters render scaled to the grouped content height via the extracted recursive `draw_math_pieces` renderer. Previously `\left`/`\right` were silently stripped (normal-size parens around tall fractions). 7 new tests
- **Math scripts piece (2026-09-13)** — `x^{i+j}` / `a_1` / `a_n^m` in display math render as true superscripts/subscripts at 0.62x size with vertical offsets; operator limits (`\sum_i^n`) unaffected; complex inline scripts documented as an accepted limitation
- **Document constructs (2026-09-13)** — `\newacronym`/`\newglossaryentry` + `\gls`/`\glspl`/`\Gls`/`\GLS`/`\acrshort`/`\acrlong`/`\acrfull` render real terms; `longtable` parses as a Table (was silently dropped); `eqnarray`/`split`/`aligned`/`alignat`/`flalign`/`gathered` end at their own markers (the eqnarray/`\end{align}` end-marker bug); `Table::parse` splits single-line `\\` rows; `\texorpdfstring` keeps the TeX form in titles; `\todo` consumed; `\footref` → Ref. 9 new regression tests
- **Document language via babel (2026-12-09)** — `\usepackage[<lang>]{babel}` in the preamble sets the document language (first recognized Babel name → BCP-47, ~35 names; unknown options like `T1`/`utf8` are ignored). Threaded through `render_elements_in_dir` into HTML `<html lang>`, EPUB `<dc:language>` + chapter XHTML `lang`, DOCX `word/styles.xml` docDefaults `<w:lang>` (new package part with content-type + relationship), and PDF `/Lang` (with `--tagged-pdf`, via the pdfrs `with_accessibility` API). 20 new tests
- **Tagged PDF (2026-12-09)** — `--tagged-pdf` CLI flag + `ConversionOptions.tagged_pdf` produce PDF/UA output: `/MarkInfo << /Marked true >>`, `/StructTreeRoot`, `/Lang` (babel language), `/Title`. Enabled by the new pdfrs `OptimizedPdfGenerator::with_accessibility()` API (pdfrs is a path dependency until 0.2.x is published — see Cargo.toml flip note). Untagged output is unchanged

## Pending

### Future Features

- [ ] Add support for other LaTeX engines (xelatex, lualatex)
- [ ] Advanced color management (ICC profiles)
- [ ] PDF/A compliance
- [x] Accessibility features (tagged PDF) — shipped 2026-12-09 via `--tagged-pdf` (PDF/UA structure tree, `/MarkInfo`, `/Lang` from babel language, `/Title`); requires the pdfrs `with_accessibility` API (path dependency until pdfrs 0.2.x is published). Remaining: PDF/A, ICC profiles
- [ ] Internationalization (i18n) — language *metadata* via babel shipped 2026-12-09 (HTML/EPUB/DOCX/PDF `/Lang` with `--tagged-pdf`); remaining: per-language hyphenation (blocked — see next item)
- [ ] Web interface
- [ ] GUI application
- [x] Hyphenation with per-language patterns (2026-12-11) — pdfrs `hyphenate.rs` (Liang) with en/de/fr/es pattern sets selected via `HyphenationLang::from_bcp47` from the babel language; wired through `PdfRenderOptions.hyphenation` (English/no-babel default `En`; other supported languages hyphenate with their own patterns; unknown languages off). Verified end-to-end (`modifica-`, `Bundesverfas-`, `standar-` line breaks). Remaining: Knuth–Plass line breaking (the greedy wrapper hyphenates only when the leftover space fits a head fragment — uniform-width text can pack lines too tight to hyphenate)

### Known Technical Debt

- [x] ~~Refactor `parse_next()` (1015 lines) into sub-functions~~ — DONE 2026-09-13 via ordered phase dispatch (the borrow-checker workaround: re-derive `remaining` inside each phase; consume-then-None phases must stop dispatch, not fall through)

## Competitive Intelligence

### Completed competitive features

- [x] Bibliography / citation support (Pandoc, Tectonic)
- [x] Cross-references (`\label`/`\ref`/`\pageref`)
- [x] Incremental / cached compilation (Tectonic)
- [x] WASM target (Typst)
- [x] Multiple output formats (Pandoc)
- [x] On-demand package fetching (Tectonic)
- [x] PDF metadata (Info dictionary)
- [x] Real-time preview / watch mode
- [x] Language Server Protocol (LSP)
- [x] Shell completions
- [x] MathML export (Typst 0.15)
- [x] `description` environment
- [x] Multi-line math environments
- [x] `\href` hyperlinks
- [x] Theorem-like environments
- [x] Unnumbered sections
- [x] Sized fractions and binomial coefficients
- [x] Old-style fraction/binomial operators (`\over`, `\choose`, `\brack`, `\brace`) → `\frac`/`\binom` rewrite in `MathFormatter`
- [x] Table `\cline`/`\cmidrule` partial rules now parsed as separator rows (were silently dropped)
- [x] Unicode-fallback matrix formatting: added `vmatrix`/`Vmatrix`/`Bmatrix`/`matrix`/`smallmatrix`, fixed `pmatrix` delimiters (`( )` not `[ ]`), and depth-counting end finder for nested matrices
- [x] Text-mode ligatures (`---`→—, `--`→–, `` `` ``→", `''`→") now converted in `parse_text`; inline math spans skipped
- [x] Text-mode spacing commands (`\,` `\:` `\;` `\ ` `\quad` `\qquad`) now emit space in PDF and HTML backends (were silently dropped, concatenating adjacent words)
- [x] DOCX plain-text path also emits space for text-mode spacing commands (same concatenation bug via `collect_plain_text`)
- [x] Invisible delimiters `\left.`/`\right.` no longer leak a literal dot in the Unicode math fallback
- [x] Brace-leaking math commands (`\boxed`, `\mathop`/`\mathbin`/`\mathrel`/`\mathord`/`\mathpunct`, `\smash`, `\phantom`/`\hphantom`/`\vphantom`, `\overset`/`\underset`/`\stackrel`) now consume their braced args instead of leaking raw `{...}`
- [x] `\overbrace`/`\underbrace`/`\substack` now consume+inline their braced args (had the same brace-leak); content-inline and two-arg blocks now RE-SCAN extracted args so inner symbols convert (`\boxed{\alpha}` → α, not literal `\alpha`)
- [x] Comprehensive LaTeX syntax coverage (special chars, skip-commands, counter formatting, file splicing)
- [x] Divider element (`\hrulefill`)

### Brainstorming (future competitive features)

- **Collaborative editing** — CRDT or OT layer on parsed AST (Overleaf)
- **Formula OCR input** — photo/screenshot → LaTeX (Mathpix competitor)
- **SyncTeX support** — write `.synctex.gz` for editor forward/reverse search (Tectonic 0.16, useful with LSP)
- **Variable fonts** — support OpenType variable font axes (Typst 0.15)
- **Multiple PDF standards** — produce PDF/A + PDF/UA simultaneously (Typst 0.15)
- **Bundle/multi-file export** — output multiple files from a single source (Typst 0.15)
- **Multiple bibliographies** — support multiple `\bibliography` commands with citation routing (Typst 0.15)
- **Layout convergence diagnostics** — warn when layout doesn't converge (Typst 0.15)
- **Spot colors** — custom pigment definitions for offset printing (Typst 0.15)

## Metrics & Goals

### Codebase Scorecard (2026-12-11, after the language/tagged-PDF/hyphenation batch; fidelity re-scored same day)

| Dimension | Score | Evidence |
|---|---|---|
| Correctness & coverage | 4/5 | 827 passed + 3 ignored (intentional golden-file generators + doctest), 0 failures across rtex + pdfrs gates; known limitations documented (complex inline scripts, greedy line breaking) |
| Output fidelity | 4/5 | Hyphenation now TeX-like (en/de/fr/es); paragraphs justified with TeX glue semantics (stretch w/2, shrink w/3, ragged last line — restored 2026-12-11). Remaining: greedy first-fit instead of Knuth–Plass, no widow/orphan control |
| Maintainability | 4/5 | clippy 0 warnings in both crates; `parse_next` phase dispatch; dead code purged; CRAP/coverage % not measured |
| Docs alignment | 4/5 | SPEC/TODO/MEMORY/README current (README refreshed 2026-12-11: 827 counts, `--tagged-pdf`, babel language, hyphenation) |
| Wiring & ergonomics | 4/5 | All new features wired through CLI + lib + streaming + completions; `PdfRenderOptions` public fields documented |
| Footprint | 4/5 | 13 runtime deps, all justified; lsp/wasm feature-gated; pdfrs path-dep with documented publish flip |

**Total: 24/30** (was 22/30 at first scoring). Weakest remaining: several dimensions at 4 — next fidelity step is Knuth–Plass line breaking (pdfrs-side).

### Current Status
- Tests: 824 passing (see `cargo test`; 3 ignored — 2 golden-file generators in `round_trip_test.rs`, 1 example doctest in `src/utils.rs`)
- PDF: pdfrs crate; `/Producer` stamps `rtex/pdfrs`
- Math: 618 Unicode symbols + pdfrs display layout for `\frac` / `\sqrt` (vinculum) / `pmatrix`/`bmatrix`/`vmatrix` grid
- LaTeX commands: 450+
- Macros: `\newcommand`, `\renewcommand`, `\providecommand`, `\def`
- Documentation: README / ARCHITECTURE / SPEC aligned with current implementation
- File size: ~750 bytes for ASCII-only PDFs; ~385 KB for Unicode/math (DejaVu subset)
- Clippy: 0 warnings (`--all-targets -D warnings`, verified locally before ship); `cargo fmt --check` clean; MSRV 1.90 declared via `rust-version`

### Target Goals
- Tests: 824 ✓ (target was 600+)
- Math symbols: 618 ✓ (target was 600+)
- LaTeX commands: 450+ ✓ (target was 400+)
- File size: <100 KB for ASCII-only; <500 KB for Unicode/math
- PDF standards: PDF/A compliance
- Math: MathML in all output formats, not just HTML
