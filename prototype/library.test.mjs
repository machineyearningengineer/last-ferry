// Big library -> mine -> a friend's. Then the big one disappears. node library.test.mjs
import { fileURLToPath } from "node:url"
import { createServer } from "node:http"; import { readFileSync, mkdtempSync, readdirSync, rmSync, writeFileSync, existsSync } from "node:fs"; import { randomBytes } from "node:crypto"; import { tmpdir } from "node:os"; import { spawn } from "node:child_process"; import { createInterface } from "node:readline"; import { once } from "node:events"
import { pack, newKey, seal, sha } from "./pack.mjs"; import { open, page, more } from "./ferry.js"; import { share, visit, compare, copy, audit, size } from "./library.mjs"; import { beacon, listen } from "./news.mjs"
let bad = 0; const T = (n, ok, x = "") => { bad += !ok; console.log((ok ? "ok   " : "FAIL ") + n + (x ? ` (${x})` : "")) }, no = p => p.then(() => false, e => e.message), until = async f => { for (let i = 0; i < 100 && !f(); i++) await new Promise(r => setTimeout(r, 30)); return f() }
const host = dir => new Promise(ok => { const s = createServer((q, a) => { s.hits.push(q.url); try { a.end(readFileSync(dir + new URL(q.url, "http://x").pathname)) } catch { a.statusCode = 404; a.end() } }); s.hits = []; s.listen(0, "127.0.0.1", () => ok({ s, url: `http://127.0.0.1:${s.address().port}`, off: () => { s.close(); s.closeAllConnections() } })) })
const tmp = mkdtempSync(tmpdir() + "/ferry-"), dir = n => `${tmp}/${n}`, pic = kb => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), randomBytes(kb * 1024)]), chapter = n => Array.from({ length: n }, () => ({ bytes: pic(100), type: "image/png", alt: "" }))
const kb = n => Math.round(n / 1024) + " KB", BIG = dir("big"), ME = dir("me"), PAL = dir("pal"), big = newKey(), me = newKey(), pal = newKey()
// Pages and lists have the same kind of name, so a test tells them apart by looking inside.
const isList = (d, f) => readFileSync(`${d}/f/${f}`)[0] === 123, pagesIn = d => readdirSync(d + "/f").filter(f => !isList(d, f)), listsIn = d => readdirSync(d + "/f").filter(f => isList(d, f)), asked = () => b.s.hits.filter(u => u.startsWith("/f/") && !isList(BIG, u.slice(3)))
// Five publishers, 20 pages each. All use the same credits page.
const credits = { bytes: pic(100), type: "image/png", alt: "Credits" }, pubs = ["Night Garden", "Paper Fox", "Salt & Static", "Low Tide", "The Last Ferry"].map(title => { const key = newKey(), pages = [...chapter(19), credits]; return { title, key, pages, release: pack(BIG, key, { title, number: 1, pages, docks: [] }) } })
const items = ps => ps.map(p => ({ from: p.key.id, title: p.title, release: p.release })); share(BIG, big, { name: "The big library", number: 1, items: items(pubs) })
const b = await host(BIG), m = await host(ME), f = await host(PAL)

const seen = await visit(b.url, big.id); T("open someone's library", seen.items.length === 5); T("with the wrong key it doesn't open", await no(visit(b.url, me.id)))
let c = await compare(ME, seen.items.slice(0, 3)); T("before copying, it says what's missing", c.have === 2 && c.pages === 60, `${c.have} of ${c.pages} pages are repeats, ${kb(c.bytes)} to fetch`)
b.s.hits.length = 0; await compare(ME, seen.items.slice(0, 3)); T("finding out reads no pages", !asked().length)
T("a space limit is kept", (await no(copy(ME, seen.items.slice(0, 3), 1000)))?.includes("limit") && !existsSync(ME + "/f"))
b.s.hits.length = 0; await copy(ME, seen.items.slice(0, 3)); T("copy three works", asked().length === 58, "58 pages fetched for 60 listed")
b.s.hits.length = 0; c = await copy(ME, seen.items.slice(0, 3)); T("copying again fetches no pages", c.bytes === 0 && !asked().length)
rmSync(`${ME}/f/${pagesIn(ME)[0]}`); c = await copy(ME, seen.items.slice(0, 3)); T("one lost page costs one page", c.pages - c.have === 1, kb(c.bytes))
share(ME, me, { name: "My shelf", number: 1, items: seen.items.slice(0, 3).map(({ from, title, release }) => ({ from, title, release })) })

