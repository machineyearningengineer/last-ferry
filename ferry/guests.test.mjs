// Who gets in, checked from outside. Somebody who can reach a ferry and wasn't invited learns nothing from it, whatever they
// say and however they say it. node ferry/guests.test.mjs
import { fileURLToPath } from "node:url"
import { command } from "./fixtures.mjs"
import { spawn } from "node:child_process"
import { createHash, randomBytes } from "node:crypto"
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs"
import { connect, createServer } from "node:net"
import { networkInterfaces, tmpdir } from "node:os"
import { connect as secure } from "node:tls"
import { zip } from "../prototype/onefile.mjs"
import { invite, keyOf, own, proof } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-guests-"), stops = []
let bad = 0
process.on("exit", () => { for (const stop of stops) stop(); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const picture = () => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(20_000)])
const lan = Object.values(networkInterfaces()).flat().find(a => a.family === "IPv4" && !a.internal)?.address
if (!lan) { console.log("FAIL this needs a network address"); process.exit(1) }

const run = command(FERRY, tmp)
const share = (who, port = "0") => new Promise(ok => {
  const p = spawn(FERRY, ["share", `${tmp}/${who}`, "--network", "--port", port, "--data", `${tmp}/${who}-data`]); let said = ""
  const off = () => new Promise(gone => { p.on("exit", gone); p.kill("SIGKILL") }); stops.push(() => p.kill("SIGKILL"))
  p.stdout.on("data", d => { said += d; const page = own(said), port = page && new URL(page).port; if (port && /ferry (invite|copy)/.test(said)) ok({ port, page, said, off }) })
})
for (const who of ["ann", "desk"]) { mkdirSync(`${tmp}/${who}`); writeFileSync(`${tmp}/${who}/Night Garden.cbz`, zip([1, 2].map(n => [`${n}.png`, picture()]))) }
const ann = await share("ann"), at = `${lan}:${ann.port}`, bens = await invite(FERRY, `${tmp}/ann`, `${tmp}/ann-data`, at, "Ben"), key = keyOf(bens)
T("sharing prints no link that would let anybody in", !ann.said.includes(key) && /ferry invite/.test(ann.said))

// Asking for everything there is, in the open and on a private line.
const only = s => createHash("sha256").update(s.exportKeyingMaterial(32, "EXPORTER-Channel-Binding", Buffer.alloc(0))).digest("hex")
const open = () => new Promise((ok, no) => { const s = connect(ann.port, lan, () => ok(s)); s.on("error", no) })
const shut = (host = lan) => new Promise((ok, no) => { const s = secure({ port: ann.port, host, rejectUnauthorized: false, ecdhCurve: "X25519MLKEM768" }, () => ok(s)); s.on("error", no) })
/** Everything they say, until they hang up. */
const all = (s, what) => new Promise(ok => { const got = []; s.on("data", d => got.push(d)); s.on("error", () => {}); s.on("close", () => ok(Buffer.concat(got).toString("latin1"))); s.write(what) })
/** One answer, and the line stays open. */
const once = (s, path) => new Promise(ok => {
  if (s.destroyed) throw new Error("The test connection closed before the next request")
  let got = Buffer.alloc(0)
  const over = () => { s.off("data", more); s.off("close", over); ok(got.toString("latin1")) }
  const more = d => { got = Buffer.concat([got, d]); const end = got.indexOf("\r\n\r\n"); if (end > 0 && got.length >= end + 4 + +/content-length: (\d+)/.exec(got.toString("latin1"))[1]) over() }
  s.on("data", more); s.on("close", over); s.write(`GET ${path} HTTP/1.1\r\nhost: ${at}\r\n\r\n`)
})
const code = said => +said.slice(9, 12)
const mine = path => fetch(ann.page + path), chapter = (await (await mine("/works")).json()).works[0].release
const page = (await (await mine(`/f/${chapter}`)).text()).match(/[0-9a-f]{64}/g).find(p => p !== chapter)
const paths = ["/", "/who", "/line", `/line/${"ab".repeat(32)}`, "/state", "/works", "/works?after=x", "/places", `/work/${chapter}`, `/by/${key}.json`, `/have/${chapter}`, `/f/${chapter}`, `/f/${page}`, `/f/${"0".repeat(64)}`, `/pair/${"ab".repeat(32)}`, "/shelf.js", "/ferry.js", "/keys.js", "/mldsa.js", "/words.woff2", "/talk", `/talk/${"ab".repeat(32)}`, "/nothing", "/%2e%2e/key"]
const asks = [
  ...["GET", "HEAD", "PUT", "POST", "OPTIONS"].flatMap(how => paths.map(path => `${how} ${path} HTTP/1.1\r\nhost: ${at}\r\n${how === "PUT" ? "content-length: 0\r\n" : ""}\r\n`)),
  ...[2, 5000].map(n => `PUT /by/${key}.json HTTP/1.1\r\nhost: ${at}\r\ncontent-length: ${n}\r\n\r\n${"{}".repeat(n / 2)}`), `PUT /places HTTP/1.1\r\nhost: ${at}\r\ncontent-length: 2\r\n\r\n{}`,
  `GET / HTTP/1.1\r\nhost: evil.example\r\n\r\n`, `GET / HTTP/1.1\r\n\r\n`, `GET / HTTP/1.1\r\nhost: localhost:${ann.port}\r\n\r\n`, "nonsense\r\n\r\n", "\r\n\r\n",
  `GET /f/${page} HTTP/1.1\r\nhost: ${at}\r\norigin: https://evil.example\r\n\r\n`, `GET /${"a".repeat(9000)} HTTP/1.1\r\nhost: ${at}\r\n\r\n`, `GET / HTTP/1.1\r\nx: ${"a".repeat(8300)}\r\n\r\n`
]
/** Every different answer there was. A few at once, because one address only gets so many places. */
const scan = async () => {
  const heard = new Map(), left = [open, shut].flatMap(way => asks.map(ask => [way, ask]))
  await Promise.all(Array.from({ length: 12 }, async () => { for (let next; next = left.pop();) { const said = await all(await next[0](), next[1]); heard.set(said, [...heard.get(said) ?? [], next[1].slice(0, 50)]) } }))
  return heard
}
const same = (name, heard) => T(name, heard.size === 1 && [...heard.keys()][0].startsWith("HTTP/1.1 404"), [...heard].map(([said, who]) => `${who.length} × ${JSON.stringify(said.slice(0, 24))}${heard.size > 1 ? ` ${who[0]}` : ""}`).join(", "))
const quiet = await scan(), said = [...quiet.keys()][0]; same("a stranger hears the same few bytes, whatever they ask", quiet); T("and nothing in them says what this is", !/ferry|night|garden/i.test(said))
await run("ann", "pause"); const paused = await scan(); same("they can't tell when sharing is paused", paused); T("because it's the same answer", [...paused.keys()][0] === said); await run("ann", "pause", "--off")
{ const s = await shut("127.0.0.1"); T("another program on this computer isn't the owner on a private line", await all(s, "GET /works HTTP/1.1\r\nhost: localhost\r\n\r\n") === said) }

