// Local fixtures for the site examples. No browser storage, network or wall-clock waits.
import { readFileSync } from "node:fs"
import { test } from "node:test"
import assert from "node:assert/strict"
import { fleet } from "../prototype/fleet.mjs"

const read = path => readFileSync(new URL(path, import.meta.url), "utf8")
const noop = () => {}
function fixture() {
  const nodes = new Map
  const $ = key => { if (!nodes.has(key)) nodes.set(key, element()); return nodes.get(key) }
  function element() {
    const classes = new Set
    return {
      classList: { add: k => classes.add(k), remove: k => classes.delete(k), contains: k => classes.has(k),
        toggle: (k, on) => on ? classes.add(k) : classes.delete(k) },
      style: { setProperty(k, v) { this[k] = v } }, children: [], dataset: {},
      getContext() { return { drawImage: art => this.art = art } },
      getBoundingClientRect: () => ({ x: 0, y: 0, width: 800, height: 600, left: 0, top: 0, right: 800, bottom: 100 }),
      addEventListener(k, fn) { this[k] = fn }, append(...items) { this.firstChild = items[0] },
      replaceChildren(...items) { this.children = items }, focus: noop, prepend: noop, querySelector: $, querySelectorAll: () => []
    }
  }
  const document = { ...element(), body: element(), documentElement: element(), createElement: element, fonts: { ready: Promise.resolve() } }
  const env = { document, localStorage: { setItem: noop }, location: { search: "" }, matchMedia: () => ({ matches: false }), devicePixelRatio: 1 }
  const run = (code, extra) => { const args = { ...env, ...extra }; return Function(...Object.keys(args), code)(...Object.values(args)) }
  return { $, element, run }
}

test("an offline publisher leaves the fleet stuck even on turn zero", () => {
  const { $, run } = fixture()
  $("[name=mode]:checked").value = "parts"
  $("[name=lang]:checked").value = "en"
  run(read("how/page2.js"), { fleet, WORDS: { en: {} }, draw: noop, setInterval: noop })
  assert.match($("#fleetsay").textContent, /Press Play/)
  $("#pubon").checked = false
  $("#play").onclick()
  assert.match($("#fleetsay").textContent, /Stuck at turn 0/)
})

test("restoring the sea resumes a playing scene and respects a manual pause", () => {
  const { $, run } = fixture(), frames = new Map, canvas = $("canvas")
  let next = 0
  canvas.getContext = () => new Proxy({}, { get: () => noop })
  const FOG = { build: () => Object.assign(() => 0, { on: noop }) }
  class ResizeObserver { observe() {} }
  class IntersectionObserver { constructor(fn) { this.observe = () => fn([{ isIntersecting: true }]) } }
  run(read("launch/afloat.js") + "\n" + read("launch/night.js"), {
    FOG, ResizeObserver, IntersectionObserver, localStorage: {}, performance: { now: () => 1 },
    requestAnimationFrame(fn) { frames.set(++next, fn); return next }, cancelAnimationFrame: id => frames.delete(id)
  })
  const step = () => { for (const [id, fn] of [...frames]) { frames.delete(id); fn(5) } }
  const restore = () => { canvas.webglcontextlost({ preventDefault: noop }); step(); canvas.webglcontextrestored(); step() }
  restore()
  assert.equal(frames.size, 1)
  $("#hold").onclick()
  restore()
  assert.equal(frames.size, 0)
  assert.equal($("#hold").title, "Play the sea")
})

