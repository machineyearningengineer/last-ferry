// No browser storage or network doubles. The reader must work with neither.
import { test } from "node:test"
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"

const source = readFileSync(new URL("./stats.js", import.meta.url), "utf8")
const book = (index = 0) => ({ id: 0, title: "Northbound", pages: ["a", "b", "c"], index })

function setup(start = new Date(2026, 11, 31, 16)) {
  let now = 0, wall = +start, active = true, callback
  const window = new EventTarget(), document = new EventTarget()
  const requests = new Map(), links = []
  const ctx = {
    fillRect() {}, fillText(...args) { this.lines.push(args) }, lines: [],
    save() {}, beginPath() {}, clip() {}, rect() {}, restore() {}, arc() {}, stroke() {},
  }
  const element = tag => ({
    tag, children: [], dataset: {}, checked: false,
    append(...items) { this.children.push(...items) }, replaceChildren() { this.children = [] },
    setAttribute(name, val) { this[name] = val }, getContext: () => ctx,
    click() { if (this.tag === "a") links.push(this.href); else this.onclick() },
    focus() { document.activeElement = this },
    toBlob(f) { f(new Blob(["drawing"], {type:"image/png"})) },
  })
  document.hasFocus = () => active
  document.createElement = element
  const DateStub = class extends Date { static now() { return wall } }
  const URL = {
    createObjectURL(blob) { const key = "blob:" + requests.size; requests.set(key, blob); return key },
    revokeObjectURL(key) { requests.delete(key) },
  }
  const instance = Function("window","document","Date","performance","setInterval","clearInterval","URL",
    source + ";return new ReadingStats()")(window, document, DateStub,
    { now: () => now }, cb => { callback = cb; return 1 }, () => { callback = null }, URL)
  const root = element("main")
  const tree = el => [el, ...(el.children || []).flatMap(tree)]
  const all = () => tree(root)
  return {
    s: instance, all, root, requests, links, ctx,
    find: text => all().find(el => el.textContent === text),
    advance(ms, jump = ms) { now += ms; wall += jump; callback?.() },
    visible(v) { document.hidden = !v; document.dispatchEvent(new Event("visibilitychange")) },
    focus(v) { active = v; window.dispatchEvent(new Event(v ? "focus" : "blur")) },
    key() { window.dispatchEvent(new Event("keydown")) },
    counting() { return !!callback },
    view: () => instance.report("All time"),
  }
}

test("optional timer, rereading and private mode leave ordinary progress untouched", () => {
  const { s, root, find, advance, view, counting } = setup()
  const page = book()
  s.reading(page)
  advance(5000)
  assert.equal(view().ms, 0)
  assert.equal(counting(), false)
  s.reading(null)
  s.panel(root)
  assert.ok(find("No reading time recorded."))
  find("Count reading time").click()
  for (const i of [0, 0, 2, 1, 2]) {
    page.index = i
    s.reading(page)
    advance(5000)
  }
  s.reading(null)
  assert.deepEqual([view().ms, view().sessions, view().views, view().finishes], [25000, 1, 4, 2])
  s.panel(root)
  find("Pause for private reading").click()
  s.reading(page)
  advance(10000)
  assert.equal(view().ms, 25000)
  assert.deepEqual(page, book(2))
  assert.equal(counting(), false)
  s.dispose()
})

test("hidden tabs, focus loss, sleep and ten minutes of inactivity pause the clock", () => {
  const { s, advance, visible, focus, key, view, counting } = setup()
  s.enabled = true
  s.reading(book())
  for (let i = 0; i < 122; i++) advance(5000)
  assert.equal(view().ms, 600000)
  assert.equal(counting(), false)
  key()
  advance(5000)
  visible(false)
  key()
  advance(5000)
  visible(true)
  advance(5000)
  focus(false)
  advance(5000)
  focus(true)
  advance(3600000)
  assert.equal(view().ms, 610000)
  assert.equal(counting(), false)
  key()
  advance(5000)
  assert.equal(view().ms, 615000)
  s.dispose()
  key()
  advance(5000)
  assert.equal(view().ms, 0)
  assert.equal(counting(), false)
})

test("local midnight splits one sample and wall clock corrections never add elapsed time", () => {
  const { s, advance, view } = setup(new Date(2026, 11, 31, 23, 59, 58))
  s.enabled = true
  s.reading(book())
  advance(5000)
  assert.equal(view().hours[23], 2000)
  assert.equal(view().hours[0], 3000)
  assert.equal(s.report("This month").ms, 3000)
  assert.equal(s.report("This year").ms, 3000)
  advance(5000, 3605000)
  advance(5000, -3595000)
  assert.equal(view().ms, 15000)
  assert.equal(view().sessions, 1)
  s.dispose()
})

