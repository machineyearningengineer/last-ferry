// Exercise the offline bundle with an in-memory disk, clock and second tab.
import { readFileSync } from "node:fs"
import { test } from "node:test"
import assert from "node:assert/strict"

const html = readFileSync(process.argv[2] ?? new URL("../dist/play.html", import.meta.url), "utf8")
const source = html.match(/<script type="module">([\s\S]*?)<\/script>/)[1]
const disk = new Map, elements = new Map
let full = false, tick, draws = 0, time = 1
function request(work) {
  const q = { transaction: {} }
  queueMicrotask(() => {
    try {
      q.result = work()
      q.onsuccess?.()
      q.transaction.oncomplete?.()
    }
    catch (error) { q.error = error; q.onerror?.() }
  })
  return q
}
const store = {
  get: k => request(() => disk.get(k)), getKey: k => request(() => disk.has(k) ? k : undefined),
  clear: () => request(() => disk.clear()),
  put(v, k) {
    if (full === "commit" && k.startsWith("tab-")) {
      const transaction = {}, q = { transaction }
      queueMicrotask(() => {
        q.onsuccess?.()
        transaction.error = new DOMException("full", "QuotaExceededError")
        transaction.onabort?.()
      })
      return q
    }
    return request(() => {
      if (full && k.startsWith("tab-")) throw new DOMException("full", "QuotaExceededError")
      disk.set(k, v)
    })
  }
}
const indexedDB = { open: () => request(() => ({ transaction: () => ({ objectStore: () => store }) })) }
class BroadcastChannel { postMessage() {} close() {} }
const element = () => ({
  append() {}, replaceChildren(...rows) { this.rows = rows },
  classList: { toggle(key, value) { draws++; this[key] = value } },
  getContext: () => ({ drawImage() {}, fillRect() {}, fillText() {} }),
  toBlob: done => done(new Blob(["replacement"], { type: "image/webp" }))
})
const $ = id => { if (!elements.has(id)) elements.set(id, element()); return elements.get(id) }
const env = {
  document: { createElement: element, querySelector: $ }, location: { href: "file:///play.html" }, sessionStorage: {},
  indexedDB, BroadcastChannel, addEventListener() {}, setInterval(fn) { tick = fn }, setTimeout: queueMicrotask,
  createImageBitmap: async () => ({ width: 100, height: 100 }), Date: { now: () => time }
}
const run = Object.getPrototypeOf(async function() {}).constructor
const air = await new run(...Object.keys(env), source + "\nreturn air")(...Object.values(env))
assert.equal($("#cant").textContent, undefined)
const click = id => $(id).onclick()
const peer = (kind, have = 0) => air.onmessage({ data: { from: "another", kind, have, of: 3 } })

await test("correction reports the changed page and size", async () => {
  await click("#sample")
  await click("#carry")
  await click("#fix")
  assert.match($("#from").textContent, /^Page 1 changed and 2 stayed the same\. That’s \d+ KB to fetch\./)
})
await test("an older copy stays readable without claiming the correction", async () => {
  await click("#power")
  await click("#carry")
  assert.equal($("#pic").hidden, false)
  assert.equal($("#carry").textContent, "Fetch what changed")
  assert.match($("#from").textContent, /older.*2 of 3/)
})
await test("a full disk is distinct from an unavailable source", async () => {
  await click("#power")
  full = true
  try { await click("#carry") } finally { full = false }
  assert.match($("#from").textContent, /out of room/)
  full = "commit"
  try { await click("#carry") } finally { full = false }
  assert.match($("#from").textContent, /out of room/)
  await click("#carry")
  assert.equal($("#carry").textContent, "You have every page")
  await click("#power")
})
await test("the friend step tracks arrivals, departures and sleeping tabs", async () => {
  const step = $("#act4").classList
  assert.equal(step.here, true)
  await peer("here")
  assert.equal(step.done, true)
  const before = draws
  await peer("here", 2)
  assert.equal(draws, before)
  assert.equal($("#places").rows.length, 3)
  await peer("bye")
  assert.equal(step.here, true)
  await peer("here")
  time += 150001
  tick()
  assert.equal(step.here, true)
  assert.equal($("#places").rows.length, 2)
})

await test("only a new visit at least 24 hours after publication clears the stored comic", async t => {
  const network = t.mock.method(globalThis, "fetch", () => { throw Error("unexpected upload") })
  const visit = () => new run(...Object.keys(env), source)(...Object.values(env))
  const day = 86400000
  time = 0
  await click("#sample")
  await click("#carry")
  const by = disk.get("about by")
  assert.ok(by && disk.get("about who"))
  time = day - 1
  await visit()
  assert.equal(disk.get("about by"), by)
  assert.equal($("#carry").textContent, "You have every page")
  time = day
  tick()
  assert.equal(disk.get("about by"), by)
  await visit()
  assert.equal(disk.size, 0)
  assert.equal(network.mock.callCount(), 0)
})

for (const failed of [false, true]) {
  await test(failed ? "a failed deletion offers recovery without claiming success" : "blocked deletion waits for completion before reloading", async () => {
    let deleted, reloads = 0, removed = false
    const page = {
      ...env, location: { ...env.location, reload() { reloads++ } },
      navigator: { storage: { estimate: async () => ({ usage: 3 * 1048576 }) } },
      sessionStorage: { removeItem(key) { assert.equal(key, "ferry"); removed = true } },
      indexedDB: {
        open: () => request(() => ({ close() {}, transaction: () => ({ objectStore: () => store }) })),
        deleteDatabase(name) { assert.equal(name, "last-ferry-play"); return deleted = {} }
      }
    }
    await new run(...Object.keys(page), source)(...Object.values(page))
    assert.match($("#room").textContent, /This site is using about 3 MB/)
    const clearing = click("#clear")
    await Promise.resolve()
    deleted.onblocked()
    assert.match($("#deletion").textContent, /Close the other Play tabs/)
    assert.equal(reloads, 0)
    assert.equal(removed, false)
    if (failed) deleted.onerror()
    else deleted.onsuccess()
    await clearing
    assert.equal(removed, !failed)
    assert.equal(reloads, failed ? 0 : 1)
    if (failed) {
      assert.match($("#deletion").textContent, /couldn’t delete/)
      assert.equal($("#clear").disabled, false)
      await click("#clear")
      assert.equal(reloads, 1)
    }
  })
}
