# For coding agents

Run `cargo gate`. It says which rule is broken and how to fix it. The rules are in `gate/src/rules.rs`, not here.

- **The core decides.** If a program or an app is working out what something means, that belongs in `core/`. Say what has to be true in `core/laws/`, then write the code. Never weaken a law to make a change pass.
- **The core is never async.** The engine uses threads. Async needs a measured reason, and stays inside the network edge.
- **The format is `spec/format.json`.** Change it there, then run `cargo gate make`. The Rust types, the shared test cases and the docs page follow.
- **An action is one entry in `engine/src/actions.rs`.** The command line, `--json`, MCP and the apps come from it. Anything that gives away what proves it’s you is `Does::Keys`, and MCP leaves it out.
- **Prove it.** `npm run ferry` for the program, `npm test` for the prototypes and the format, `npm run site` for the website. `cargo kani -p ferry-core` for the proofs.
- **Check what it costs.** [Choose the test](docs/performance.md#which-test-fits) that catches the failure. For a speed fix, count work across the whole action as inputs grow. Run `npm run performance -- --watch` while editing.
- **Numbers on the site** come from files in `prototype/results/` and `research/`. Never type a result by hand.
- **Shipping** is in `docs/releases.md`. `main` always works. Never move or reuse a tag.
- **Decisions** are in `docs/decisions.md`. Don’t reopen a “No” without new evidence. What’s next is in `docs/plan.md`.
- **Screens** follow `DESIGN.md`. **Words** for people follow `docs/words.md`.
- **Never** add comics, scrapers or built-in sources.

A workaround for a tool or a model starts with `Until YYYY-MM-DD:`. After that day the gate asks for it to go.
