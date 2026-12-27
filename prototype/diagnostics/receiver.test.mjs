import { test } from "node:test"
import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { localReceiver } from "./receiver.mjs"

const batch = (build = "1.2.3", count = 10) => ({
  id: randomUUID(), build, platform: "mac",
  counts: [{ action: "update", outcome: "ok", count }]
})
const feedback = () => ({
  id: randomUUID(), build: "1.2.3", category: "bug",
  observed: "Synthetic private example", expected: "Open", reproduction: "", workaround: ""
})
function setup(t, options) {
  const service = localReceiver(options)
  t.after(service.manage.close)
  return service
}
const json = JSON.stringify

test("submitters have no read or delete access, reports never cross channels", t => {
  const { submit, review, summary, manage } = setup(t)
  assert.deepEqual(Object.keys(submit), ["counts", "feedback"])
  const f = feedback(), b = batch()
  assert.equal(submit.counts(json(f)).status, "invalid")
  assert.equal(submit.feedback(json(b)).status, "invalid")
  assert.deepEqual(submit.feedback(json(f)), { id: f.id, status: "accepted" })
  assert.equal(submit.feedback(json(f)).status, "duplicate")
  assert.equal(submit.feedback(json({...f, observed:"changed"})).status, "conflict")
  review()[0].observed = "edit"
  assert.deepEqual(review(), [f])
  assert.deepEqual(summary(), [])
  assert.equal(manage.deleteFeedback(f.id), true)
  assert.deepEqual(review(), [])
})

test("malformed, oversize, extra and mislabeled data leave no record", t => {
  const { submit, review, summary } = setup(t)
  for (const body of [null, "{}", "{", json({...batch(), path:"fictional"}), json(batch())+" ".repeat(4096)]) {
    assert.deepEqual(submit.counts(body), {status:"invalid"})
  }
  const body = json({...feedback(), observed:"鳥".repeat(1000)})+" ".repeat(14000)
  assert.ok(body.length < 16384)
  assert.equal(submit.feedback(body).status, "invalid")
  assert.equal(submit.feedback(json({...feedback(), log:"no"})).status, "invalid")
  assert.deepEqual(review(), [])
  assert.deepEqual(summary(), [])
})

test("count reports once, hide sparse outcomes and compare matching builds numerically", t => {
  const { submit, summary, manage } = setup(t)
  const first = batch("1.2.9")
  for (let i=0;i<5;i++) {
    const b = i ? batch("1.2.9") : first
    assert.equal(submit.counts(json(b)).status, "accepted")
    assert.equal(submit.counts(json(b)).status, "duplicate")
    assert.equal(submit.counts(json({...b, platform:"ios"})).status, "conflict")
    const next = batch("1.2.10", 9)
    if (i !== 4) next.counts.push({ action:"update", outcome:"rollback", count:1 })
    submit.counts(json(next))
  }
  assert.equal(summary().length,1)
  const last = batch("1.2.10")
  last.counts = [{ action:"update", outcome:"rollback", count:1 }]
  submit.counts(json(last))
  const [a,b] = summary()
  assert.equal(a.attempts,50)
  assert.equal(b.reports,6)
  assert.equal(b.comparedWith,"1.2.9")
  assert.equal(b.rateChange,0.1)
  assert.deepEqual(b.outcomes,{ok:45,rollback:5})
  assert.ok(!json(summary()).includes(first.id))
  manage.deleteCounts(first.id)
  assert.equal(summary()[0].comparedWith,undefined)
  manage.deleteCounts(last.id)
  assert.deepEqual(summary(),[])
})

test("independent expiry, no lifetime extension on retry, no recovery after close", t => {
  let now = 0
  const { submit, review, summary, manage } = setup(t,{now:()=>now})
  const f = feedback()
  submit.feedback(json(f))
  for (let i=0;i<5;i++) submit.counts(json(batch()))
  assert.equal(summary().length,1)
  now = 7*86400000
  assert.deepEqual(summary(),[])
  assert.equal(submit.feedback(json(f)).status,"duplicate")
  now *= 2
  assert.deepEqual(review(),[])
  now = 0
  assert.deepEqual(review(),[])
  submit.feedback(json(f))
  manage.close()
  assert.deepEqual(review(),[])
  assert.equal(submit.feedback(json(f)).status,"closed")
  const fresh = setup(t)
  assert.deepEqual(fresh.review(),[])
  assert.deepEqual(fresh.summary(),[])
})

test("capacity is separate, retries succeed at capacity and deletion makes room", t => {
  const { submit, manage } = setup(t)
  const first = batch()
  submit.counts(json(first))
  for (let i=1;i<256;i++) assert.equal(submit.counts(json(batch())).status,"accepted")
  assert.equal(submit.counts(json(batch())).status,"full")
  assert.equal(submit.counts(json(first)).status,"duplicate")
  assert.equal(submit.feedback(json(feedback())).status,"accepted")
  manage.deleteCounts(first.id)
  assert.equal(submit.counts(json(batch())).status,"accepted")
})
