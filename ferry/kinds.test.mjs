// A release can hold kinds of file this version has never heard of, checked from outside: they're kept, checked and passed on
// byte for byte, with the publisher's seal, and nothing pretends it can open them. node ferry/kinds.test.mjs
import { fileURLToPath } from "node:url"
import { spawn, spawnSync } from "node:child_process"
import { randomBytes } from "node:crypto"
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import { DatabaseSync } from "node:sqlite"
import { tmpdir } from "node:os"
import { fromCbz, toCbz, unzip } from "../prototype/cbz.mjs"
import { share as shelf } from "../prototype/library.mjs"
import { zip } from "../prototype/onefile.mjs"
import { newKey, pack, put, sha } from "../prototype/pack.mjs"
import { link as invited, near } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-kinds-"), up = [], MB = 1 << 20
let bad = 0
process.on("exit", () => { for (const p of up) p.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const picture = n => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), Buffer.alloc(3000, n)])
const data = who => ["--data", `${tmp}/${who}-data`]
const run = (who, name, ...a) => new Promise(ok => {
  const p = spawn(FERRY, [name, ...a, `${tmp}/${who}`, ...data(who)]); let said = ""
  for (const out of [p.stdout, p.stderr]) out.on("data", d => said += d); p.on("close", code => ok({ code, said }))
})
const json = async (who, ...a) => { const r = await run(who, ...a, "--json"); try { return JSON.parse(r.said) } catch { throw Error(r.said) } }
const share = who => { const p = spawn(FERRY, ["share", `${tmp}/${who}`, "--port", "0", ...data(who)]); up.push(p); return invited(FERRY, p, `${tmp}/${who}`, `${tmp}/${who}-data`) }
const only = who => readdirSync(`${tmp}/${who}`, { recursive: true }).filter(f => f.endsWith(".cbz")).map(f => readFileSync(`${tmp}/${who}/${f}`))
/** Somewhere that only holds files, put together by our other program. */
const plain = async (dir, requests = []) => {
  const s = createServer((q, a) => { requests.push(q.url); try { const b = readFileSync(dir + q.url); a.setHeader("content-length", b.length); a.end(b) } catch { a.writeHead(404, { "content-length": 0 }).end() } })
  await new Promise(ok => s.listen(0, "127.0.0.1", ok)); s.unref(); return `http://127.0.0.1:${s.address().port}/?plain`
}
for (const who of ["ann", "ben", "cat", "dan", "eve"]) mkdirSync(`${tmp}/${who}`)

// Two pages, a book, and a film a little over 64 MB, so it's in five pieces.
const maker = newKey(), dock = `${tmp}/dock`, book = Buffer.from("%PDF-1.7\nnot really"), film = randomBytes(64 * MB + 10)
const cut = Array.from({ length: 5 }, (_, n) => film.subarray(n * 16 * MB, (n + 1) * 16 * MB))
const parts = [picture(1), picture(2), book, ...cut], types = ["image/png", "image/png", "application/pdf", ...cut.map(() => "video/x-next-year")]
const first = pack(dock, maker, { title: "Low Tide", number: 1, docks: [], pages: parts.map((bytes, i) => ({ bytes, type: types[i], alt: "" })) })
const files = JSON.parse(JSON.parse(readFileSync(`${dock}/f/${first}`)).body).files; files[3].whole = { print: sha(film), bytes: film.length }
const release = put(dock, maker, { kind: "release", by: maker.id, title: "Low Tide", number: 1, docks: [], files }), sealed = readFileSync(`${dock}/f/${release}`)
/** Every file that was signed, byte for byte, and the publisher's own seal. */
const whole = async who => { const [cbz, ...more] = only(who); if (!cbz || more.length) return false; const c = await fromCbz(cbz), held = new Set(unzip(cbz).map(([, b]) => sha(b))); return c.missing === 0 && c.sealed.equals(sealed) && parts.every(b => held.has(sha(b))) }

writeFileSync(`${tmp}/ann/Low Tide.cbz`, toCbz(sealed, print => parts.find(b => sha(b) === print)))
const ann = await share("ann"), got = await run("ben", "copy", ann, "--keep-free", "0")
T("a release with a book and a film in it is copied, byte for byte", got.code === 0 && await whole("ben"), got.said.trim().split("\n").at(-1))
T("every file in it is checked", (await run("ben", "check")).code === 0)
const page = near(ann), served = await fetch(`${page}/f/${sha(book)}`), image = await fetch(`${page}/f/${sha(parts[0])}`)
T("a browser gets it as bytes, and never as something to run", served.headers.get("content-type") === "application/octet-stream" && Buffer.from(await served.arrayBuffer()).equals(book) && image.headers.get("content-type") === "image/png", served.headers.get("content-type"))

