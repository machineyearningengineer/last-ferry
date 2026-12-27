// What people see, opened in a real Chrome: the shelf `ferry share` serves, a series, a chapter, and the demo on the website. No packages. node ferry/page.test.mjs
import { fileURLToPath } from "node:url"
import { spawn, spawnSync } from "node:child_process"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import { tmpdir } from "node:os"
import { crc32, deflateSync } from "node:zlib"
import { newKey, pack } from "../prototype/pack.mjs"
import { zip } from "../prototype/onefile.mjs"
import { own } from "./invited.mjs"

const CHROME = [process.env.CHROME, "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/usr/bin/google-chrome", "/usr/bin/chromium"].find(p => p && existsSync(p))
if (!CHROME) { console.log(process.env.CI ? "FAIL there's no Chrome here" : "skipped: there's no Chrome here"); process.exit(process.env.CI ? 1 : 0) }
const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url)), tmp = mkdtempSync(tmpdir() + "/ferry-page-"), dir = `${tmp}/shelf`, data = `${tmp}/data`
let bad = 0, server, chrome; const T = (name, ok) => { bad += ok !== true; console.log(`${ok === true ? "ok  " : "FAIL"} ${name}${ok === true ? "" : ` (${ok})`}`) }
process.on("exit", () => { server?.kill(); chrome?.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const wait = ms => new Promise(ok => setTimeout(ok, ms))
// A runner can lose a browser during startup. Retry only before any page
// test runs, with a fresh profile so a stale port can never satisfy the retry.
async function launch() {
  for (let attempt = 1; attempt <= 2; attempt++) {
    const profile = `${tmp}/chrome-${attempt}`
    chrome = spawn(CHROME, ["--headless", "--use-mock-keychain", "--no-sandbox", "--disable-gpu", "--no-first-run", `--user-data-dir=${profile}`, "--window-size=1200,900", "--remote-debugging-port=0", "about:blank"], { stdio: ["ignore", "ignore", "pipe"] })
    let diagnostic = "", failure
    chrome.stderr.on("data", data => { diagnostic = (diagnostic + data).slice(-1500) })
    chrome.once("error", error => { failure = error })
    const end = Date.now() + 30000
    while (!failure && chrome.exitCode === null && chrome.signalCode === null && Date.now() < end) {
      let port
      try { port = readFileSync(`${profile}/DevToolsActivePort`, "utf8").split("\n")[0] }
      catch (error) { if (error.code !== "ENOENT") throw error }
      if (/^[1-9][0-9]{0,4}$/.test(port) && Number(port) <= 65535) return port
      await wait(100)
    }
    const why = failure?.message ?? chrome.signalCode ?? (chrome.exitCode === null ? "timeout" : `exit ${chrome.exitCode}`)
    if (!failure && chrome.exitCode === null && chrome.signalCode === null) {
      const stopped = new Promise(resolve => chrome.once("exit", resolve))
      chrome.kill("SIGKILL")
      await stopped
    }
    console.error(`Chrome launch ${attempt} failed (${why}). ${diagnostic}`)
  }
  throw Error("Chrome did not start after two attempts")
}
const door = await launch()
/** Opens an address, and answers with what `look` says once it's true, or with the last thing it said. */
async function visit(url, look) {
  const tab = await (await fetch(`http://127.0.0.1:${door}/json/new?${encodeURIComponent(url)}`, { method: "PUT" })).json(), line = new WebSocket(tab.webSocketDebuggerUrl); await new Promise((ok, no) => { line.onopen = ok; line.onerror = no })
  let n = 0; const run = expression => new Promise(ok => { const id = ++n, hear = e => { const m = JSON.parse(e.data); if (m.id === id) { line.removeEventListener("message", hear); ok(m.result?.result?.value) } }; line.addEventListener("message", hear); line.send(JSON.stringify({ id, method: "Runtime.evaluate", params: { expression, awaitPromise: true } })) })
  const until = async look => { let said; for (let i = 0; i < 150; i++) { said = await run(`(() => { try { return ${look} } catch { return false } })()`); if (said === true) return true; await wait(100) } return `${said}, and it says: ${await run("document.body.innerText.slice(0, 400)")}` }
  return { until, run, first: await until(look), close: () => line.close() }
}
const drawn = (n, where = "#all") => `document.querySelectorAll("${where} .in img").length === ${n}`

const page = readFileSync(new URL("./page.jpg", import.meta.url)), book = n => zip(Array.from({ length: n }, (_, i) => [`${i + 1}.jpg`, page]))
for (const [name, chapters] of [["Night Garden", 2], ["Paper Fox", 1]]) { mkdirSync(`${dir}/${name}`, { recursive: true }); for (let c = 1; c <= chapters; c++) writeFileSync(`${dir}/${name}/Chapter ${c}.cbz`, book(2 + c)) }
server = spawn(FERRY, ["share", dir, "--data", data, "--port", "0", "--name", "Quay"]); let said = ""; server.stdout.on("data", b => said += b); server.stderr.on("data", b => said += b)
for (let i = 0; i < 600 && !own(said); i++) await wait(100)
const at = own(said); if (!at) { console.log("FAIL it never started sharing", said); process.exit(1) }

const works = JSON.parse(spawnSync(FERRY, ["shelf", dir, "--data", data, "--json"], { encoding: "utf8" }).stdout).works, two = works.find(w => w.series === "Night Garden" && w.number === "2")
T("the shelf shows one cover for each series, and both are drawn", (await visit(`${at}/`, `document.title === "Quay" && ${drawn(2)}`)).first)
const tab = await visit(`${at}/#Night%20Garden`, `${drawn(1)} && document.querySelectorAll("li").length === 2`); T("a series lists its chapters", tab.first)
await tab.run(`document.querySelector(".go").click()`); T("its one amber button opens the first chapter, with every page drawn", await tab.until(`${drawn(3, "#pages")} && document.querySelector("output").textContent === "1 of 3"`))
await tab.run(`document.querySelector("#after").scrollIntoView()`); T("scrolling moves where you are", await tab.until(`document.querySelector("output").textContent === "3 of 3"`))
await tab.run(`document.querySelector("#after .go").click()`); T("the next chapter is one press away", await tab.until(`document.title === "Chapter 2" && document.querySelector("#bar output").textContent === "1 of 4" && ${drawn(4, "#pages")}`))
await tab.run(`document.querySelector("#back").click()`); T("and what you read is remembered", await tab.until(`document.querySelectorAll("li.done").length === 1 && document.querySelector("#top p").textContent === "1 of 2 read"`))
// Your place is the owner's, not the browser's: the program knows it, and a page read somewhere else shows here.
const cli = (...a) => JSON.parse(spawnSync(FERRY, [...a, dir, "--data", data, "--json"], { encoding: "utf8" }).stdout), one = works.find(w => w.series === "Night Garden" && w.number === "1")
{ // The browser sends these positions in separate requests. Let both land before the other device reads.
  const saved = () => {
    const rows = cli("shelf").works
    return rows.find(w => w.release === one.release)?.done && rows.find(w => w.release === two.release)?.page === 1
  }
  for (let i = 0; i < 50 && !saved(); i++) await wait(100)
  T("the program knows what the browser read", saved())
  cli("read", two.release, "--page", "3")
  const again = await visit(`${at}/`, `document.querySelector("#now small")?.textContent.endsWith("page 3 of 4")`); T("and the browser carries on from where another device got to", again.first)
  await again.run(`localStorage.setItem("ferry-places", JSON.stringify({ "${works.find(w => w.series !== "Night Garden").release}": { at: 2, of: 3, done: false, when: Date.now() + 5000 } })); location.reload()`); T("what a browser kept by itself is handed over once", await again.until(`localStorage.getItem("ferry-places") === null && document.querySelector("#now small")?.textContent.endsWith("page 2 of 3")`))
  // The ferry stops while the shelf is open, and comes back at the same address.
  const look = `document.dispatchEvent(new Event("visibilitychange")), fetch("places").catch(() => 0).then(() => new Promise(ok => setTimeout(ok, 300)))`, stopped = new Promise(ok => server.once("exit", ok)); server.kill(); await stopped; await again.run(look)
  T("a ferry that stops leaves your place on the screen", await again.until(`document.querySelector("#now small")?.textContent.endsWith("page 2 of 3")`))
  server = spawn(FERRY, ["share", dir, "--data", data, "--port", new URL(at).port, "--name", "Quay"], { stdio: "ignore" }); for (let i = 0; i < 100 && !await fetch(`${at}/who`).then(r => r.ok, () => false); i++) await wait(100)
  cli("read", two.release, "--page", "2"); await again.run(look); T("and once it's back, so is what you read on another device", await again.until(`document.querySelector("#now small")?.textContent.endsWith("page 2 of 4")`))
  await again.run(`globalThis.real = fetch; globalThis.asked = 0; globalThis.fetch = (...a) => String(a[0]).endsWith("/places") ? (asked++, Promise.resolve(new Response("", { status: asked === 1 ? 503 : 404 }))) : real(...a)`)
  const ask = `document.dispatchEvent(new Event("visibilitychange")), new Promise(ok => setTimeout(ok, 300))`; await again.run(ask); T("a ferry that's full leaves it there too", await again.until(`asked === 1 && document.querySelector("#now small")?.textContent.endsWith("page 2 of 4")`))
  await again.run(ask); await again.run(ask); T("one that says your place isn't its to keep isn't asked again", await again.until(`asked === 2`)); again.close() }
T("a chapter has its own address", (await visit(`${at}/#/${two.release}`, drawn(4, "#pages"))).first)
{
  const link = cli("read", two.release, "--place", "3").fragment
  cli("read", two.release, "--page", "1")
  const chapter = await visit(`${at}/${link}`, `${drawn(4, "#pages")} && document.querySelector("output").textContent === "3 of 4"`)
  T("a comic place opens the exact picture instead of the current one", chapter.first)
  await chapter.run(`document.querySelector("#back").click()`); T("back from a place returns to the series", await chapter.until(`document.querySelectorAll("li").length === 2`)); chapter.close()
  T("an absent picture never starts another page", (await visit(`${at}/#/${two.release}/5`, `document.querySelector("#pages").textContent.includes("doesn’t point to a picture") && !document.querySelector("#pages img")`)).first)
}
T("an address that leads nowhere is the shelf", (await visit(`${at}/#nowhere`, `document.title === "Quay"`)).first)
// The tag that puts a comic on any website. Page 1 is 10 wide, page 2 is 20 and page 3 is 30, so the picture itself says which one it is.
{ const part = (name, b) => { const n = Buffer.alloc(4), sum = Buffer.alloc(4), it = Buffer.concat([Buffer.from(name), b]); n.writeUInt32BE(b.length); sum.writeUInt32BE(crc32(it)); return Buffer.concat([n, it, sum]) }
  const png = wide => { const size = Buffer.alloc(13); size.writeUInt32BE(wide); size.writeUInt32BE(1, 4); size[8] = 8; return Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"), part("IHDR", size), part("IDAT", deflateSync(Buffer.alloc(wide + 1))), part("IEND", Buffer.alloc(0))]) }
  const held = new Map, wrong = new Set, asked = [], dock = createServer(async (q, r) => { const path = q.url.split("?")[0]; if (path === "/") return r.setHeader("content-type", "text/html").end(`<!doctype html><script type="module" src="/ferry.js"></script>`)
    asked.push(path); if (held.has(path)) await held.get(path).open; const code = /^\/(ferry|keys|mldsa)\.js$/.test(path); try { const b = readFileSync(code ? new URL(`../prototype${path}`, import.meta.url) : tmp + path); r.setHeader("content-type", code ? "text/javascript" : "image/png").end(wrong.delete(path) ? Buffer.alloc(b.length) : b) } catch { r.writeHead(404).end() } })
  await new Promise(ok => dock.listen(0, "127.0.0.1", ok)); const home = `http://127.0.0.1:${dock.address().port}`
  /** Opens a comic of three pages in the tag. `slow` pages wait until they're let go, `lost` ones arrive wrong once, and `broken` ones aren't pictures. */
  const comic = async (name, { slow = [], lost = [], broken = [] } = {}) => { const key = newKey(), docks = [`${home}/${name}`], pages = [1, 2, 3].map(n => ({ bytes: broken.includes(n) ? Buffer.from(`${name} ${n}`) : Buffer.concat([png(n * 10), Buffer.from(name)]), type: "image/png", alt: `words ${n}` })); pack(`${tmp}/${name}`, key, { title: "Dusk", number: 1, pages, docks })
    const files = JSON.parse(JSON.parse(readFileSync(`${tmp}/${name}/f/${JSON.parse(JSON.parse(readFileSync(`${tmp}/${name}/by/${key.id}.json`)).body).list}`)).body).files.map(f => `/${name}/f/${f.print}`); for (const n of slow) { const gate = Promise.withResolvers(); held.set(files[n - 1], { open: gate.promise, go: gate.resolve }) } for (const n of lost) wrong.add(files[n - 1])
    const tab = await visit(`${home}/`, `!!customElements.get("ferry-reader")`); await tab.run(`globalThis.told = []; globalThis.it = document.createElement("ferry-reader"); it.setAttribute("from", "${key.id}"); it.setAttribute("at", "${docks[0]}"); it.addEventListener("page", e => told.push(e.detail.page)); document.body.append(it)`)
    const says = `(() => { const pic = it.shadowRoot.querySelector("img"); return [pic.naturalWidth / 10, pic.alt, it.shadowRoot.querySelector("p").textContent.split(", from")[0], told.join()].join(" | ") })()`, is = async want => { const ok = await tab.until(`${says} === ${JSON.stringify(want)} ? true : ${says}`); return ok === true || `${ok.split(", and it says")[0]}` }
    /** Presses Next, and waits until it has said something new. */
    const press = async () => { await tab.run(`it.shadowRoot.querySelector("p").textContent = ""; it.shadowRoot.querySelector("button").click()`); await tab.until(`it.shadowRoot.querySelector("p").textContent !== ""`) }
    return { is, press, next: () => tab.run(`it.shadowRoot.querySelector("button").click()`), go: n => held.get(files[n - 1]).go(), asked: async n => { for (let i = 0; i < 100 && !asked.includes(files[n - 1]); i++) await wait(50); if (!asked.includes(files[n - 1])) throw Error(`No request for page ${n}`) }, close: tab.close } }
  const on = (n, told) => `${n} | words ${n} | Dusk, page ${n} of 3 | ${told}`, lost = "No copy can be reached"
  { const c = await comic("late", { slow: [2] }); T("a comic in a web page opens on its first page", await c.is(on(1, "1"))); await c.next(); await c.asked(2); await c.next(); T("two presses skip a slow page", await c.is(on(3, "1,3"))); c.go(2); await wait(500); T("and when it turns up late, page 3 stays, picture, words and number", await c.is(on(3, "1,3"))); c.close() }
  { const c = await comic("swap", { slow: [2, 3] }); await c.is(on(1, "1")); await c.next(); await c.asked(2); await c.next(); await c.asked(3); c.go(2); await wait(500); T("a page you've gone past never shows", await c.is(on(1, "1"))); c.go(3); T("and the one you asked for does", await c.is(on(3, "1,3"))); c.close() }
  { const c = await comic("junk", { slow: [2], broken: [2] }); await c.is(on(1, "1")); await c.next(); await c.asked(2); await c.next(); await c.is(on(3, "1,3")); c.go(2); await wait(500); T("a late page that isn't a picture says nothing over a good one", await c.is(on(3, "1,3"))); c.close() }
  { const c = await comic("lost", { lost: [2] }); await c.is(on(1, "1")); await c.next(); T("a page that can't be had leaves the last one up", await c.is(`1 | words 1 | ${lost} | 1`)); await c.next(); T("and the next press asks for it again", await c.is(on(2, "1,2"))); c.close() }
  { const c = await comic("gone", { slow: [2], lost: [2] }); await c.is(on(1, "1")); await c.next(); await c.asked(2); await c.next(); await c.is(on(3, "1,3")); c.go(2); await wait(500); T("a late page that can't be had says nothing over a good one either", await c.is(on(3, "1,3"))); c.close() }
  const stuck = "1 | words 1 | The source image cannot be decoded. | 1"
  { const c = await comic("one", { broken: [2] }); await c.is(on(1, "1")); await c.press(); await c.press(); T("a page that never works is asked for twice", await c.is(stuck)); await c.press(); T("then the next press goes on, and it never counts as a page you saw", await c.is(on(3, "1,3"))); c.close() }
  { const c = await comic("both", { broken: [2, 3] }); await c.is(on(1, "1")); for (let i = 0; i < 4; i++) await c.press(); T("two in a row are asked for twice each", await c.is(stuck)); await c.press(); T("and you still get past both", await c.is(on(1, "1,1"))); c.close() }
  { const c = await comic("first", { lost: [1] }); await c.is(`0 |  | ${lost} | `); await c.next(); T("the first page can be asked for again too", await c.is(on(1, "1"))); c.close() }
  dock.close(); dock.closeAllConnections() }
const demo = new URL("../site/dist/play.html", import.meta.url); if (existsSync(demo)) { const tab = await visit(demo.href, `!!document.querySelector("#sample").onclick`); await tab.run(`document.querySelector("#sample").click()`); T("the demo on the website shows its first page", await tab.until(`/^1 of \\d+$/.test(document.querySelector("#count").textContent) && document.querySelector("#pic").naturalWidth > 0 && !document.querySelector("#pic").hidden`)) }
console.log(bad ? `${bad} FAILED` : "all good"); process.exit(bad ? 1 : 0)