// Something here passes calls on, the way a tunnel or a web server does. They all come from this computer, and none of them is you.
{ const way = new URL(ann.page).pathname, passed = [], pass = createServer(a => { passed.push(a); const b = connect(ann.port, "127.0.0.1"); for (const s of [a, b]) s.on("error", () => {}); a.pipe(b); b.pipe(a) }); await new Promise(ok => pass.listen(0, "127.0.0.1", ok))
  const through = (...asks) => all(connect(pass.address().port, "127.0.0.1"), asks.join("")), get = (path, host = "localhost", more = "") => `GET ${path} HTTP/1.1\r\nhost: ${host}\r\n${more}\r\n`
  const tries = await Promise.all([...paths.map(p => get(p)), get("/works", "127.0.0.1"), get("/works", at), get("/works", "localhost", "origin: https://reader.example\r\n"), get(`/${"0".repeat(32)}/works`), get(way + "/nothing"), get(way + "/works", "evil.example"), "nonsense\r\n\r\n"].map(ask => through(ask)))
  T("calls passed on from outside hear what any stranger does", tries.every(t => t === said), `${tries.filter(t => t !== said).length} of ${tries.length} heard more`)
  const mixed = await through(get(way + "/works"), get("/works")); T("and so does the next one on a line you used", mixed.startsWith("HTTP/1.1 200") && mixed.endsWith(said) && mixed.split("HTTP/1.1 ").length === 3)
  T("your secret opens nothing from another computer", await all(await open(), get(way + "/works", at)) === said && await all(await shut(), get(way + "/works", at)) === said)
  await run("ann", "public"); const page = await through(get("/", "localhost", "connection: close\r\n")), works = await through(get("/works", "localhost", "connection: close\r\n")); await run("ann", "public", "--off")
  T("a public shelf is read that way too, and what's yours still isn't", code(page) === 200 && code(works) === 404); pass.close(); for (const s of passed) s.destroy() }