// A disk that goes bad under a file nobody can open is noticed and mended like any other, and the seal survives it.
{ const name = readdirSync(`${tmp}/ben`, { recursive: true }).find(f => f.endsWith(".cbz")), file = `${tmp}/ben/${name}`, all = readFileSync(file); all[all.indexOf(cut[2].subarray(100, 200)) + 50] ^= 1; writeFileSync(file, all)
  // The disk doesn't say it changed, so the index mustn't think it did.
  const s = statSync(file, { bigint: true }), d = new DatabaseSync(`${tmp}/ben-data/${readdirSync(`${tmp}/ben-data`).find(x => /^[0-9a-f]+-.*\.db$/.test(x))}`); d.prepare("update file set size = ?, changed = ?, touched = ?, inode = ? where cast(path as text) = ?").run(s.size, s.mtimeNs, s.ctimeNs, s.ino, name); d.close()
  const hurt = await run("ben", "check"), mended = await run("ben", "repair", "--from", ann, "--keep-free", "0"); T("a piece that goes bad is found, and mended from somebody who has it", hurt.code === 1 && mended.code === 0 && await whole("ben"), mended.said.trim().split("\n").at(-1)) }

// The index is only a copy of what's in the files, so losing it loses nothing.
for (const f of readdirSync(`${tmp}/ben-data`).filter(f => /\.db/.test(f))) rmSync(`${tmp}/ben-data/${f}`)
await run("ben", "look"); const again = await run("cat", "copy", await share("ben"), "--keep-free", "0")
T("somebody who copied it passes it on just as it was, even with a new index", again.code === 0 && await whole("cat"), again.said.trim().split("\n").at(-1))
{ const { pages } = await json("cat", "pages", release); T("a reader is told which pages it can show", pages.map(p => +p.opens).join("") === "11000000", pages.length) }
{ const ask = page => ({ jsonrpc: "2.0", id: page, method: "tools/call", params: { name: "page", arguments: { release, page } } })
  const [shown, refused] = spawnSync(FERRY, ["mcp", `${tmp}/cat`, ...data("cat"), "--short"], { encoding: "utf8", maxBuffer: 64 * MB, input: [1, 3].map(n => JSON.stringify(ask(n)) + "\n").join("") }).stdout.trim().split("\n").map(l => JSON.parse(l).result), text = JSON.stringify(refused)
  T("an agent sees the pictures, and none of a file that can't be opened", shown.content.some(c => c.type === "image" && c.data === parts[0].toString("base64")) && refused.isError && /can't open that page/.test(text) && !text.includes(book.toString("base64")), text.slice(0, 200)) }

// Dan opens it to read. Reading is a yes to pictures, and not to the rest.
await run("dan", "copy", ann, "--opened"); const listed = await json("dan", "pages", release); const peeked = await run("dan", "resume", "--id", release, "--ahead", "2", "--keep-free", "0")
const still = await json("dan", "pages", release); T("opening one that holds something unknown fetches nothing, and says there's a question", peeked.code === 0 && listed.asks && still.asks && still.away === "asleep" && !only("dan").length)
{ const list = args => { spawnSync(FERRY, ["mcp", `${tmp}/dan`, ...data("dan"), "--short"], { input: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "script", arguments: { code: `ferry.resume{id = "${release}"${args}}` } } }) + "\n" }); return json("dan", "approve") }
  const [all, some] = [await list(""), await list(", ahead = 0")].map(l => l.cannot_be_undone.join()), warns = /1 chapter with files this version can't open yet/; T("a script that would fetch it says so on its list", warns.test(all) && /resume/.test(some) && !warns.test(some), all) }
const yes = await run("dan", "resume", "--id", release, "--keep-free", "0"); const kept = await json("dan", "pages", release); T("saying yes brings all of it", yes.code === 0 && !kept.asks && kept.away === "" && await whole("dan"))

// Nobody can make you fetch more than anybody would read.
{ const huge = `${tmp}/huge`, by = newKey(), list = Array.from({ length: 70 }, (_, n) => ({ print: sha(String(n)), type: "application/x-huge", bytes: 64 * MB }))
  const big = put(huge, by, { kind: "release", by: by.id, title: "Huge", number: 1, docks: [], files: list }); shelf(huge, by, { name: "Huge", number: 1, items: [{ from: by.id, title: "Huge", release: big }] })
  const requests = [], r = await run("eve", "copy", `${await plain(huge, requests)}#${by.id}`, "--keep-free", "0"); T("over 4 GB is refused before any of it is asked for", r.code === 2 && r.said.includes("over 4 GB") && requests.includes("/f/" + big) && !list.some(p => requests.includes("/f/" + p.print)) && !only("eve").length, r.said.trim().split("\n").at(-1)) }

// What you sign yourself is still only pictures. Other files in your CBZ stay in your CBZ.
{ writeFileSync(`${tmp}/eve/Mine.cbz`, zip([["1.png", picture(9)], ["ComicInfo.xml", Buffer.from("<ComicInfo/>")], [".DS_Store", Buffer.from("x")], ["notes.pdf", book]])); await run("eve", "look")
  const { works } = await json("eve", "shelf"), { pages } = await json("eve", "pages", works[0].release); T("your own file is signed for its pictures and nothing else", pages.length === 1 && pages[0].opens) }
process.exit(bad ? 1 : 0)
