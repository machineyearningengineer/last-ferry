// A backup made here, with no real reader, website or media. Each call starts a fresh process.
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { gzipSync } from "node:zlib"

const ferry = resolve(process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url)))
const root = mkdtempSync(join(tmpdir(), "ferry-mihon-"))
const file = join(root, "sample.tachibk"), books = join(root, "Books")
const v = n => n < 128 ? [n] : [(n & 127) | 128, ...v(Math.floor(n / 128))]
const field = (n, bytes) => [...v(n * 8 + 2), ...v(bytes.length), ...bytes]
function comic(title, id, chapter) {
  const f = Buffer.alloc(4)
  f.writeFloatLE(chapter)
  return field(1, [8, 42, ...field(2, Buffer.from(id)), ...field(3, Buffer.from(title)), ...field(16, [32, 1, 77, ...f])])
}
const save = (...rows) => writeFileSync(file, gzipSync(Buffer.from(rows.flat())))
function run(command, args = [], refused = false, home = "Index") {
  const r = spawnSync(ferry, [command, ...args, books, "--data", join(root, home), "--json"],
    { cwd: root, encoding: "utf8", timeout: 15000, env: { ...process.env, HOME: root } })
  assert.equal(r.status, refused ? 2 : 0, command + " " + r.stderr)
  return refused ? r.stderr + r.stdout : JSON.parse(r.stdout)
}
const call = (...args) => run("mihon", args)
const list = () => run("remembered").remembered
const find = id => list().find(x => x.id === id)
try {
  mkdirSync(books)
  run("look")
  assert.deepEqual(call("--list"), {effect:"history.read", jobs:[], next:0})
  run("mihon", ["--list", "--file", file], true)
  run("mihon", ["--list", "--confirm", "oops"], true)
  const original = run("remember", ["--title", "Low Tide", "--upto", "1", "--state", "want"]).id
  const other = run("remember", ["--title", "Low Tide", "--another", "--upto", "2"]).id
  save(comic("Low Tide", "/tide", 3), comic("Rain", "/rain", 4), comic("Rain", "/rain", 5), comic("Light", "/sun", 6))
  const before = list()
  const preview = call("--file", file, "--most", "1")
  assert.equal(preview.effect, "history.read")
  assert.equal(preview.uncertain, 1)
  assert.equal(preview.confirm, "")
  assert.equal(preview.next, 1)
  const row = preview.rows[0]
  assert.deepEqual(row.choices.map(x => x.id).sort(), [other, original].sort())
  const resolveRow = choice => ["--file", file, "--resolve", JSON.stringify({ [row.id]: choice })]
  const choose = resolveRow(original)
  const plan = call(...choose)
  assert.equal(plan.total, 3)
  const second = call(...choose, "--skip", "1", "--most", "2")
  assert.equal(second.confirm, plan.confirm, "changing pages never changes approval")
  assert.deepEqual(second.rows.map(r => r.change), ["new", "more"])
  assert.equal(second.next, 3)
  assert.equal(call(...choose, "--skip", "3").next, 0)
  assert.deepEqual(list(), before)
  run("mihon", [...resolveRow(other), "--confirm", plan.confirm], true)
  run("mihon", [...choose, "--confirm", plan.confirm], true, "Elsewhere")
  const raw = readFileSync(file)
  save(comic("Other", "/x", 5))
  run("mihon", [...choose, "--confirm", plan.confirm], true)
  writeFileSync(file, raw)
  run("remember", ["--id", original, "--upto", "2"])
  run("mihon", [...choose, "--confirm", plan.confirm], true)
  const current = call(...choose)
  const first = call(...choose, "--confirm", current.confirm, "--batch", "1")
  assert.equal(first.state, "partial")
  assert.equal(first.committed, 1)
  const id = first.operation
  assert.equal(id, current.operation)
  rmSync(file)
  const recovered = call("--list").jobs[0]
  assert.equal(recovered.operation, id)
  assert.equal(recovered.state, "partial")
  assert.equal(recovered.committed, 1)
  assert.match(recovered.started, /^\d{4}-\d{2}-\d{2} \d{2}:\d{2} UTC$/)
  assert.equal(call("--status", id).committed, 1)
  assert.equal(call("--resume", id).state, "complete")
  assert.equal(call("--resume", id).committed, 3)
  assert.equal(list().length, 4)
  assert.equal(find(original).upto, "3")
  assert.equal(find(other).upto, "2")
  const rain = list().find(x => x.title === "Rain")
  assert.equal(rain.upto, "5")
  run("remember", ["--id", rain.id, "--title", "My Rain"])
  run("remember", ["--id", original, "--upto", "9"])
  const undo = call("--undo", id, "--batch", "1")
  assert.equal(undo.state, "undoing")
  assert.equal(call("--list").jobs[0].state, "undoing")
  assert.equal(call("--status", id).undone, 1)
  run("mihon", ["--resume", id], true)
  const done = call("--undo", id)
  assert.equal(done.state, "undone")
  assert.equal(done.conflicts, 2)
  assert.equal(find(original).upto, "9")
  assert.equal(find(original).state, "want")
  assert.equal(find(rain.id).title, "My Rain")
  assert.equal(list().some(x => x.title === "Light"), false)
  assert.equal(call("--undo", id).conflicts, 2)
  save(comic("New", "/new?private=local-test", 1), comic("Next", "/next", 3))
  const clean = call("--file", file)
  assert.equal(clean.uncertain, 0)
  assert.ok(!JSON.stringify(clean).includes("private=local-test"))
  const interrupted = call("--file", file, "--confirm", clean.confirm, "--batch", "1")
  assert.equal(interrupted.state, "partial")
  assert.ok(!JSON.stringify(list()).includes("private=local-test"))
  assert.equal(call("--status", interrupted.operation).committed, 1)
  run("remember", ["--title", "Next", "--upto", "17"])
  run("mihon", ["--resume", interrupted.operation], true)
  assert.equal(call("--cancel", interrupted.operation).state, "cancelled")
  assert.equal(call("--cancel", interrupted.operation).committed, 1)
  run("mihon", ["--resume", interrupted.operation], true)
  assert.equal(call("--undo", interrupted.operation).state, "undone")
  assert.equal(list().some(x => x.title === "New"), false)
  assert.equal(list().find(x => x.title === "Next").upto, "17")
  const afterUndo = call("--file", file)
  assert.equal(afterUndo.rows[0].change, "removed")
  assert.equal(afterUndo.rows[1].change, "choose")
  const untouched = call("--file", file, "--resolve", JSON.stringify({ [afterUndo.rows[1].id]: "skip" }))
  assert.equal(untouched.total, 0)
  assert.equal(untouched.skipped, 2)
  assert.equal(untouched.confirm, "")
  // A later edit back to the imported number has a newer clock. Its value alone is insufficient.
  const kept = run("remember", ["--title", "Glass", "--upto", "1"]).id
  save(comic("Glass", "/glass", 4))
  const single = call("--file", file).rows[0]
  const pick = ["--file", file, "--resolve", JSON.stringify({ [single.id]: kept })]
  const approved = call(...pick)
  const glass = call(...pick, "--confirm", approved.confirm)
  run("remember", ["--id", kept, "--upto", "8"])
  run("remember", ["--id", kept, "--upto", "4"])
  assert.equal(call("--undo", glass.operation).conflicts, 1)
  assert.equal(find(kept).upto, "4")
  save(comic("Untethered", "", 1))
  const stable = call("--file", file)
  call("--file", file, "--confirm", stable.confirm)
  assert.equal(call("--file", file).rows[0].change, "same")
  save(comic("Last", "/last", 2))
  const last = call("--file", file)
  call("--file", file, "--confirm", last.confirm)
  rmSync(file)
  const recent = call("--list", "--most", "2")
  assert.deepEqual(recent.jobs.map(j => j.operation), [last.operation, stable.operation])
  assert.ok(recent.jobs.every(j => j.state === "complete"))
  assert.equal(recent.next, 2)
  const older = call("--list", "--skip", String(recent.next))
  assert.equal(older.next, 0)
  assert.deepEqual([...recent.jobs, ...older.jobs], call("--list").jobs)
  for (const job of call("--list").jobs) {
    assert.deepEqual(Object.keys(job).sort(), ["committed","conflicts","operation","skipped","started","state","total","undone"])
  }
  assert.deepEqual(run("shelf").works, [])
  console.log("ok  Mihon cancellation, stale resume, private paths, removed titles and deferred matches")
  console.log("ok  Mihon offline review, stale inputs, explicit choice, safe retry, conditional undo and later edits")
} finally {
  rmSync(root, { force: true, recursive: true })
}
