// node ferry/interrupt-repair.mjs [seed]. Kill only our repair process, at seeded
// byte offsets in the replacement it writes. The intact pages come from this disk.
import { fileURLToPath } from "node:url"
import assert from "node:assert/strict"
import { spawn, spawnSync } from "node:child_process"
import { once } from "node:events"
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { DatabaseSync } from "node:sqlite"
import { setImmediate } from "node:timers/promises"
import { unzip } from "../prototype/cbz.mjs"
import { zip } from "../prototype/onefile.mjs"

const seed = Number(process.argv[2] ?? 261226)
assert(Number.isInteger(seed) && seed > 0 && seed <= 0xffffffff, "Pass a positive 32-bit seed")
let state = seed
const draw = n => { state ^= state << 13; state ^= state >>> 17; state ^= state << 5; return (state >>> 0) % n }
const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-interrupt-repair-"), shelf = tmp + "/shelf", data = tmp + "/data"
const file = shelf + "/Tide.cbz", donor = shelf + "/Spare.cbz", args = [shelf, "--data", data]
const repair = ["repair", ...args, "--keep-free", "0"]
const run = (command, status = 0) => {
  const r = spawnSync(ferry, command, { encoding: "utf8", timeout: 30000 })
  assert.equal(r.status, status, command[0] + ": " + (r.error ?? r.stdout + r.stderr))
}

// As in mend.test.mjs, a disk error changes bytes without a user editing the file.
// Only the index in this run's temporary directory is touched.
function damage(bytes) {
  writeFileSync(file, bytes)
  const s = statSync(file, { bigint: true })
  const db = new DatabaseSync(data + "/" + readdirSync(data).find(f => /^[0-9a-f]+-.*\.db$/.test(f)))
  try {
    const r = db.prepare("update file set size = ?, changed = ?, touched = ?, inode = ? where cast(path as text) = 'Tide.cbz'").run(s.size, s.mtimeNs, s.ctimeNs, s.ino)
    assert.equal(r.changes, 1)
  } finally { db.close() }
  run(["check", ...args], 1)
}

async function interrupt(offset) {
  const child = spawn(ferry, repair, { stdio: "ignore" })
  const done = once(child, "close"), part = shelf + "/.ferry-" + child.pid + "-0.part"
  try {
    const until = Date.now() + 15000
    while (child.exitCode === null && child.signalCode === null && Date.now() < until) {
      const size = statSync(part, { throwIfNoEntry: false })?.size
      if (size >= offset) {
        assert(child.kill("SIGKILL"))
        assert.equal((await done)[1], "SIGKILL")
        return size
      }
      await setImmediate()
    }
    assert.fail("repair did not reach the interruption point")
  } finally {
    if (child.exitCode === null && child.signalCode === null) child.kill("SIGKILL")
    await done
  }
}

try {
  console.log("repair seed " + seed)
  mkdirSync(shelf)
  const pictures = Array.from({ length: 32 }, (_, i) => [
    String(i + 1).padStart(2, "0") + ".png",
    Buffer.concat([Buffer.from("89504e470d0a1a0a0000000d4948445200000320000004b0", "hex"), Buffer.alloc(512 * 1024, i)])
  ])
  const entries = [...pictures, ["note.txt", Buffer.from("Keep my note")]]
  const spare = zip(pictures)
  writeFileSync(donor, spare)
  writeFileSync(file, zip(entries))
  run(["look", ...args])
  for (let i = 0; i < 4; i++) {
    const bad = readFileSync(file), page = draw(pictures.length)
    const at = bad.indexOf(pictures[page][1])
    assert(at >= 0)
    bad[at + 100 + draw(500000)] ^= 1 << draw(8)
    damage(bad)
    const offset = (i * 3 + draw(3) + 1) * 1024 * 1024
    const stopped = await interrupt(offset)
    assert(readFileSync(file).equals(bad), "interrupted repair changed the original")
    run(repair)
    const fixed = readFileSync(file)
    assert.deepEqual(unzip(fixed), entries)
    assert(readFileSync(donor).equals(spare), "repair changed the spare")
    assert.deepEqual(readdirSync(shelf).sort(), ["Spare.cbz", "Tide.cbz"])
    run(["check", ...args])
    run(repair)
    assert(readFileSync(file).equals(fixed), "second repair changed the recovered archive")
    console.log(`ok  page ${page + 1}, target ${offset}, interrupted at ${stopped} bytes, restarted and verified`)
  }
} finally { rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) }
