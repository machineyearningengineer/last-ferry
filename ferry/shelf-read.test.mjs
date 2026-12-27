// Exercise the reader with controlled requests and visibility, without a server.
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { runInNewContext } from "node:vm"
import { setImmediate as tick } from "node:timers/promises"

const source = readFileSync(new URL("../engine/src/web/shelf.js", import.meta.url), "utf8")
const a = { release: "a" }, b = { release: "b" }
const nodes = new Map()
class Element {
  children = []
  style = { removeProperty() {} }
  isConnected = true
  classList = new Set()
  constructor() { this.classList.contains = this.classList.has }
  append(child) { this.children.push(child) }
  replaceChildren(...children) { this.children = children }
  scrollIntoView() {}
}
class Observer {
  constructor(fn) { this.fn = fn }
  observe(target) { this.fn([{ target, isIntersecting: true }], this) }
  unobserve() {}
}
let request, broken
const reader = runInNewContext(source.slice(source.indexOf("const $"), source.indexOf("/** Shows whatever")) + `
  groups = new Map([[a.release, [a]], [b.release, [b]]])
  ;({ open, read, places, $ })`, {
  a, b, URL, location: { href: "https://example.invalid/" }, IntersectionObserver: Observer,
  document: { createElement: () => new Element(), querySelector(s) { if (!nodes.has(s)) nodes.set(s, new Element()); return nodes.get(s) } },
  get: url => request(url), sha: async raw => raw, signed: async () => ({ files: [{}] }),
  sound: () => true, opens: () => true, page: async () => { if (broken) throw Error("offline"); return [new Blob()] },
  Image: class { async decode() { URL.revokeObjectURL(this.src) } }
})
request = async () => { throw Error("cover offline") }
await assert.rejects(reader.open(a), /cover offline/)
let reject
request = url => url.endsWith("/a") ? new Promise((_, fail) => { reject = fail }) : "b"
const old = reader.read(a)
broken = true
await reader.read(b)
await tick()
const pages = reader.$("#pages")
assert.match(pages.children[0].textContent, /offline/)
assert.equal(reader.places.b, undefined)
reject(Error("late error"))
await old
assert.match(pages.children[0].textContent, /offline/)
broken = false
await reader.read(b)
await tick()
assert.equal(reader.places.b.done, true)
console.log("ok   A failed cover retries, late failures stay on their screen and only visible decoded pages count")
