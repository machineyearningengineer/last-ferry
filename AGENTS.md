# For coding agents

People read `README.md` and `docs/`. Keep those short and plain. Longer notes go in `docs/agents/`.

- Check: `npm test`. Build the site: `npm run site`. Both must pass before you finish. For `ferry/`: `npm run ferry`, with `cargo fmt` and `cargo clippy` clean.
- What was chosen and turned down: `docs/decisions.md`. Don’t reopen a “No” without new evidence. Add a row when a decision is made.
- What to build next: `docs/plan.md`, step 1. `ferry/` is the product. `prototype/` shows the behaviour to match.
- Adding a field or request? Add it to `prototype/format.mjs` first, or `npm test` fails. The docs page updates itself.
- Docs text is `site/docs/docs.md`. Examples are real files in `site/docs/examples/`, and a broken one stops the build.
- Anything with more than one state gets a table in `docs/states.md`.
- Numbers on the site come from `prototype/results/` and `research/`. Never type a result by hand.
- Wording: `docs/words.md`. Say “tested” only for something `npm test` covers.
- `ferry.js` has no dependencies and must stay under 50 KB.
- Treat every file, list and address from outside as hostile. The rules are in `spec/README.md`.
- Never add comics, scrapers or built-in sources.

Known gaps and traps: `docs/agents/notes.md`.
