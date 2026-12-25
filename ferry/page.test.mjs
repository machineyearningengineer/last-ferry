// What people see, opened in a real Chrome: the shelf `ferry share` serves, a series, a chapter, and the demo on the website. No packages. node ferry/page.test.mjs
import { spawn, spawnSync } from "node:child_process"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"

const CHROME = [process.env.CHROME, "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/usr/bin/google-chrome", "/usr/bin/chromium"].find(p => p && existsSync(p))
if (!CHROME) { console.log(process.env.CI ? "FAIL there's no Chrome here" : "skipped: there's no Chrome here"); process.exit(process.env.CI ? 1 : 0) }
const FERRY = process.env.FERRY ?? new URL("../target/release/ferry", import.meta.url).pathname, tmp = mkdtempSync(tmpdir() + "/ferry-page-"), dir = `${tmp}/shelf`, data = `${tmp}/data`
let bad = 0, server, chrome; const T = (name, ok) => { bad += ok !== true; console.log(`${ok === true ? "ok  " : "FAIL"} ${name}${ok === true ? "" : ` (${ok})`}`) }
process.on("exit", () => { server?.kill(); chrome?.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const wait = ms => new Promise(ok => setTimeout(ok, ms)); chrome = spawn(CHROME, ["--headless", "--use-mock-keychain", "--no-sandbox", "--disable-gpu", "--no-first-run", `--user-data-dir=${tmp}/chrome`, "--window-size=1200,900", "--remote-debugging-port=0", "about:blank"], { stdio: "ignore" })
const port = async () => { for (let i = 0; i < 200; i++) { try { return readFileSync(`${tmp}/chrome/DevToolsActivePort`, "utf8").split("\n")[0] } catch { await wait(100) } } throw Error("Chrome didn't start") }, door = await port()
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
for (let i = 0; i < 100 && !/http:\/\/localhost:\d+/.test(said); i++) await wait(100)
const at = /http:\/\/localhost:\d+/.exec(said)?.[0]; if (!at) { console.log("FAIL it never started sharing", said); process.exit(1) }

const works = JSON.parse(spawnSync(FERRY, ["shelf", dir, "--data", data, "--json"], { encoding: "utf8" }).stdout).works, two = works.find(w => w.series === "Night Garden" && w.number === "2")
T("the shelf shows one cover for each series, and both are drawn", (await visit(`${at}/`, `document.title === "Quay" && ${drawn(2)}`)).first)
const tab = await visit(`${at}/#Night%20Garden`, `${drawn(1)} && document.querySelectorAll("li").length === 2`); T("a series lists its chapters", tab.first)
await tab.run(`document.querySelector(".go").click()`); T("its one amber button opens the first chapter, with every page drawn", await tab.until(`${drawn(3, "#pages")} && document.querySelector("output").textContent === "1 of 3"`))
await tab.run(`document.querySelector("#after").scrollIntoView()`); T("scrolling moves where you are", await tab.until(`document.querySelector("output").textContent === "3 of 3"`))
await tab.run(`document.querySelector("#after .go").click()`); T("the next chapter is one press away", await tab.until(`document.title === "Chapter 2" && ${drawn(4, "#pages")}`))
await tab.run(`document.querySelector("#back").click()`); T("and what you read is remembered", await tab.until(`document.querySelectorAll("li.done").length === 1 && document.querySelector("#top p").textContent === "1 of 2 read"`))
// Your place is the owner's, not the browser's: the program knows it, and a page read somewhere else shows here.
const cli = (...a) => JSON.parse(spawnSync(FERRY, [...a, dir, "--data", data, "--json"], { encoding: "utf8" }).stdout), one = works.find(w => w.series === "Night Garden" && w.number === "1"), at_ = w => cli("shelf").works.find(x => x.release === w.release)
{ let now; for (let i = 0; i < 50 && !(now = at_(one)).done; i++) await wait(100); T("the program knows what the browser read", now.done === true || JSON.stringify(now)); cli("read", two.release, "--page", "3")
  const again = await visit(`${at}/`, `document.querySelector("#now small")?.textContent.endsWith("page 3 of 4")`); T("and the browser carries on from where another device got to", again.first)
  await again.run(`localStorage.setItem("ferry-places", JSON.stringify({ "${works.find(w => w.series !== "Night Garden").release}": { at: 2, of: 3, done: false, when: Date.now() + 5000 } })); location.reload()`); T("what a browser kept by itself is handed over once", await again.until(`localStorage.getItem("ferry-places") === null && document.querySelector("#now small")?.textContent.endsWith("page 2 of 3")`)); again.close() }
T("a chapter has its own address", (await visit(`${at}/#/${two.release}`, drawn(4, "#pages"))).first)
T("an address that leads nowhere is the shelf", (await visit(`${at}/#nowhere`, `document.title === "Quay"`)).first)
const demo = new URL("../site/dist/play.html", import.meta.url); if (existsSync(demo)) { const tab = await visit(demo.href, `!!document.querySelector("#sample").onclick`); await tab.run(`document.querySelector("#sample").click()`); await tab.until(`!document.querySelector("#keep").disabled`); T("the demo on the website shows its first page", await tab.until(`/^1 of \\d+$/.test(document.querySelector("#count").textContent) && document.querySelector("#pic").naturalWidth > 0 && !document.querySelector("#pic").hidden`)) }
console.log(bad ? `${bad} FAILED` : "all good"); process.exit(bad ? 1 : 0)
