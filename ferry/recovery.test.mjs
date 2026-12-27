// Exercise the installer's activation and restore steps independently of downloads.
// CI uses two named copies of the tested CLI. Pass an older Ferry as argv[2] to
// repeat with different implementations. Every file lives under a fresh home.
import assert from "node:assert/strict"
import { execFileSync, spawnSync } from "node:child_process"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, renameSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { fileURLToPath } from "node:url"
import { zip } from "../prototype/onefile.mjs"

const current = realpathSync(process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url)))
const prior = process.argv[2] ? realpathSync(process.argv[2]) : current
const root = realpathSync(mkdtempSync(join(tmpdir(), "ferry-recovery-")))
const env = { PATH: process.env.PATH, HOME: root, TMPDIR: root, XDG_DATA_HOME: root, CFFIXED_USER_HOME: root }
const books = join(root, "books"), home = join(root, "data")
const comic = join(books, "Station", "Chapter 1.cbz")
const archive = zip([1, 2, 3, 4].map(n => [n + ".png", Buffer.concat([
  Buffer.from("89504e470d0a1a0a0000000d4948445200000320000004b0", "hex"), Buffer.alloc(512, n),
])]))
const cli = (exe, ...args) => JSON.parse(execFileSync(exe, [...args, books, "--data", home, "--json"], { env, timeout: 15000 }))

// Stop exactly after each real filesystem operation, without an EXIT trap or
// changes to the production script. A process exit cannot simulate a disk fault.
const installer = readFileSync(new URL("../site/online/install.sh", import.meta.url), "utf8")
const functions = installer.slice(0, installer.indexOf("\nmain() {"))
const cuts = [
  ["reserve", 'stage=$dir/.ferry-update'],
  ["copy", 'cp "$1" "$stage/new"'],
  ["startup", '"$stage/new" version'],
  ["probe", "check_reader 2>/dev/null"],
  ["link", 'ln "$dir/ferry" "$stage/previous"'],
  ["save", 'mv -f "$stage/previous" "$dir/.ferry-previous"'],
  ["publish", 'mv -f "$stage/new" "$dir/ferry"'],
]
function interrupted(line) {
  const lines = functions.split("\n")
  const matches = lines.filter(s => s.trimStart().startsWith(line))
  assert.equal(matches.length, 1, line)
  lines.splice(lines.indexOf(matches[0]) + 1, 0, "  exec sh -c 'exit 79'")
  return lines.join("\n")
}
function reader(version, binary) {
  const quoted = "'" + binary.replaceAll("'", "'\\''") + "'"
  return '#!/bin/sh\nif [ "$1" = version ]; then echo ferry ' + version + '; exit 0; fi\nexec ' + quoted + ' "$@"\n'
}
const old = reader("0.1.0", prior), next = reader("0.2.0", current)
const start = '\ndir="$1"\nhave="$FERRY_RUNNING"\ntmp= stage=\ntrap cleanup EXIT\nactivate "$2"\n'
const database = run => {
  const db = new DatabaseSync(join(home, "yours.db"))
  try { return run(db) } finally { db.close() }
}

try {
  mkdirSync(join(books, "Station"), { recursive: true })
  writeFileSync(comic, archive)
  cli(current, "look")
  const [{ release }] = cli(current, "shelf").works
  const key = readFileSync(join(home, "key"))
  const draft = text => Buffer.from(JSON.stringify({ version: 2, intent: "draft", primary: { release, place: "3" }, draft: text }))
  database(db => {
    const { shelf } = db.prepare("select distinct shelf from choice").get()
    db.prepare("insert into checkpoint(shelf, window, revision, record, previous) values (?,1,2,?,?)")
      .run(shelf, draft("saved 雨"), draft("original"))
  })
  const windows = () => database(db => db.prepare("select * from checkpoint order by shelf,window").all())
  const savedWindows = windows()
  for (const rollback of [false, true]) {
    for (const [point, line] of cuts) {
      if (rollback ? ["link", "save"].includes(point) : point === "probe") continue
      const dir = join(root, (rollback ? "rollback " : "activate ") + point)
      const live = join(dir, "ferry"), backup = join(dir, ".ferry-previous"), stage = join(dir, ".ferry-update")
      const source = rollback ? backup : join(dir, "candidate")
      const from = rollback ? next : old, to = rollback ? old : next
      mkdirSync(dir)
      writeFileSync(live, from, { mode: 0o755 })
      writeFileSync(source, to, { mode: 0o755 })
      const run = body => spawnSync("sh", ["-c", body + start, "activate", dir, source], {
        env: { ...env, FERRY_RUNNING: rollback ? "0.2.0" : "0.1.0", FERRY_RESTORE: rollback ? "1" : "" },
        encoding: "utf8", timeout: 20000,
      })
      cli(live, "read", release, "--page", "3")
      cli(live, "mark", release, "--page", "2")
      const result = run(interrupted(line))
      assert.equal(result.status, 79, result.stderr)
      assert.ok(existsSync(stage))
      assert.equal(readFileSync(live, "utf8"), point === "publish" ? to : from)
      if (rollback || point === "save" || point === "publish") assert.equal(readFileSync(backup, "utf8"), old)
      const blocked = run(functions)
      assert.notEqual(blocked.status, 0)
      assert.match(blocked.stderr, /interrupted install/)
      const check = (exe, page, marks) => {
        const state = cli(exe, "pages", release)
        assert.equal(state.page, page)
        assert.deepEqual(state.marks, marks)
        assert.deepEqual(windows(), savedWindows)
        assert.deepEqual(readFileSync(join(home, "key")), key)
        assert.deepEqual(readFileSync(comic), archive)
      }
      check(live, 3, [2])
      // Both installer processes have exited. Set the abandoned stage aside as documented.
      renameSync(stage, join(dir, "interrupted"))
      if (point !== "publish") {
        const retry = run(functions)
        assert.equal(retry.status, 0, retry.stderr)
      }
      assert.equal(readFileSync(live, "utf8"), to)
      assert.equal(readFileSync(backup, "utf8"), old)
      check(live, 3, [2])
      cli(live, "read", release, "--page", "1")
      cli(live, "mark", release, "--page", "2", "--off")
      check(current, 1, [])
      check(prior, 1, [])
      console.log("ok   " + (rollback ? "rollback" : "activation") + " interrupted after " + point + " preserves edits and both drafts")
    }
  }
} finally {
  rmSync(root, { recursive: true, force: true })
}
