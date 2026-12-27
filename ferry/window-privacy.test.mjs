// Compare the ordinary agent handshake and feedback on two disposable shelves.
// Explicit shelf calls can read progress. A private window is never a shelf tool.
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { fileURLToPath } from "node:url"
import { validateFeedback } from "../prototype/diagnostics/schema.mjs"
import { zip } from "../prototype/onefile.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const root = mkdtempSync(join(tmpdir(), "ferry-window-"))
const fields = { category: "bug", observed: "The page did not open" }

function sample(label, page) {
  const home = join(root, label), books = join(home, "books"), data = join(home, "data")
  const title = "Local title " + label
  mkdirSync(join(books, title), { recursive: true })
  writeFileSync(join(books, title, "Chapter 1.cbz"), zip([1, 2, 3, 4].map(n => [
    n + ".png", Buffer.concat([Buffer.from("89504e470d0a1a0a0000000d4948445200000320000004b0", "hex"), Buffer.alloc(512, n)]),
  ])))
  function run(args, input) {
    const p = spawnSync(ferry, [...args, books, "--data", data], {
      env: { PATH: process.env.PATH, HOME: home }, input, encoding: "utf8", timeout: 15000,
    })
    if (p.error) throw p.error
    assert.equal(p.status, 0, p.stderr)
    assert.equal(p.stderr, "")
    return p.stdout
  }
  const cli = (...args) => JSON.parse(run([...args, "--json"]))
  cli("look")
  const [{ release }] = cli("shelf").works
  cli("read", release, "--page", String(page))
  assert.equal(cli("shelf").works[0].page, page)

  // Use the identity assigned by the engine. Neither MCP surface can seed a window.
  const contents = ["/private/" + label, "draft-" + label, "search-" + label, "token=" + label, "「quote-" + label + "」"]
  const record = { version: 2, intent: "draft", primary: { release, place: String(page) }, draft: contents.join("\n") }
  const bytes = Buffer.from(JSON.stringify(record))
  const previous = Buffer.from(JSON.stringify({ ...record, draft: "older-" + label }))
  const db = new DatabaseSync(join(data, "yours.db"))
  try {
    const shelves = db.prepare("select distinct shelf from choice").all()
    assert.equal(shelves.length, 1)
    db.prepare("insert into checkpoint(shelf, window, revision, record, previous) values (?,1,2,?,?)")
      .run(shelves[0].shelf, bytes, previous)
    const snapshot = () => db.prepare("select revision, record, previous from checkpoint").get()
    const saved = snapshot()
    assert.deepEqual(Buffer.from(saved.record), bytes)
    const context = []
    for (const full of [false, true]) {
      const requests = [["initialize"], ["server/discover"], ["tools/list"]]
      if (!full) requests.push(["tools/call", { name: "actions" }])
      const invoke = (action, args) => ["tools/call", full ? { name: action, arguments: args }
        : { name: "manage", arguments: { action, with: args } }]
      requests.push(invoke("checkpoint", { op: "load", window: 1 }), invoke("feedback", fields))
      const input = requests.map(([method, params], id) => JSON.stringify({ jsonrpc: "2.0", id, method, params })).join("\n") + "\n"
      const raw = run(full ? ["mcp", "--full"] : ["mcp"], input)
      assert.ok(!raw.includes(label))
      const replies = raw.trim().split("\n").map(line => JSON.parse(line)).sort((a, b) => a.id - b.id)
      assert.deepEqual(replies.map(r => r.id), requests.map((_, i) => i))
      const feedback = replies.pop().result
      assert.equal(feedback.isError, false)
      assert.deepEqual(JSON.parse(feedback.content[0].text), feedback.structuredContent)
      assert.equal(replies.pop().error.code, -32602)
      assert.ok(replies.every(r => r.result && !r.error))
      assert.ok(!replies[2].result.tools.some(t => t.name === "checkpoint"))
      context.push(replies)
      checkDraft(feedback.structuredContent)
    }
    checkDraft(JSON.parse(run(["feedback", "--json"], fields.observed + "\n")))
    // Positive control. This is the chosen shelf, not an empty fallback.
    // Explicitly requesting it reveals the title and page, never the draft.
    const request = { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "shelf", arguments: {} } }
    const visible = JSON.parse(run(["mcp", "--full"], JSON.stringify(request) + "\n")).result
    const [work] = visible.structuredContent.works
    assert.equal(work.series, title)
    assert.equal(work.page, page)
    for (const text of [...contents, "older-" + label]) assert.ok(!JSON.stringify(visible).includes(text))
    assert.deepEqual(snapshot(), saved)
    return context
  } finally {
    db.close()
  }
}

function checkDraft(value) {
  const { id, build, ...answers } = validateFeedback(value)
  assert.deepEqual(answers, { ...fields, expected: "", reproduction: "", workaround: "" })
}

try {
  assert.deepEqual(sample("violet703", 1), sample("ochre582", 3))
  console.log("ok   Default agent context and feedback exclude both checkpoint generations and reading history")
} finally {
  rmSync(root, { recursive: true, force: true })
}
