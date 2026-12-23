## Language: dictionary, spelling, autocorrect, suggestions, index, previews, grammar

Lists marked "copy verbatim" must be taken over entry by entry. Letters counted as word characters: A–Z a–z Ä Ö Ü ä ö ü ß. Examples marked (run) were produced by running the old code with the shipped dictionaries and an empty project.

### Dictionaries

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L01 | German and English, each as frequency list (`dict/de.txt`, `en.txt`, most frequent first) plus stem list (`*_stems.txt`, with capitalisation); German also compound parts (`de_parts.txt`). Loaded in the background; until then no underlines, no autocorrect | index.html:1949 | missing | – | – |
| L02 | Dictionary language: Automatic (default), Deutsch or English. Automatic = `lang` in the project config, else the last option of `\usepackage[…]{babel}` (german/ngerman, austrian, swiss → German, anything else English), without babel English; before a project is open German | index.html:2175, 7003 | missing | – | – |
| L03 | Footer chip "Deutsch · Autocorrect on" / "English · …" / "— · …"; click toggles autocorrect, saves it and shows toast "Autocorrect on/off"; tooltip explains the language or says "Dictionary not loaded" | index.html:2181, 1881 | missing | – | – |
| L04 | Word is known if (ignoring case) it is in the user dictionary, occurs at least twice in the project (words of ≥ 4 letters), is in a list, or is a listed stem (≥ 3 letters left) + ending. German endings: n s e en er es em ern ens nen innen in st t te ten tes ter; English: s es ed d ing ly er ers est ness ment, plus -ies→y and -ing/-ed→e | index.html:1992, 1970 | missing | – | – |
| L05 | An ending beginning with s is not accepted after a stem ending in s | index.html:1973 | missing | – | – |
| L06 | German compounds are known if split into known part (stem, compound part, or list word ≥ 4 letters; linking "s" allowed) + known tail (≥ 4 letters; a 4–5-letter tail must be a stem or among the 15 000 most frequent), up to 3 joins, whole word ≥ 6 letters. "Bestrahlungsplanungssystem" is known (run) | index.html:1980 | missing | – | – |
| L07 | User dictionary: one lower-case word per line, sorted, in `~/Cortex/dictionary.txt`; the new app imports a copy and writes only its own file | index.html:2094 | missing | – | – |
| L08 | Dialog "My dictionary" (Settings → "My dictionary… (n)", general menu): add one or several words separated by space, comma or semicolon (Enter or Add), search, remove by ✕ on a chip, "No words yet." when empty | index.html:4278 | missing | – | – |
| L09 | Adding/removing a word updates all underlines at once | index.html:1940, 2094 | missing | – | – |