// A guest shows they were invited, on this line and no other.
{ const one = await shut(), two = await shut(), right = proof(bens, only(one)), hello = await once(one, `/line/${right}`)
  T("a guest is told who this is once they've shown their invitation", code(hello) === 200 && hello.includes(key)); T("and then gets what they ask for", code(await once(one, `/f/${page}`)) === 200)
  T("but not what's only for the owner or your own devices", code(await once(one, "/works")) === 404 && code(await once(one, "/places")) === 404); T("what they showed is no use on another line", await once(two, `/line/${right}`) === said)
  { const s = await shut(); await once(s, `/line/${proof(bens, only(s))}`); T("a guest can't put anything on it", code(await all(s, `PUT /by/${key}.json HTTP/1.1\r\nhost: ${at}\r\ncontent-length: 2\r\n\r\n{}`)) === 404) }
  T("or in the open", await all(await open(), `GET /line/${right} HTTP/1.1\r\nhost: ${at}\r\n\r\n`) === said)
  const cat = await invite(FERRY, `${tmp}/ann`, `${tmp}/ann-data`, at, "Cat"), four = await shut(); await once(four, `/line/${proof(cat, only(four))}`); const ended = await run("ann", "uninvite", "Ben")
  T("ending an invitation works at once, on a line that's already open", ended.code === 0 && await once(one, `/f/${page}`) === said); T("and leaves everybody else in", code(await once(four, `/f/${page}`)) === 200); four.destroy()
  const back = await shut(); T("and it can't be used again", await once(back, `/line/${proof(bens, only(back))}`) === said) }

// The program itself, from the other side.
const got = who => { try { return readdirSync(`${tmp}/${who}`).filter(f => f.endsWith(".cbz")).length } catch { return 0 } }
{ const r = await run("ben", "copy", bens, "--keep-free", "0"); T("somebody whose invitation ended is told so", r.code === 2 && got("ben") === 0 && /invitation may have ended/.test(r.said), r.said.trim())
  const dee = await invite(FERRY, `${tmp}/ann`, `${tmp}/ann-data`, at, "Dee"), secret = /invite=([0-9a-f]+)/.exec(dee)[1], yes = await run("dee", "copy", dee, "--keep-free", "0"); T("an invitation copies the shelf", yes.code === 0 && got("dee") === 1, yes.said.trim().split("\n").at(-1))
  const only = JSON.parse((await run("dee", "copies", "--json")).said).short; T("Ferry says whose shelf has it too, and still asks for another copy", only.length === 1 && only[0].state === "unconfirmed" && only[0].listed_by.length === 1 && only[0].listed_by[0].when === "just now", JSON.stringify(only))
  const bare = `http://${at}/#${key}`, again = await run("dee", "copy", bare, "--keep-free", "0"); T("and the next time they're known without it", again.code === 0, again.said.trim().split("\n").at(-1))
  const files = readdirSync(tmp, { recursive: true, withFileTypes: true }).filter(e => e.isFile()).map(e => `${e.parentPath}/${e.name}`), print = createHash("sha256").update(Buffer.from(secret, "hex")).digest("hex")
  T("the secret itself is written nowhere", !files.some(f => readFileSync(f).includes(secret))); const kept = files.filter(f => readFileSync(f).includes(print)); T("what's made from it is only where nobody else can read", kept.length === 2 && kept.every(f => /-data\/(guests|sources)\.json$/.test(f) && (statSync(f).mode & 0o77) === 0), kept.map(f => f.slice(tmp.length + 1)).join(", "))
  const eve = await run("eve", "copy", bare, "--keep-free", "0"); T("an address and a key aren't enough, and it says what is", eve.code === 2 && got("eve") === 0 && /only lets in people it has invited/.test(eve.said), eve.said.trim())
  const twice = await run("ann", "invite", "Dee", "--at", at), list = await run("ann", "guests"); for (const wrong of ["10.0.0.2:", "10.0.0.2:0", "10.0.0.2:99999", "10.0.0.2"]) T(`${wrong} isn't somewhere to reach you`, (await run("ann", "invite", "Bad", "--at", wrong)).code === 2)
  T("one name has one link", twice.code === 2 && /has a link already/.test(twice.said)); T("the list says who, and never how", /Cat, invited today/.test(list.said) && /Dee/.test(list.said) && !/Ben/.test(list.said) && !/[0-9a-f]{64}/.test(list.said)) }

// A new invitation counts even when nothing on the shelf has changed, and pairing counts for more than one that ended.
{ const bare = `http://${at}/#${key}`, first = await invite(FERRY, `${tmp}/ann`, `${tmp}/ann-data`, at, "Fay"), read = link => run("fay", "copy", link, "--opened"); await read(first); await run("ann", "uninvite", "Fay")
  const over = await read(bare), second = await invite(FERRY, `${tmp}/ann`, `${tmp}/ann-data`, at, "Fay"), again = await read(second), later = await read(bare); T("a second invitation replaces the first", over.code !== 0 && again.code === 0 && later.code === 0, later.said.trim().split("\n").at(-1))
  await run("ann", "uninvite", "Fay"); const near = /ferry:\/\/[^'\s]+pair=[^'\s]+/.exec((await run("ann", "pair")).said)?.[0].replace(/\/\/[^/]+/, `//${at}`), joined = await run("fay", "join", near), paired = await read(bare); T("a guest who's paired later gets in as one of your devices", joined.code === 0 && paired.code === 0, paired.said.trim().split("\n").at(-1)) }