const mine = await visit(m.url, me.id); await copy(PAL, [...mine.items.slice(0, 2), seen.items[4]]); T("a friend builds theirs from mine and the big one", listsIn(PAL).length === 3); share(PAL, pal, { name: "Friend's shelf", number: 1, items: [...items(pubs.slice(0, 2)), ...items([pubs[4]])] })
b.off(); const r = await open(pubs[0].key.id, [m.url]); T("the big library is gone and mine still opens", (await page(r, 4))[1] === m.url); T("the seal is still the publisher's, not mine", r.by === pubs[0].key.id)
await copy(ME, [(await visit(f.url, pal.id)).items[2]]); T("I get a work from my friend that the big library can't give me now", (await open(pubs[4].key.id, [m.url])).title === "The Last Ferry")
const parts = pubs.map(p => [...p.pages.map(x => x.bytes.length)]); T("shared pages are stored once", size(ME, pagesIn(ME)) === 77 * credits.bytes.length, "80 pages listed, 77 stored")

// The publisher fixes one page and tells a beacon.
const fix = pubs[0], NEW = dir("new"), bea = beacon(); bea.server.listen(0, "127.0.0.1"); await once(bea.server, "listening"); const at = `http://127.0.0.1:${bea.server.address().port}`, tell = raw => fetch(at, { method: "POST", body: raw }).then(r => r.status), got = [], other = [], stop = new AbortController
listen(`${at}/?follow=${fix.key.id}`, n => got.push(n.number), { stop: stop.signal }); listen(`${at}/?follow=${pubs[1].key.id}`, n => other.push(n), { stop: stop.signal }); await until(() => bea.ears.size === 2)
const pages2 = [...fix.pages]; pages2[6] = chapter(1)[0]; const rel2 = pack(NEW, fix.key, { title: fix.title, number: 2, pages: pages2, docks: [] }), note = readFileSync(`${NEW}/by/${fix.key.id}.json`, "utf8"), t0 = performance.now(); T("the beacon takes a signed note", await tell(note) === 202); T("people who follow hear about it", await until(() => got.includes(2)), `${Math.round(performance.now() - t0)} ms here`); T("others aren't told", other.length === 0)
T("a forged note is refused", await tell(note.replace('\\"number\\":2', '\\"number\\":9')) === 400); T("an old note is refused", await tell(note) === 409)
const n = await host(NEW); c = await copy(ME, [{ from: fix.key.id, release: rel2, docks: [n.url] }]); T("the fix downloads one page out of 20", c.bytes === credits.bytes.length, kb(c.bytes)); T("my copy now opens the fixed version", (await open(fix.key.id, [m.url])).number === 2)
for (const x of bea.ears) x.res.destroy(); await until(() => !bea.ears.size); const v3 = seal(fix.key, { kind: "latest", by: fix.key.id, number: 3, list: rel2 }), v4 = seal(fix.key, { kind: "latest", by: fix.key.id, number: 4, list: rel2 }); await tell(v3); await tell(v4); T("after a dropped connection it catches up", await until(() => got.at(-1) === 4), "heard " + got.join(", ")); stop.abort()

