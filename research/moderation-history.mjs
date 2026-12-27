// node research/moderation-history.mjs
// Each command runs in a fresh process. The two owner branches use isolated
// copies of a disposable identity created here, never the operator's data.
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { cpSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const root = mkdtempSync(join(tmpdir(), "ferry-moderation-"))
const data = who => join(root, who + "-data")
const books = who => join(root, who + "-books")
function run(who, args, expected = 0) {
  mkdirSync(books(who), { recursive: true })
  const result = spawnSync(ferry, [...args, books(who), "--json", "--data", data(who)], {
    encoding: "utf8", timeout: 15000, cwd: root,
  })
  assert.equal(result.status, expected, who + " " + args[0] + ": " + (result.error ?? result.stderr))
  return expected ? result.stderr + result.stdout : JSON.parse(result.stdout)
}
const files = dir => readdirSync(dir).filter(name => name.endsWith(".decision")).sort()
const snapshot = dir => files(dir).map(name => [name, readFileSync(join(dir, name))])
function clone(dir, name) {
  const dest = join(root, name)
  cpSync(dir, dest, { recursive: true })
  return dest
}

try {
  const { group } = run("owner", ["group", "Harbour"])
  assert(group)
  const talk = join(root, "talk")
  mkdirSync(talk)
  const rules = (dir, expect) => ["rules", group, dir, ...(expect ? ["--expect", expect] : [])]
  function change(who, dir, preset) {
    const before = snapshot(dir)
    run(who, [...rules(dir), "--preset", preset])
    for (const [name, bytes] of before) assert(bytes.equals(readFileSync(join(dir, name))))
    const added = files(dir).filter(name => !before.some(([other]) => other === name))
    assert.equal(added.length, 1)
    return added[0]
  }
  function read(who, dir, presets, expect) {
    const { history, preset, latest } = run(who, rules(dir, expect))
    assert.equal(preset, presets.at(-1))
    assert.deepEqual(history.map(item => item.preset), presets)
    assert.deepEqual(history.map(item => item.number), presets.map((_, i) => i + 1))
    assert(history.every(item => item.by === group && item.to === group && item.action === "rules"))
    assert(history[0].previous == null && history.slice(1).every(item => item.previous))
    assert.match(latest, /^[0-9a-f]{64}$/)
    return latest
  }
  function refused(who, dir, reason, expect) {
    const before = snapshot(dir)
    const message = run(who, rules(dir, expect), 2)
    assert.match(message, reason)
    assert.deepEqual(snapshot(dir), before)
  }

  change("owner", talk, "quiet")
  const earlier = clone(talk, "earlier")
  read("reader", earlier, ["quiet"])
  // Freeze both the public history and private owner state at the same point.
  const branch = clone(talk, "branch")
  cpSync(data("owner"), data("second"), { recursive: true })
  const middle = change("owner", talk, "lively")
  const other = change("second", branch, "normal")
  assert.notEqual(middle, other)
  const checkpoint = read("left", talk, ["quiet", "lively"])
  read("right", branch, ["quiet", "normal"])
  console.log("ok  independent readers accept each signed branch on its own")

  refused("left", branch, /group history is older or has changed/i)
  read("left", talk, ["quiet", "lively"])
  console.log("ok  a returning reader refuses a switch to a different branch of equal length")

  const mixed = clone(talk, "mixed")
  cpSync(join(branch, other), join(mixed, other))
  refused("fresh", mixed, /conflicting group decisions/i)
  console.log("ok  a fresh reader refuses two valid decisions at the same position")

  const prefix = clone(talk, "prefix")
  change("owner", talk, "normal")
  const full = ["quiet", "lively", "normal"]
  const current = read("reader", talk, full)
  const missing = /trusted decision is missing/i
  refused("pinned", earlier, missing, current)
  assert.equal(read("pinned", talk, full, current), current)
  console.log("ok  a trusted decision lets a new reader reject an intact old folder and accept the current one")
  assert.equal(read("extension", talk, full, checkpoint), current)
  refused("extension", prefix, /group history is older or has changed/i, checkpoint)
  console.log("ok  a new reader accepts a valid extension and remembers its latest decision")
  refused("retry", branch, missing, checkpoint)
  assert.equal(read("retry", talk, full, checkpoint), current)
  console.log("ok  a failed first check does not lock a reader onto the unwanted branch")

  const changed = clone(talk, "changed")
  const file = join(changed, middle)
  const envelope = JSON.parse(readFileSync(file, "utf8"))
  const body = JSON.parse(envelope.body)
  assert.equal(body.preset, "lively")
  envelope.body = JSON.stringify({ ...body, preset: "quiet" })
  writeFileSync(file, JSON.stringify(envelope))
  refused("changed-reader", changed, /missing or conflicting group decision/i, current)
  console.log("ok  a changed decision is refused even with the right latest ID")

  const gap = clone(talk, "gap")
  rmSync(join(gap, middle))
  refused("gap-reader", gap, /missing or conflicting group decision/i)
  console.log("ok  a fresh reader refuses history with its middle decision missing")

  const latest = join(root, "latest")
  renameSync(talk, latest)
  renameSync(earlier, talk)
  read("newcomer", talk, ["quiet"])
  refused("reader", talk, /group history is older or has changed/i)
  renameSync(talk, earlier)
  renameSync(latest, talk)
  read("reader", talk, full)
  console.log("ok  a returning reader refuses the old folder and still accepts the current one")

  const restorePoint = read("owner", talk, full)
  const moved = clone(talk, "moved")
  for (const part of ["groups", "discussion"]) {
    cpSync(join(data("owner"), part), join(data("restored"), part), { recursive: true })
  }
  assert.equal(run("restored", ["group", "Harbour"]).group, group)
  assert.equal(read("restored", moved, full, restorePoint), restorePoint)
  change("restored", moved, "quiet")
  read("reader", moved, [...full, "quiet"], restorePoint)
  console.log("ok  a restored owner signs the next decision and a returning reader accepts it")
} finally {
  rmSync(root, { recursive: true, force: true, maxRetries: 5 })
}