async function shelf(count, damaged) {
  const { $, element, run } = fixture()
  const samples = () => Array.from({ length: 12 }, () => ({ art: element() }))
  run(read("first/first.js"), {
    matchMedia: q => ({ matches: q.includes("reduced-motion") }), requestAnimationFrame: noop, addEventListener: noop,
    innerWidth: 800, innerHeight: 600, window: {}, scrollTo: noop, getComputedStyle: () => ({}), setTimeout: queueMicrotask,
    SEA: { hoist: noop, sail: () => ({ y: 0 }) }, SOUND: { ready: noop, note: noop, end: noop },
    SHARING: { stop: noop, show: noop }, COVERS: { ours: samples },
    FOLDER: { works: () => Array(count), covers: (found, limit, show) => {
      for (let i = damaged; i < Math.min(found.length, limit); i++) show({ art: element(), at: i })
    } }
  })
  await new Promise(setImmediate)
  await $("#folder").onchange({ target: {} })
  await $("#open").onclick()
  return $
}
test("arrival and shelf distinguish the display cap from unreadable covers", async () => {
  const $ = await shelf(61, 0)
  assert.equal($("#grid").children.length, 60)
  assert.equal($("#count").textContent, "60")
  for (const id of ["#who", "#sum"]) assert.match($(id).textContent, /61 found/)
  const mixed = await shelf(61, 1)
  for (const id of ["#who", "#sum"]) assert.match(mixed(id).textContent, /61 found.*1 cover couldn’t be read/)
})
test("an empty personal shelf stays empty on an everyday start", async () => {
  const $ = await shelf(1, 1)
  await $("#daily").onclick()
  assert.equal($("#grid").children.length, 0)
  assert.match($("#sum").textContent, /1 cover couldn’t be read/)
})

async function glance() {
  const { $, element, run } = fixture()
  let clock = 0
  const timers = []
  const setTimeout = (fn, ms) => timers.push({ time: clock + ms, fn })
  async function advance(ms) {
    const end = clock + ms
    while (timers.sort((a, b) => a.time - b.time)[0]?.time <= end) {
      const { time, fn } = timers.shift()
      clock = time; fn()
      await new Promise(setImmediate)
    }
    clock = end
  }
  const buttons = ["tide", "second"].map((name, i) => {
    const cover = $("#" + name), button = element(), label = element()
    cover.id = name
    if (i) cover.classList.add("held")
    label.textContent = i ? "Paused, 26 of 40 pages" : "0 of 40 pages"
    button.ariaLabel = i ? "Resume B" : "Pause A"
    button.closest = () => ({ querySelector: s => ({ ".cover": cover, small: label, ".hush": button })[s] })
    cover.parentElement = button.closest()
    return button
  })
  $(".glance").querySelectorAll = key => key === ".hush" ? buttons : []
  $("#torn").parentElement = element()
  $("#stops").querySelectorAll = () => Array.from({ length: 8 }, element)
  $("#ended").querySelectorAll = () => [element(), element()]
  $("#leaf").children = [element(), element()]
  const covers = Array.from({ length: 12 }, (_, i) => ({ name: String(i), art: i }))
  await run(read("look/glance.js") + "\nreturn GLANCE", {
    COVERS: { ours: () => covers }, ICONS: {}, LOOK: { words: {} },
    THEMES: [{ dark: {}, light: {}, corner: {} }], setTimeout
  })
  return { $, buttons, advance, label: name => $("#" + name).parentElement.querySelector("small").textContent }
}

test("jumping to another spread cancels a turn in progress", async () => {
  const { $, advance } = await glance()
  await advance(3500)
  assert.ok($("#leaf").classList.contains("turning"))
  $("#jump").oninput({ target: { value: "30" } })
  await advance(1500)
  assert.equal($("#jump").value, 30)
  assert.equal($("#left").art, 30 % 12)
  assert.equal($("#right").art, 31 % 12)
  assert.ok(!$("#leaf").classList.contains("turning"))
})
test("No movement cancels delayed updates", async () => {
  const { $, label, advance } = await glance()
  await advance(1000)
  const text = label("tide")
  $("#still").checked = true
  $("#still").onchange()
  await advance(5000)
  assert.equal($("#jump").value, 14)
  assert.equal(label("tide"), text)
  assert.equal($("#torn").classList.contains("whole"), false)
  $("#still").checked = false
  $("#still").onchange()
  await advance(5100)
  assert.equal($("#jump").value, 16)
  assert.notEqual(label("tide"), text)
})
test("the second arrival resumes from 26 independently", async () => {
  const { buttons, label, advance } = await glance()
  buttons[0].onclick()
  buttons[1].onclick()
  assert.equal(label("second"), "26 of 40 pages")
  await advance(1700)
  assert.match(label("second"), /3\d of 40 pages/)
  assert.equal(label("tide"), "Paused, 0 of 40 pages")
})