const it = { from: fix.key.id, release: rel2, docks: [m.url] }; T("a random check passes for an honest dock", (await audit(m.url, it, 20)).good === 20)
const lie = JSON.parse(JSON.parse(readFileSync(`${ME}/f/${rel2}`)).body).files.slice(0, 4); for (const p of lie) writeFileSync(`${ME}/f/${p.print}`, Buffer.alloc(p.bytes)); T("and catches a dock that lost four pages but says it has them", (await audit(m.url, it, 20)).good === 16)
T("a list can't send you to your own router", more(["https://a.example"], ["http://192.168.1.1", "https://10.0.0.2", "https://router.local", "file:///etc/passwd", "https://b.example"]).join() === "https://a.example,https://b.example")
const nosize = newKey(), X = dir("x"); pack(X, nosize, { title: "x", number: 1, docks: [], pages: [{ bytes: pic(1), type: "image/png" }] }); { const body = { kind: "release", by: nosize.id, title: "x", number: 2, docks: [], files: [{ print: readdirSync(X + "/f")[0], type: "image/png" }] }, s = seal(nosize, body), { sha } = await import("./pack.mjs"), p = sha(s); writeFileSync(`${X}/f/${p}`, s); writeFileSync(`${X}/by/${nosize.id}.json`, seal(nosize, { kind: "latest", by: nosize.id, number: 2, list: p })) } const x = await host(X); T("a page with no stated size is refused", (await no(open(nosize.id, [x.url])))?.includes("Not something"))

// The same functions, used by an AI agent over MCP.
const BOT = dir("bot"), kid = spawn(process.execPath, [fileURLToPath(new URL("agent.mjs", import.meta.url)), BOT, "5", f.url, pal.id, m.url, me.id]), wait = new Map; let id = 0; createInterface({ input: kid.stdout }).on("line", l => { const x = JSON.parse(l); wait.get(x.id)?.(x) })
const ask = (method, params = {}, v = "2026-07-28") => new Promise(ok => { wait.set(++id, ok); kid.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params: { ...params, _meta: { "io.modelcontextprotocol/protocolVersion": v, "io.modelcontextprotocol/clientCapabilities": {} } } }) + "\n") }), use = async (name, args) => (await ask("tools/call", { name, arguments: args })).result
T("an agent finds a work by name", (await use("find", { words: "ferry" })).structuredContent.works.length === 1); const ids = (await use("find", {})).structuredContent.works.map(w => w.id), cost = (await use("compare", { ids })).structuredContent; T("it can see the cost first", cost.bytes_to_copy > cost.limit_bytes, `${kb(cost.bytes_to_copy)} against a limit of ${kb(cost.limit_bytes)}`)
T("it can't pass the limit a person set", (await use("copy", { ids })).isError && !existsSync(BOT + "/f")); T("within the limit it copies", (await use("copy", { ids: ids.slice(0, 2) })).structuredContent.copied_pages === 39); T("no tool publishes, shares or deletes", (await ask("tools/list")).result.tools.map(t => t.name).join() === "find,compare,copy,check"); T("a made-up tool or id is refused", (await ask("tools/call", { name: "constructor" })).error?.code === -32602 && (await ask("tools/call", { name: "copy", arguments: { ids: ["../../etc"] } })).error?.code === -32602); T("an unknown MCP version is refused", (await ask("tools/list", {}, "1999-01-01")).error?.code === -32022)
m.s.hits.length = f.s.hits.length = 0
const checked = (await use("check", { ids: [ids[0], ids[0]] })).structuredContent.works
T("check names both libraries once for a repeated release", checked.length === 2 && checked.every(w => w.id === ids[0] && w.asked === 5) &&
  checked.map(w => w.library).sort().join() === "Friend's shelf,My shelf")
const requested = new Set(pubs[0].pages.map(p => "/f/" + sha(p.bytes)))
T("each followed library receives exactly one sample", [m, f].every(host => host.s.hits.filter(u => requested.has(u)).length === 5))
if (process.argv[2] === "stay") { console.log(JSON.stringify({ dir: tmp, at: f.url, key: pal.id })); await new Promise(r => setTimeout(r, 45000)) }
kid.kill(); rmSync(tmp, { recursive: true }); console.log(bad ? bad + " failed" : "all passed"); process.exit(bad ? 1 : 0)
