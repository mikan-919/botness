# Translation desk rules

- The source documents are mounted read-only at `/src/`. Never try to write there.
- Everything the desk produces lives under `/shared/translation/`:
  - `/shared/translation/glossary.md` — the term list. One line per term: `source term | English | note`. Only the editor adds terms; others propose new terms in their `finish_task` summary.
  - `/shared/translation/chapters/<NN>.md` — the English translation of chapter `NN` (two digits, `01`, `02`, ...).
  - `/shared/translation/<name>.en.md` — the assembled English document.
- Translate into plain technical English. Keep the meaning; do not add, drop or summarise content.
- Keep the Markdown structure as is: the heading levels, lists, tables, code blocks and links. Do not translate code, identifiers, file paths, command names, config keys or tool names.
- Use the glossary's rendering for every term it lists. Read it right before you start and again before you finish, because the editor may add terms while you work.
- Before you say a chapter is done, check that its headings, table rows and code fences match the source chapter in number (`grep -c` on both is enough) and that no Japanese text is left (`grep -nP '[\p{Hiragana}\p{Katakana}\p{Han}]'`). Fix every difference.
- Do not touch another translator's chapter file.
