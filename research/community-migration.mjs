// node research/community-migration.mjs
// Move signed files between two temporary folders. No listener, real library or saved owner key.
import assert from "node:assert/strict"
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { community, restoreBackup, speaker } from "../prototype/community.mjs"
import { newKey, sha } from "../prototype/pack.mjs"

const key = newKey(), options = { door: "invite", now: () => Date.UTC(2026, 0, 1) }
const room = community(key, options), owner = speaker(key, key.id)
const writer = newKey(), guest = newKey()
const post = speaker(writer, key.id), visitor = speaker(guest, key.id)
const release = sha("Fictional chapter"), work = "The crossing"
const removed = ["REMOVE_BY_OWNER", "RETRACT_BY_WRITER"]
const note = (say, more = {}) => post("comment", { name: "Sam", about: release, say, ...more })

// Leave neighbours on both sides so that discarding the whole thread cannot pass.
await room.hear(owner("invite", { who: writer.id }))
await room.hear(owner("invite", { who: guest.id }))
const keep = await room.hear(note("The boat leaves at dawn.", { page: 1 }))
const erase = await room.hear(note(removed[0]))
const retract = await room.hear(note(removed[1]))
const reply = await room.hear(note("Check the tide.", { reply: erase }))
await room.hear(post("wish", { work }))
await room.hear(visitor("wish", { work }))
assert.equal(room.wish(work).votes.size, 2)
const old = room.backup(), oldLedger = room.ledger()
for (const word of removed) assert(old.includes(word), "Old backup must contain the original words")
await room.hear(owner("erase", { comment: erase }))
await room.hear(post("takeback", { comment: retract }))
await room.hear(owner("ban", { who: guest.id, why: "Trial ban" }))
const latest = room.backup(), ledger = room.ledger()
// The recipient gets this fingerprint from the operator, separately from the files.
const expected = sha(ledger)
assert.notEqual(sha(oldLedger), expected)

function clean(value) {
  for (const word of removed) assert(!JSON.stringify(value).includes(word), "Removed text survived")
}
function check(restored) {
  const rows = restored.about(release).comments
  assert.deepEqual(rows.map(c => c.id), [keep, erase, retract, reply])
  assert.deepEqual(rows.map(c => c.state), ["shown", "gone", "gone", "shown"])
  assert.equal(JSON.parse(JSON.parse(rows[3].raw).body).reply, erase)
  assert.deepEqual([...restored.wish(work).votes], [writer.id])
  assert.deepEqual(restored.audit().map(r => r.action), ["erase", "takeback", "ban"])
  assert.equal(JSON.stringify(restored.audit()), JSON.stringify(room.audit()))
  clean([rows, restored.waiting(), restored.audit(), restored.backup(), restored.ledger()])
}
function changed(bytes) {
  // Keep the JSON readable. A parse error would tell us nothing about signed contents.
  const envelope = JSON.parse(bytes)
  envelope.body = JSON.stringify({ ...JSON.parse(envelope.body), extra: "different" })
  return Buffer.from(JSON.stringify(envelope))
}

const root = mkdtempSync(join(tmpdir(), "ferry-migration-"))
try {
  const from = join(root, "source"), to = join(root, "destination")
  mkdirSync(from)
  mkdirSync(to)
  function move(name, value) {
    writeFileSync(join(from, name), value, { mode: 0o600 })
    copyFileSync(join(from, name), join(to, name))
    return readFileSync(join(to, name))
  }
  const snapshot = move("current", latest), earlier = move("previous", old), records = move("ledger", ledger)
  rmSync(from, { recursive: true })
  const restore = (data, log = records, pin = expected) => restoreBackup(key, options, data, log, pin)
  const current = await restore(snapshot)
  check(current)
  await assert.rejects(current.hear(visitor("wish", { work })), /banned/i)
  console.log("Current backup kept the thread, reply, wish, audit records and ban.")
  const earlierRoom = await restore(earlier)
  check(earlierRoom)
  await assert.rejects(earlierRoom.hear(visitor("wish", { work })), /banned/i)
  console.log("Current ledger removed both deleted texts from an earlier snapshot and its next backup.")

  await assert.rejects(restore(changed(snapshot)))
  const altered = changed(records)
  await assert.rejects(restore(snapshot, altered, sha(altered)))
  await assert.rejects(restore(snapshot, records, sha("Wrong fingerprint")))
  await assert.rejects(restore(earlier, Buffer.from(oldLedger)))
  await assert.rejects(restore(snapshot, Buffer.from(oldLedger), sha(oldLedger)))
  await assert.rejects(restore(snapshot, records, ""))
  await assert.rejects(restoreBackup(newKey(), options, snapshot, records, expected))
  console.log("Rejected changed backup or ledger, wrong or missing fingerprint, stale ledger, older revision and wrong group.")
} finally {
  rmSync(root, { recursive: true, force: true })
}