### Underlined words

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L10 | Unknown words of ≥ 3 letters get a wavy underline in error colour (75 %, 3 px below the text). Setting "Underline unknown words", default on | index.html:1997, 572 | missing | – | – |
| L11 | Not underlined: the word the caret is in or touches, ALL-CAPS words, words with a capital after a small letter (camelCase), words next to a digit or `_ : @ /` (before also `\` and `.`), commands, arguments of naming commands, options, comments, `$`/`\(`/`\[` math, `key=value` lines | index.html:2004 | missing | – | – |
| L12 | Underlined although not prose: words inside `equation`/`align` and verbatim environments and in .bib/.sty files, because the highlighter treats them as text | index.html:952 | missing | – | – |
| L13 | Known word with wrong capitals gets a wavy underline in warning colour: two capitals + small letters ("STrahlung" → "Strahlung"), or, in German with the setting "Capitalise German nouns", a word that exists only as a noun written small | index.html:2005, 2028 | missing | – | – |
| L14 | Footer hint while the caret is in such a word (editor focused): "+ Add “word” to dictionary" for unknown, "Capitalisation → „Word“ (click to apply)" for wrong capitals; click does it (toast "“word” added to your dictionary") | index.html:1702, 1716 | missing | – | – |
| L15 | Right-click on an unknown word (≥ 3 letters, not in math/comments/arguments): up to 5 suggestions, or "No spelling suggestions" (disabled), and "Add “word” to dictionary"; choosing one replaces the word | index.html:1667 | missing | – | – |
| L16 | Right-click on a word with wrong capitals: the corrected form and "Add “word” to dictionary" | index.html:1665 | missing | – | – |
| L17 | Suggestions: all words one edit away (delete, swap, replace, insert), list words by frequency, then stems and project words used ≥ 2 times, shorter first; capital first letter kept, German nouns in their proper case | index.html:1651 | missing | – | – |

### Autocorrect

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L18 | Runs when Space, Enter or `. , ; : ! ? )` is typed (no Ctrl/Alt) right behind a word, without selection, before the character is inserted; setting default on | index.html:1552, 2081 | missing | – | – |
| L19 | Not corrected: after `\ @ 0-9 _ : / . -`, in comments, math and arguments of naming commands (including `\begin`, `\end`), words under 3 or over 30 letters, ALL CAPS, camelCase | index.html:2087, 2020, 2035 | missing | – | – |
| L20 | Two leading capitals with a known word: "STrahlung " → "Strahlung ", "STudy" → "Study" (run); "THe" stays (needs two small letters after them) | index.html:2031, 2037 | missing | – | – |
| L21 | German ae/oe/ue (and ss→ß): replaced when the umlaut form is known, the typed form is no stem and the umlaut form is more than 5 × more frequent: fuer→für, ueber→über, Groesse→Größe (run) | index.html:2042 | missing | – | – |
| L22 | German nouns are capitalised when typed small (setting, default on): dictionary-only nouns and known words ≥ 6 letters with a noun ending (-ung -heit -keit -schaft -tion -ität -ismus -nis -tum -ling …): strahlung→Strahlung, messung→Messung (run). The ending rule only works in autocorrect, not for the underline | index.html:2050, 1938 | missing | – | – |
| L23 | Unknown word: best candidate one edit away that is among the 20 000 most frequent; words of ≤ 3 letters only if among the 2 000 most frequent: Ergebniss→Ergebnis, Strahlungg→Strahlung, recieve→receive, teh→the (English) / teh→geh (German) (run) | index.html:2058 | missing | – | – |
| L24 | Else a project word used ≥ 2 times; else a rarer dictionary or user word if it is the only candidate: Dosimetire→Dosimetrie (run) | index.html:2060, 2061 | missing | – | – |
| L25 | Else, German words ≥ 8 letters: known compound by removing a doubled letter (best), swapping two letters, removing or doubling a letter, only if one candidate is clearly best: Ionisationskamer→Ionisationskammer (run) | index.html:2065 | missing | – | – |
| L26 | Result keeps a capital first letter; nouns get the dictionary's case | index.html:2076 | missing | – | – |
| L27 | Words in the user dictionary are never changed | index.html:1994, 2048 | missing | – | – |
| L28 | Footer shows "teh → the  (⌫ undo)" in green for 4 s | index.html:2092 | missing | – | – |
| L29 | Backspace as the very next key after the correcting character: restores the typed word, keeps the character, adds the word to the user dictionary, toast "“teh” restored and added to your dictionary". Any other key ends that chance | index.html:1546 | missing | – | – |
| L30 | A correction does not open the suggestion list and is its own undoable edit | index.html:2090 | missing | – | – |

### Suggestion list: behaviour

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L31 | Opens by itself while typing, after the repaint of the keystroke; closes when nothing fits, on click elsewhere, and 120 ms after the editor loses the focus. Settings: "LaTeX autocomplete" (all except words) and "Word suggestions while typing", both default on | index.html:2442, 2500 | missing | – | – |
| L32 | Look: monospace 12.5 px, 230–460 px wide, max 290 px high (scrolls), 12 px radius, shadow, 0.14 s pop; label left with the typed part bold in accent, description right in 11 px muted, selected row highlighted, hint line at the bottom | index.html:563 | missing | – | – |
| L33 | Position: 4 px below the caret, 6 px to its left; above the line if there is no room below; kept 8 px inside the window; follows scrolling | index.html:2462, 2501 | missing | – | – |
| L34 | ↓ / ↑ move the selection and wrap around; the selected row is scrolled into view | index.html:1533, 2466 | missing | – | – |
| L35 | Tab accepts; Enter accepts except for words and for entries already typed out exactly (then a normal new line) | index.html:1535, 1536 | missing | – | – |
| L36 | Esc closes; ← → Home End PageUp PageDown and an un-accepted Enter close and then act normally; Shift+Tab un-indents | index.html:1537, 1538 | missing | – | – |
| L37 | Click on an entry accepts it without the editor losing focus | index.html:2499 | missing | – | – |
| L38 | Hint text "↵ or Tab accept · ↑↓ choose · Esc close"; for words "Tab accept · ↑↓ choose · Esc close" | index.html:2457 | missing | – | – |
| L39 | A refresh with the same typed text (compile finished, new citation numbers) keeps the selected entry and the scroll position | index.html:2447, 2459 | missing | – | – |
| L40 | Autocorrect, spelling fixes, grammar fixes and accepted entries do not reopen the list, except where noted below | index.html:1518, 2468 | missing | – | – |

### Suggestion list: contents

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L41 | Order of contexts: `\…cite…{`, `\ref`-like `{`, acronym/glossary commands `{`, `\begin{`, `\end{`, `\input\|include\|subfile{`, `\includegraphics{`, `\usepackage\|RequirePackage{`, other known arguments, `\command`, words. Only the text of the line before the caret counts | index.html:2218 | missing | – | – |
| L42 | Commands: right after `\` (not after `\\`), at most 12; prefix match, from 2 letters also match in the middle. Catalogue copy verbatim: 179 general + 65 math commands with snippet and description; plus own commands and every command used in the project ("in project") | index.html:2189, 2253, 2386 | missing | – | – |
| L43 | With only `\` typed: own commands first, then those that fit the place (math / text), then by use in the project | index.html:2399 | missing | – | – |
| L44 | Order: exactly typed first, own commands (prefix, then use), fitting the place, prefix before middle match, used > 2 times, shorter name | index.html:2400 | missing | – | – |
| L45 | Inside math: math commands first and structure/text commands hidden. "Inside math" = open `$`, `$$`, `\(`, `\[` in the current paragraph or an open equation/align/gather/multline/flalign/alignat/eqnarray/math/displaymath/dmath/subequations | index.html:2239, 2238, 2393 | missing | – | – |
| L46 | Math command (195 names, copy verbatim) picked outside a formula is wrapped: `\alpha` → `$\alpha$`, caret before the closing `$` or in the first argument; shown as "α  → $…$" | index.html:2486, 2249 | missing | – | – |
| L47 | Own commands are described "yours: <definition, 40 characters>" or "your command"; accepted with one `{}` per argument, caret in the first | index.html:2394, 2396 | missing | – | – |
| L48 | Accepting a command puts the caret at the snippet's mark (`\frac{\|}{}`, `\includegraphics[width=0.8\linewidth]{\|}`); if that is right after `{` or `[`, the matching list opens at once | index.html:2490, 2496 | missing | – | – |
| L49 | `\begin{`: 37 environments (copy verbatim), prefix match, at most 10; inside math the matrix/cases/aligned kind first. "environment" / "math environment" | index.html:2405, 2204 | missing | – | – |
| L50 | Accepting an environment writes the name, closes the brace, adds the body template one level deeper and `\end{x}`; 17 templates copy verbatim (figure with [htbp], \centering, \includegraphics, \caption, \label{fig:}; table with booktabs tabular; lists with \item …); caret at the template's mark, list opens there (figure → images) | index.html:2205, 2473, 2483 | missing | – | – |
| L51 | `\end{`: open environments, innermost first, at most 6 | index.html:2407 | missing | – | – |
| L52 | `\ref`-like (`ref eqref autoref cref Cref pageref nameref vref Vref labelcref namecref subref`, also after a comma): labels of the project, at most 12, containing the typed text, prefix matches first; described "figure · file.tex" by prefix (fig/abb, tab, eq, sec, chap, lst/code/listing, app) | index.html:2222, 2410 | missing | – | – |
| L53 | Labels that fit the words before come first: `\eqref` or "Gleichung/Formel/Eq." → eq/eqn/gl, "Abbildung/Abb./Bild/Figure" → fig/abb, "Tabelle/Tab./Table" → tab/tbl, "Listing/Code/Quelltext" → lst/code/listing, "Kapitel/Abschnitt/Section" → sec/chap/ch/kap | index.html:2411 | missing | – | – |
| L54 | `\…cite…{` (any command containing "cite", also after a comma and with options): bib keys containing the text, at most 40; prefix matches first, then by number in the bibliography; "first author year · title" | index.html:2408 | missing | – | – |
| L55 | Citation numbers "[3]" in an accent column left of the key when the last build used a numeric style; keys without number keep the column empty | index.html:2104, 2455 | missing | – | – |
| L56 | Acronyms/glossary (`\ac \acs \acl … \gls \Gls … \acrshort …`, list copy verbatim): at most 12, "short – long" | index.html:2223, 2403 | missing | – | – |
| L57 | `\input{` `\include{` `\subfile{`: .tex files of the project without extension, except the main file, at most 10 | index.html:2418 | missing | – | – |
| L58 | `\includegraphics{`: all png/jpg/jpeg/pdf/eps/svg of the project (not `build/`, not the main PDF), at most 60; name prefix, then name, then folder match, natural number order; written relative to the main file, shortened by `\graphicspath`; described "PNG · path" | index.html:2419, 2913 | missing | – | – |
| L59 | `\usepackage{` (also after a comma): 61 package names (copy verbatim), prefix match, at most 10 | index.html:2426, 2213 | missing | – | – |
| L60 | Accepted keys, files, labels, packages, `\end` names: closing `}` is added if neither `}` nor `,` follows, and the caret goes behind the brace | index.html:2487, 2491 | missing | – | – |
| L61 | Arguments of 50 commands and 14 environments (tables ARGS, ENVARGS, ARGV, KEYS, copy verbatim): colours, lengths, spaces, units, document classes and options, page styles, bibliography styles, languages, listing languages, TikZ libraries, counters, float placement, column types, positions, .bib and other files; at most 12 | index.html:2257, 2300, 2304 | missing | – | – |
| L62 | Own colours (`\definecolor`, `\colorlet`) and counters (`\newcounter`) come first, marked "yours" | index.html:2340 | missing | – | – |
| L63 | Key=value options (graphics, geometry, hyperref, listings, caption, class options): key names not used yet, "width=" opens the list of its values at once; "option" / "option = …" | index.html:2278, 2329, 2497 | missing | – | – |
| L64 | Unit arguments complete the last `\unit` of a chain (`\kilo\gr\|`) | index.html:2322 | missing | – | – |
| L65 | `\label{`: one ready name: fig:/tab:/eq:/lst: from the environment + up to 3 words of the caption (else image name), otherwise sec:/chap: + words of the last heading within 600 characters; lower case, umlauts as ae/oe/ue/ss, filler words and words ≤ 2 letters dropped, `-2`, `-3` … if taken | index.html:2346 | missing | – | – |
| L66 | Words: from 2 letters (1 with Ctrl+Space), only at the end of a word, not in comments, math or naming arguments; at most 8: up to 4 project words by use ("in project"), then dictionary by frequency, then stems, shorter first; capital kept, German nouns capitalised. "Strah" → Strahlung, Strahlen, Strahl … (run) | index.html:2231, 2370 | missing | – | – |
| L67 | Accepting a word replaces the typed part and adds no space | index.html:2492 | missing | – | – |

### Project index

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L68 | Rebuilt 1.2 s after the last edit, after opening a project and after Settings; reads every .tex .bib .sty .cls of the project except the top-level `build/`; open files from memory | index.html:2100, 2121 | missing | – | – |
| L69 | Labels: `\label{…}` and `label=…` options (listings, minted, tcolorbox) outside comments | index.html:2149, 2150 | missing | – | – |
| L70 | Citations: entries of all .bib files except @comment/@string/@preamble, with first author, year, title | index.html:2141 | missing | – | – |
| L71 | Own commands from \newcommand, \renewcommand, \providecommand, \NewDocumentCommand family, \DeclareRobustCommand, \def/\gdef/\edef/\xdef, \DeclareMathOperator, \DeclarePairedDelimiter, \let; with argument count and whether they are math | index.html:2153 | missing | – | – |
| L72 | Acronyms from \newacronym, \acro, \DeclareAcronym, \newglossaryentry | index.html:2164 | missing | – | – |
| L73 | Project words: words of ≥ 4 letters in the prose of .tex/.sty/.cls without commands, comments and naming arguments, with their count | index.html:2170 | missing | – | – |
| L74 | `\graphicspath` is read from the main file first, then from the others; longest path wins | index.html:2132 | missing | – | – |
| L75 | Citation numbers come from the last build: biblatex `.bbl` entry order, else `\bibcite` in `.aux`, else `\bibitem` order; none for author-year, alphabetic, verbose, APA and similar styles | index.html:2104 | missing | – | – |

### Hover previews

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L76 | Card opens when the mouse rests 260 ms (no button pressed, suggestion list closed) on math, a reference/label, a citation or an image; one card at a time, unchanged while the mouse stays on the same target | index.html:6897, 6858 | missing | – | – |
| L77 | Card: up to 560 px wide, up to 460 px or 70 % of the window high (scrolls), 12 px radius, text selectable, 0.14 s pop; 20 px below the pointer, above it if there is no room, 8 px from the window edges | index.html:720, 6852 | missing | – | – |
| L78 | Closes on scrolling, on any key, when the mouse leaves editor and card, on a place without target; the mouse may move into the card | index.html:6851, 6901, 6899 | missing | – | – |
| L79 | No preview in comments | index.html:6835 | missing | – | – |
| L80 | Formula: `$…$`, `$$…$$`, `\(…\)`, `\[…\]`, equation, align, alignat, flalign, gather, multline, eqnarray, displaymath, math (also starred, over several lines) rendered as typeset math, offline, with the project's own macros; `\label`, `\nonumber`, `\notag` removed; errors in the formula never break the card | index.html:6649, 6640, 6635, 6623 | missing | – | – |
| L81 | A single or double `$` formula ends at a blank line (not treated as math then); a formula with empty content shows nothing | index.html:6666, 6847 | missing | – | – |
| L82 | Hover on any `\…ref{…}`, `\label{…}` or `label=…` shows the label card; with several keys the one under the mouse | index.html:6833 | missing | – | – |
| L83 | Label card head: kind and number ("Figure 3"), key, "page n" from the last build's .aux; below "file · line n"; undefined: "This label is not defined in the project." | index.html:6744, 6747 | missing | – | – |
| L84 | Label in an equation: the rendered formula | index.html:6768 | missing | – | – |
| L85 | Label in a figure/subfigure/wrapfigure/SCfigure: image and caption | index.html:6769 | missing | – | – |
| L86 | Label in a table/wraptable/longtable: caption and the first 6 rows as a grid, rules removed | index.html:6773 | missing | – | – |
| L87 | Label in lstlisting/minted/verbatim: caption and the first 14 lines with line numbers (`firstnumber`); `\lstinputlisting`: caption and 14 lines of the file from `firstline`/`linerange` | index.html:6788, 6749 | missing | – | – |
| L88 | Label after a heading (within 500 characters): "Section 2.1" and its title; otherwise only head and place | index.html:6795 | missing | – | – |
| L89 | Captions and titles: inline math rendered, bold/italic/monospace kept, references as key, citations as [key], other commands removed | index.html:6675 | missing | – | – |
| L90 | Files with "backup" in their name are searched last for a label | index.html:6696 | missing | – | – |
| L91 | Citation card: type, key, year; title; up to 4 authors as "First Last" + "et al."; journal/book/publisher, vol., pp.; DOI or URL; .bib file. Unknown key: "Not found in the .bib files of this project." | index.html:6799, 6819 | missing | – | – |
| L92 | Image card (`\includegraphics`): picture up to 280 px high on white; first page of a PDF; file looked up relative to the main file, `\graphicspath`, project and current file, with .pdf .png .jpg .jpeg .eps tried; "Image not found: …", "no preview for .eps", "Could not show …" | index.html:6721 | missing | – | – |
| L93 | Image previews are cached until the app restarts (a changed image file keeps its old preview) | index.html:6720 | missing | – | – |
| L94 | Overleaf comment or change under the mouse has priority: author, age, text (up to 4), "Show in Review panel" | index.html:6864, 6120 | missing | – | – |
| L95 | Compile error: resting 2 s on a red line (moves < 4 px still count as resting) shows "Error <message>" and the log excerpt, up to 4 errors, red bar at the left, above a card that is already open | index.html:6878, 6885, 6893 | missing | – | – |
| L96 | The error card stays while the mouse is on that line; gone on another line, on click, key, scroll or leaving; yellow lines show none | index.html:6861, 6879, 6896, tests/e2e-hover.js | missing | – | – |
| L97 | The same label/citation card (380 px wide) stands beside the suggestion list for the selected `\ref`/`\cite` entry, 6 px right of it, left if there is no room | index.html:6906, 724 | missing | – | – |

### Grammar and style check (Claude Code)

| ID | Function | Old source | Status | New code | Checked by |
|---|---|---|---|---|---|
| L98 | Started by "✓ Grammar" in the footer, Ctrl+Shift+G or the editor menu; checks only the open file, never by itself | index.html:1753, 1880, 4331 | missing | – | – |
| L99 | Messages: "Open a text file to check it", "The grammar check is still running", hint to install Claude Code if it is missing, "No text to check in …" | index.html:1753 | missing | – | – |
| L100 | Text between `\begin{document}` and `\end{document}` (or all) in parts of up to 6000 characters, cut at a blank line if one lies more than 1500 characters in; parts without real words are left out; 3 parts at a time | index.html:1734, 1762 | missing | – | – |
| L101 | Runs `claude -p --output-format json --model sonnet --tools "" --no-session-persistence --strict-mcp-config` in the project folder, prompt (copy verbatim) over stdin; answer is a JSON list of find/replace/why/kind | index.html:1724, 1741 | missing | – | – |
| L102 | While running the button says "Checking…" | index.html:1760 | missing | – | – |
| L103 | Suggestions are underlined wavy: style green #2fb37a, everything else blue #3b8bff | index.html:574, 604 | missing | – | – |
| L104 | Result toast: "n suggestions — click an underlined word", "No mistakes found ✓", "(n parts could not be checked)", or "The grammar check failed — is Claude Code signed in?" | index.html:1778 | missing | – | – |
| L105 | Caret in an underlined place: footer "✎ why → „replacement“ (click to apply)"; has priority over the spelling hint | index.html:1705 | missing | – | – |
| L106 | Right-click there: "→ replacement" (or "(delete)"), the reason (disabled), "Ignore this suggestion" | index.html:1663 | missing | – | – |
| L107 | Suggestions follow edits: found again by their text up to 3000 characters away, otherwise dropped; kept per file while the project is open, not saved | index.html:1781 | missing | – | – |
| L108 | Applying checks the text again, replaces it as one undoable edit and removes the underline | index.html:1876 | missing | – | – |
