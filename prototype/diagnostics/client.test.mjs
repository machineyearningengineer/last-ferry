import assert from "node:assert/strict"
import { test, after } from "node:test"
import { Diagnostics } from "./client.mjs"
import { outcomes } from "./schema.mjs"

// Isolate the synthetic transport from the invoking shell's environment.
const original = process.env.DO_NOT_TRACK
delete process.env.DO_NOT_TRACK
after(() => { if (original !== undefined) process.env.DO_NOT_TRACK = original })

const options = { platform: "mac", build: "1.2.3" }
const receipt = ({ id }) => ({ id, status: "accepted" })
function enabled(send) {
  const client = new Diagnostics({ ...options, send })
  assert.equal(client.setEnabled(true), true)
  return client
}

test("clean install, upgrade and refused consent never send or backfill", async () => {
  const sent = []
  for (const build of ["1.2.3", "1.2.4"]) {
    const client = new Diagnostics({ ...options, build, send: b => sent.push(b) })
    assert.equal(client.enabled, false)
    for (const value of [false, undefined, "true", 1]) {
      assert.equal(client.setEnabled(value), false)
      assert.equal(client.record("update", "failed"), false)
      assert.equal(await client.flush(), "disabled")
    }
    client.setEnabled(true)
    assert.equal(await client.flush(), "empty")
  }
  assert.deepEqual(sent, [])
})

test("system opt-out wins and removing it does not resume collection", async () => {
  const client = enabled(receipt)
  client.record("open", "ok")
  process.env.DO_NOT_TRACK = "1"
  try {
    assert.equal(await client.flush(), "disabled")
    assert.equal(client.setEnabled(true), false)
  } finally {
    delete process.env.DO_NOT_TRACK
  }
  assert.equal(client.enabled, false)
  client.setEnabled(true)
  assert.deepEqual(client.preview(), [])
  client.setDoNotTrack(true)
  assert.equal(client.setEnabled(true), false)
  client.setDoNotTrack(false)
  assert.equal(client.enabled, false)
})

test("local preview counts all outcomes, excludes event order and rejects free text", async () => {
  const client = enabled()
  for (const [action, values] of Object.entries(outcomes).reverse()) {
    for (const outcome of values) assert.equal(client.record(action, outcome), true)
    client.record(action, "ok")
  }
  for (const action of ["__proto__", "constructor", "notes", ["command"], null]) {
    assert.equal(client.record(action, "ok"), false)
  }
  for (const outcome of ["damaged", "my file", { query: "private" }, new Error("file")]) {
    assert.equal(client.record("command", outcome), false)
  }
  assert.equal(await client.flush(), "local")
  const [batch] = client.preview()
  const counts = Object.keys(outcomes).sort().flatMap(action => [...outcomes[action]].sort().map(outcome =>
    ({ action, outcome, count: outcome === "ok" ? 2 : 1 })))
  assert.deepEqual(batch, { ...options, id: batch.id, counts })
  batch.counts[0].count = 100
  assert.notEqual(client.preview()[0].counts[0].count, 100)
  client.clear()
  assert.equal(client.enabled, true)
  assert.deepEqual(client.preview(), [])
})

test("invalid build or platform never reaches the transport", async () => {
  const sent = []
  for (const field of ["platform", "build"]) {
    const client = new Diagnostics({ ...options, [field]: "private file", send: b => sent.push(b) })
    client.setEnabled(true)
    client.record("update", "ok")
    assert.throws(() => client.preview(), /Invalid report/)
    await assert.rejects(client.flush(), /Invalid report/)
  }
  assert.deepEqual(sent, [])
})