// Your own devices need no invitation, and a pause isn't meant for them.
{ await run("ann", "pause"); const near = /ferry:\/\/[^'\s]+pair=[^'\s]+/.exec((await run("ann", "pair")).said)?.[0].replace(/\/\/[^/]+/, `//${at}`), wrong = await run("eve", "copy", near); T("a pairing link isn't an invitation, and it says which is which", wrong.code === 2 && /ferry join/.test(wrong.said), wrong.said.trim())
  const joined = await run("desk", "join", near), sync = await run("desk", "sync"); T("your own devices get in while sharing is paused", joined.code === 0 && sync.code === 0, (joined.said + sync.said).trim().split("\n").at(-1)); await run("ann", "pause", "--off")
  const today = async () => JSON.parse((await run("ann", "limit", "--json")).said).sent_today, before = await today()
  const read = await run("desk", "copy", `http://${at}/#${key}`, "--keep-free", "0"); T("and what they read isn't counted as sent to other people", before > 0 && await today() === before, `${before} bytes`); T("and can read the shelf without an invitation", read.code === 0 && got("desk") === 2, read.said.trim().split("\n").at(-1)) }

// A shelf for anybody.
{ const says = await run("ann", "public"), link = /http:\/\/[^']+/.exec(says.said)?.[0]; T("making it public says what that shows, and gives a link for anybody", /every title/.test(says.said) && link?.endsWith(key), link?.slice(0, 40))
  T("then anybody can copy it", (await run("eve", "copy", `http://${at}/#${key}`, "--keep-free", "0")).code === 0 && got("eve") === 1); T("and read it in a browser", (await fetch(`http://${at}/`)).status === 200 && (await fetch(`http://${at}/works`)).status === 404)
  const s = await shut(); T("somebody with an old invitation comes in like anybody else", code(await once(s, `/line/${proof(bens, only(s))}`)) === 200); await run("ann", "public", "--off"); T("and it ends at once, even on an open line", await once(s, `/f/${page}`) === said); same("a stranger is a stranger again", await scan()) }

// Strangers who take every place they can and say nothing.
{ const held = await Promise.all(Array.from({ length: 30 }, () => open())), from = Date.now(); await Promise.race([Promise.all(held.map(s => new Promise(ok => { s.on("close", ok); s.resume() }))), new Promise(ok => setTimeout(ok, 14_000))])
  const took = (Date.now() - from) / 1000; T("somebody who says nothing is sent away in ten seconds", held.every(s => s.closed) && took > 8 && took < 13, `${took.toFixed(1)} s`) }

// The whole computer is stolen.
{ const zed = await invite(FERRY, `${tmp}/ann`, `${tmp}/ann-data`, at, "Zed"); await run("ann", "spare", `${tmp}/safe.txt`); const near = /ferry:\/\/[^'\s]+pair=[^'\s]+/.exec((await run("ann", "pair")).said)?.[0].replace(/\/\/[^/]+/, `//${at}`); writeFileSync(`${tmp}/ann-data/guests.json`, "{ damaged"); const list = await run("ann", "guests"); T("a damaged list of guests lets no guest in, and your own devices still come in", (await run("desk", "copy", `http://${at}/#${key}`, "--keep-free", "0")).code === 0 && (await run("dee", "copy", `http://${at}/#${key}`)).code === 2 && /list of who you've invited is damaged/.test(list.said), list.said.trim().slice(0, 60)); await ann.off(); const back = await run("ann", "restore", `${tmp}/safe.txt`, "--stolen"); await share("ann", ann.port)
  const s = await shut(); T("after a theft every invitation is over, and it says so", back.code === 0 && /invitation has ended/.test(back.said) && /Pair each of your devices/.test(back.said) && await once(s, `/line/${proof(zed, only(s))}`) === said, back.said.trim().slice(-120))
  mkdirSync(`${tmp}/gus`); const late = await run("gus", "join", near); T("and so is a pairing link nobody had used yet", late.code === 2 && /Couldn't pair/.test(late.said), late.said.trim())
  const old = await run("desk", "sync"); T("and so is what your devices shared", old.code === 1 && /doesn't know this device/.test(old.said), old.said.trim()) }
process.exit(bad ? 1 : 0)