test("private review omits titles, image contents and exact times until explicit download", async () => {
  const { s, advance, root, all, find, links, requests, ctx } = setup()
  const long = "秘密🌙 العربية".repeat(140)
  s.enabled = true
  s.reading({ ...book(), title: long })
  advance(5000)
  s.reading(null)
  s.panel(root)
  const poster = all().find(e => e.className === "poster")
  assert.doesNotMatch(poster["aria-label"], /秘密|16:00|Northbound/)
  assert.doesNotMatch(JSON.stringify(ctx.lines), /秘密/)
  assert.equal(links.length, 0)
  find("Save text").click()
  assert.equal(await requests.get(links[0]).text(), poster["aria-label"])
  const option = all().find(e => e.type === "checkbox")
  option.checked = true
  option.onchange()
  assert.ok(poster["aria-label"].includes(long))
  assert.ok(ctx.lines.every(([label]) => label.length < 100))
  find("Save PNG").click()
  assert.equal(requests.get(links[1]).type, "image/png")
  s.panel(root)
  assert.equal(all().find(e => e.type === "checkbox").checked, false)
  s.dispose()
  assert.equal(requests.size, 0)
})

test("a title filter affects chart, review and removal, and clearing all leaves no history", () => {
  const { s, view, advance, root, all, find } = setup()
  s.enabled = true
  s.reading(book())
  advance(1000)
  s.reading({ ...book(), id: "other", title: "Next" })
  advance(2000)
  s.reading(null)
  s.panel(root)
  const title = all().filter(e => e.tag === "select")[1]
  title.selectedIndex = 1
  title.onchange()
  assert.ok(find("Northbound · Under 1 min"))
  assert.ok(!find("Next · Under 1 min"))
  find("Clear time for this title").click()
  assert.equal(view().ms, 3000)
  find("Confirm clear time for this title").click()
  assert.equal(view().ms, 2000)
  assert.equal(view().titles[0].title, "Next")
  find("Clear all reading time").click()
  find("Confirm clear all reading time").click()
  assert.equal(view().titles.length, 0)
  s.dispose()
})

test("estimates require both five views and one minute, and a replaced import loses its estimate", () => {
  const { s, view, advance } = setup()
  s.enabled = true
  const sample = { ...book(), id: "local", pages: Array(16).fill("image") }
  for (let index = 0; index < 5; index++) {
    s.reading({ ...sample, index })
    advance(10000)
    assert.equal(s.estimate("local"), null)
  }
  advance(10000)
  assert.equal(s.estimate("local"), "2 min")
  s.forget("local")
  advance(5000)
  assert.equal(view().ms, 0)
  assert.equal(s.estimate("local"), null)
  s.dispose()
})

test("focus moves between independent temporary windows without counting twice", () => {
  const left = setup(), right = setup()
  right.focus(false)
  for (const client of [left, right]) {
    client.s.enabled = true
    client.s.reading(book())
    client.advance(5000)
  }
  left.focus(false)
  right.focus(true)
  for (const client of [left, right]) client.advance(5000)
  assert.equal(left.view().ms, 5000)
  assert.equal(right.view().ms, 5000)
  left.s.dispose()
  right.s.dispose()
})

test("spreads count both visible pages, including the last page, and clamp a single trailing page", () => {
  const { s, advance, view } = setup()
  s.enabled = true
  s.reading(book(1), true)
  advance(5000)
  assert.deepEqual([view().views, view().finishes], [2, 1])
  s.reading(book(2), true)
  advance(5000)
  assert.deepEqual([view().views, view().finishes], [3, 2])
  s.dispose()
})

test("spring and autumn clock changes affect the hour label only", () => {
  const tz = process.env.TZ
  process.env.TZ = "Europe/London"
  try {
    for (const [time, first, second] of [["2026-03-29T00:59:58Z", 0, 2], ["2026-10-25T00:59:58Z", 1, 1]]) {
      const { s, advance, view } = setup(new Date(time))
      s.enabled = true
      s.reading(book())
      advance(5000)
      assert.equal(view().ms, 5000)
      assert.equal(view().hours[first], first === second ? 5000 : 2000)
      if (first !== second) assert.equal(view().hours[second], 3000)
      s.dispose()
    }
  } finally {
    if (tz === undefined) delete process.env.TZ
    else process.env.TZ = tz
  }
})
