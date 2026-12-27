// A long shelf, checked from outside: it's sent in parts, a small change stays small, and other programs can read it. node ferry/parts.test.mjs
import { fileURLToPath } from "node:url"
import { spawn } from "node:child_process"
import { randomBytes } from "node:crypto"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import { tmpdir } from "node:os"
import { share as shelf, visit } from "../prototype/library.mjs"
import { newKey, seal, sha } from "../prototype/pack.mjs"
import { link as invited, near, keyOf } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-parts-"), up = []
let bad = 0
process.on("exit", () => { for (const p of up) p.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const picture = n => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), Buffer.from(String(n)), randomBytes(16)])
const run = (...a) => new Promise(ok => { const p = spawn(FERRY, a); let said = ""; for (const s of [p.stdout, p.stderr]) s.on("data", d => said += d); p.on("close", code => ok({ code, said })) })
const start = dir => new Promise(ok => { const p = spawn(FERRY, ["share", dir, "--port", "0", "--data", dir + "-data"]); up.push(p); invited(FERRY, p, dir, dir + "-data").then(link => ok({ link, off: () => new Promise(done => { p.on("exit", done); p.kill("SIGKILL") }) })) })
// A plain file server that counts, so what's asked for can be seen.
const dock = async dir => { const asked = [], s = createServer((q, a) => { try { const b = readFileSync(dir + q.url); asked.push([q.url, b.length]); a.setHeader("content-length", b.length); a.end(b) } catch { asked.push([q.url, 0]); a.writeHead(404, { "content-length": 0 }).end() } }); await new Promise(ok => s.listen(0, "127.0.0.1", ok)); s.unref(); return { asked, at: `127.0.0.1:${s.address().port}` } }

await Promise.all([
  (async () => { // Ferry's own long shelf, read by the first test programs.
    const dir = `${tmp}/ann`, add = n => { const at = `${dir}/Series ${n % 40}/Chapter ${n}`; mkdirSync(at, { recursive: true }); writeFileSync(`${at}/1.png`, picture(n)) }
    for (let n = 0; n < 1500; n++) add(n)
    let ann = await start(dir); const read = () => { return visit(near(ann.link), keyOf(ann.link)) }, one = await read()
    T("another program reads a long shelf in parts", one.items.length === 1500 && one.raw.length < 9000, `the signed list is ${one.raw.length} bytes`)
    T("in the order it's kept", one.items.every((x, i) => i === 0 || x.series !== one.items[i - 1].series || +x.title.split(" ")[1] > +one.items[i - 1].title.split(" ")[1]))
    const parts = JSON.parse(JSON.parse(new TextDecoder().decode(one.raw)).body).parts; await ann.off(); add(7777); ann = await start(dir); const two = await read(), next = JSON.parse(JSON.parse(new TextDecoder().decode(two.raw)).body).parts
    const fresh = next.filter(p => !parts.includes(p)), origin = near(ann.link), old = parts.filter(p => !next.includes(p))
    // The keys are new each time, and so are the cuts. Now and then there are only three parts. `parts.rs` tests a shelf that never changes.
    T("one new chapter changes a part or two, not the rest", two.items.length === 1501 && fresh.length >= 1 && fresh.length <= 3 && (next.length <= 3 || fresh.length < next.length), `${fresh.length} of ${next.length}`)
    T("and the old part is let go", (await fetch(`${origin}/f/${old[0]}`)).status === 404 && (await fetch(`${origin}/f/${next[0]}`)).status === 200)
    const ben = await run("copy", ann.link, `${tmp}/ben`, "--opened", "--json", "--data", `${tmp}/ben-data`)
    T("another ferry lists all of it", /"queued": ?1501\b/.test(ben.said), ben.code ? ben.said : "")
  })(),
  (async () => { // Somebody else's program made this one, and cut it its own way.
    const dir = `${tmp}/dock`, key = newKey(), items = []; mkdirSync(`${dir}/f`, { recursive: true })
    for (let n = 0; n < 600; n++) { const b = picture(n), print = sha(b); writeFileSync(`${dir}/f/${print}`, b); const raw = seal(key, { kind: "release", by: key.id, title: `Chapter ${n}`, number: 1, docks: [], files: [{ print, type: "image/png", bytes: b.length }] }), release = sha(raw); writeFileSync(`${dir}/f/${release}`, raw); items.push({ from: key.id, release, title: `Chapter ${n}`, series: "Long" }) }
    shelf(dir, key, { name: "Long", number: 1, items: items.slice(0, 599) }); const { asked, at } = await dock(dir), link = `http://${at}/?plain#${key.id}`, home = `${tmp}/cat`, list = () => run("copy", link, home, "--opened", "--data", home + "-data")
    const first = await list(), here = `${home}-data/shelves/${key.id}`; T("Ferry reads a shelf that another program cut", first.code === 0 && asked.filter(([u]) => items.some(i => u === "/f/" + i.release)).length === 599, first.code ? first.said : "")
    asked.length = 0; await list(); T("asking again is one small question", asked.length === 1 && asked[0][0].startsWith("/by/"), `${asked.reduce((n, a) => n + a[1], 0)} bytes`)
    asked.length = 0; shelf(dir, key, { name: "Long", number: 2, items }); await list(); T("one more chapter costs the list, one part and that chapter", asked.length <= 6 && asked.some(([u]) => u === "/f/" + items[599].release), `${asked.length} questions, ${(asked.reduce((n, a) => n + a[1], 0) / 1e3).toFixed(0)} KB`)
    const notice = readFileSync(`${dir}/by/${key.id}.json`), root = JSON.parse(JSON.parse(notice).body).list
    const active = JSON.parse(JSON.parse(readFileSync(`${dir}/f/${root}`)).body).parts
    T("only the current notice, list and its three parts are kept", active.length === 3 && readFileSync(`${here}/latest`).equals(notice) &&
      readdirSync(here).sort().join() === ["latest", root, ...active].sort().join())
    const part = readdirSync(here).find(f => readFileSync(`${here}/${f}`)[0] === 91); writeFileSync(`${here}/${part}`, "[]"); asked.length = 0; await list(); T("a kept part that went bad is fetched again", asked.length === 2 && asked[1][0] === "/f/" + part && sha(readFileSync(`${here}/${part}`)) === part)
    // The signed list names a part, and the dock sends another. Its print is all that makes it count.
    const swap = JSON.stringify([{ from: key.id, release: items[0].release, title: "Not this" }]), real = readFileSync(`${dir}/f/${part}`); rmSync(here, { recursive: true }); writeFileSync(`${dir}/f/${part}`, swap); const lied = await list()
    T("a part that isn't the one that was named is refused", lied.code !== 0 && !existsSync(`${here}/${part}`), lied.said.trim().split("\n").at(-1)); T("in a browser too", await visit(`http://${at}`, key.id).then(() => false, () => true)); writeFileSync(`${dir}/f/${part}`, real)
    T("and it carries on once the right one is there", (await list()).code === 0)
  })(),
])
process.exit(bad ? 1 : 0)