test("lost response retries the same batch and new activity uses a fresh id", async () => {
  const sent = []
  const client = enabled(batch => {
    sent.push(structuredClone(batch))
    if (sent.length === 1) {
      batch.counts[0].count = 10
      throw new Error("sensitive transport failure")
    }
    return sent.length === 2 ? { id: batch.id, status: "duplicate" } : receipt(batch)
  })
  client.record("update", "rollback")
  assert.equal(await client.flush(), "retry")
  client.record("update", "ok")
  assert.equal(client.preview().length, 2)
  assert.equal(await client.flush(), "duplicate")
  assert.deepEqual(sent[1], sent[0])
  assert.equal(await client.flush(), "accepted")
  assert.notEqual(sent[1].id, sent[2].id)
  assert.deepEqual(sent[2].counts, [{ action: "update", outcome: "ok", count: 1 }])
  assert.equal(await client.flush(), "empty")
})

test("bad acknowledgements stop at three attempts and batches stop at 1000 outcomes", async () => {
  const replies = [() => null, () => receipt({ id: "wrong" }), b => ({ id: b.id, status: "queued" })]
  const client = enabled(b => replies.shift()(b))
  for (let i = 0; i < 1000; i++) assert.equal(client.record("import", "ok"), true)
  assert.equal(client.record("import", "ok"), false)
  assert.equal(client.record("update", "ok"), false)
  for (const expected of ["retry", "retry", "unconfirmed", "empty"]) {
    assert.equal(await client.flush(), expected)
  }
  assert.equal(replies.length, 0)
})

test("retry window expires without sending a stale batch", async t => {
  const sent = []
  let now = 0
  t.mock.method(performance, "now", () => now)
  const client = enabled(b => sent.push(b))
  client.record("open", "slow")
  assert.equal(await client.flush(), "retry")
  now += 3600000
  assert.equal(await client.flush(), "expired")
  assert.equal(sent.length, 1)
  assert.deepEqual(client.preview(), [])
})

test("timeout releases a stalled attempt without a second concurrent send", async t => {
  t.mock.timers.enable({ apis: ["setTimeout"] })
  let aborted
  const client = enabled((_, { signal }) => {
    aborted = signal
    return new Promise(() => {})
  })
  client.record("restore", "failed")
  const waiting = client.flush()
  assert.equal(await client.flush(), "busy")
  t.mock.timers.tick(10000)
  assert.equal(await waiting, "retry")
  assert.equal(aborted.aborted, true)
})

test("revoking consent drops both batches and a late response cannot clear new work", async () => {
  let signal
  const pending = Promise.withResolvers()
  const client = enabled((batch, options) => {
    signal = options.signal
    return pending.promise
  })
  client.record("update", "ok")
  const waiting = client.flush()
  client.record("update", "failed")
  const [first] = client.preview()
  client.setEnabled(false)
  assert.equal(signal.aborted, true)
  client.setEnabled(true)
  assert.deepEqual(client.preview(), [])
  client.record("restore", "ok")
  pending.resolve(receipt(first))
  assert.equal(await waiting, "cancelled")
  assert.deepEqual(client.preview()[0].counts, [{ action: "restore", outcome: "ok", count: 1 }])
})

test("restore counts never carry the window, reading history or personal statistics", async () => {
  const sent = []
  const client = new Diagnostics({ ...options, send: batch => { sent.push(batch); return receipt(batch) } })
  const privateState = {
    checkpoint: { intent: "draft", draft: "private quotation", primary: { place: "3" } },
    history: ["private title"], stats: { sessions: 7 }, search: "/private/book.cbz",
  }
  for (const on of [false, true]) {
    if (on) client.setEnabled(true)
    assert.equal(client.record("restore", privateState), false)
    for (const key of Object.keys(privateState)) assert.equal(client.record(key, "ok"), false)
    assert.equal(client.record("restore", "ok", privateState), on)
    if (!on) {
      assert.deepEqual(client.preview(), [])
      assert.equal(await client.flush(), "disabled")
      assert.deepEqual(sent, [])
    }
  }
  const [review] = client.preview()
  assert.deepEqual(review, { ...options, id: review.id, counts: [{ action: "restore", outcome: "ok", count: 1 }] })
  await client.flush()
  assert.deepEqual(sent, [review])
})
