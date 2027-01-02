// Private lines between ferries, checked from outside: Node's OpenSSL on one end, our program on the other. node ferry/line.test.mjs
import { fileURLToPath } from "node:url"
import { spawn } from "node:child_process"
import { createHash, randomBytes } from "node:crypto"
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { createServer as web } from "node:http"
import { connect, createServer } from "node:net"
import { tmpdir } from "node:os"
import { connect as secure, createServer as secureServer } from "node:tls"
import { certificate } from "./certificate.mjs"
import { signed } from "../prototype/ferry.js"
import { zip } from "../prototype/onefile.mjs"
import { keyOf, link as invited, near, proof } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-line-"), stops = []
let bad = 0
process.on("exit", () => { for (const stop of stops) stop(); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const listen = s => new Promise(ok => s.listen(0, "127.0.0.1", () => { stops.push(() => s.close()); s.on("error", () => {}); ok(s.address().port) }))
const picture = () => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(200_000)])

const share = (name, data = name) => new Promise(ok => {
  const folder = `${tmp}/${name}`; if (!existsSync(folder)) { mkdirSync(folder); writeFileSync(`${folder}/Night Garden.cbz`, zip([1, 2, 3].map(n => [`${n}.png`, picture()]))) }
  const p = spawn(FERRY, ["share", folder, "--port", "0", "--data", `${tmp}/${data}-data`]); stops.push(() => p.kill("SIGKILL")); 
  invited(FERRY, p, folder, `${tmp}/${data}-data`).then(link => ok({ link, port: +new URL(link).port, key: keyOf(link) }))
})
let homes = 0
let saying = () => {}
const copy = (link, knows = [], to = `${tmp}/copy${homes++}`, ...options) => new Promise(ok => {
  if (knows.length) { mkdirSync(to + "-data"); writeFileSync(to + "-data/sources.json", JSON.stringify(knows.map(link => ({ link })))) }
  const p = spawn(FERRY, ["copy", link, to, "--keep-free", "0", "--data", to + "-data", ...options]); let said = ""
  for (const out of [p.stdout, p.stderr]) out.on("data", d => { said += d; saying(said) }); p.on("close", code => ok({ code, said, here: existsSync(to) ? readdirSync(to, { recursive: true }).filter(f => f.endsWith(".cbz")).length : 0 }))
})
const ann = await share("ann"), at = (port, key = ann.key, plain = "") => plain ? `http://127.0.0.1:${port}/${plain}#${key}` : ann.link.replace(/:\d+/, `:${port}`)

const anybody = (who, ...off) => new Promise(ok => spawn(FERRY, ["public", `${tmp}/${who}`, "--data", `${tmp}/${who}-data`, ...off]).on("exit", ok))
// Somebody listening to the wire. They pass everything on, and keep a copy. Each thing they look for is at least six
// letters, because three letters turn up by chance in one of every 27 private copies. An open copy has them all, so we
// know they'd be found.
{ const spied = async plain => {
    const heard = [[], []], port = await listen(createServer(a => { const b = connect(ann.port, "127.0.0.1"); for (const [x, y, to] of [[a, b, heard[0]], [b, a, heard[1]]]) { x.on("data", d => to.push(d)); x.on("error", () => {}); x.pipe(y) } }))
    const r = await copy(at(port, ann.key, plain)), all = heard.map(h => Buffer.concat(h).toString("latin1")).join("\n")
    const look = { "what was asked": "GET /f/", "an answer": "HTTP/1.1 200", "a name": "Night Garden", "a signed list": '"body"', "a picture": "\x89PNG\r\n\x1a\n", "whose it is": ann.key }
    return { r, size: all.length, found: Object.keys(look).filter(k => all.includes(look[k])), of: Object.keys(look).length }
  }
  const shut = await spied(""); await anybody("ann"); const open = await spied("?plain"); await anybody("ann", "--off")
  T("a copy arrives through somebody who's listening", shut.r.code === 0 && shut.r.here === 1, shut.r.said.trim().split("\n").at(-1))
  T("and they learn no names, no fingerprints and nothing that was asked", shut.size > 600_000 && !shut.found.length, `${(shut.size / 1e6).toFixed(1)} MB heard${shut.found.map(f => `, with ${f}`).join("")}`)
  T("where a copy in the open tells them all of it", open.r.here === 1 && open.found.length === open.of, open.found.join(", ")) }

// Count private lines, including the one that brings the lists. Every chapter has four different pages and a repeat.
// After two seconds on a chapter they're asked again what they have. If that answer is late its line stays behind, so a slow
// computer may open one more for every two seconds. A line for each page would be 25.
{ const dir = `${tmp}/short`; mkdirSync(dir)
  for (let n = 1; n <= 6; n++) {
    const cover = picture()
    writeFileSync(`${dir}/Chapter ${n}.cbz`, zip([cover, picture(), picture(), picture(), cover].map((b, i) => [`${i}.png`, b])))
  }
  const short = await share("short"); let lines = 0
  const port = await listen(createServer(a => {
    lines++; const b = connect(short.port, "127.0.0.1")
    for (const s of [a, b]) s.on("error", () => {})
    a.pipe(b); b.pipe(a)
  }))
  const began = Date.now(), r = await copy(short.link.replace(/:\d+/, `:${port}`)), took = (Date.now() - began) / 1000
  T("the next chapter uses the same private lines", r.code === 0 && r.here === 6 && lines <= Math.min(5 + Math.floor(took / 2), 20), `${lines} lines, ${r.here} chapters, ${took.toFixed(1)} s`) }

// Another program, written by other people, on the other end.
const dial = more => new Promise(ok => { const s = secure({ port: ann.port, host: "127.0.0.1", rejectUnauthorized: false, ...more }, () => ok(s)); s.on("error", e => ok({ refused: e.code ?? e.message })) })
const only = s => createHash("sha256").update(s.exportKeyingMaterial(32, "EXPORTER-Channel-Binding", Buffer.alloc(0))).digest("hex")
const ask = (s, path) => new Promise(ok => { let b = ""; s.on("data", d => b += d); s.on("end", () => ok(b)); s.write(`GET ${path} HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n`) })
{ const s = await dial({ ecdhCurve: "X25519MLKEM768" }), how = [s.getProtocol?.(), s.getCipher?.().name], secret = only(s)
  const [head, body] = (await ask(s, `/line/${proof(ann.link, secret)}`)).split("\r\n\r\n"), it = await signed(new TextEncoder().encode(body), ann.key)
  T("OpenSSL can open a line, with X25519 and ML-KEM-768 together", how[0] === "TLSv1.3" && head.startsWith("HTTP/1.1 200"), how.join(", ")); T("the ferry signs this very line, with both of its keys", it.kind === "line" && it.line === secret)
  const next = await dial({ ecdhCurve: "X25519MLKEM768" }), again = JSON.parse(JSON.parse((await ask(next, `/line/${proof(ann.link, only(next))}`)).split("\r\n\r\n")[1]).body); T("and the next line is different", again.line !== it.line) }
{ const weak = await Promise.all([{ ecdhCurve: "X25519" }, { ecdhCurve: "P-256" }, { ecdhCurve: "MLKEM768" }, { maxVersion: "TLSv1.2" }].map(dial)); T("anything a quantum computer could open is refused, and so is ML-KEM on its own", weak.every(s => s.refused), weak.map(s => s.refused ?? "open").join(", ")) }
{ const plain = connect(ann.port, "127.0.0.1"), said = await ask(plain, "/line"); T("there's nothing to prove on a line anybody can hear", said.startsWith("HTTP/1.1 404")) }

// Count turns on the private line without looking inside it. A serial copy needs at least one per chapter.
{ const folder = tmp + "/many/Blue Hour"; mkdirSync(folder, { recursive: true })
  for (let n = 0; n < 70; n++) writeFileSync(`${folder}/Chapter ${n}.cbz`, zip([["1.png", picture().subarray(0, 256)]]))
  const many = await share("many")
  let turns = 0, cut = false, dropped = false
  const port = await listen(createServer(a => {
    const b = connect(many.port, "127.0.0.1"); let answered = true
    a.on("data", () => { if (answered) turns++; answered = false }); b.on("data", () => answered = true)
    for (const s of [a, b]) s.on("error", () => {})
    let bytes = 0
    b.on("data", d => {
      bytes += d.length
      if (cut && !dropped && bytes > 200_000) { dropped = true; a.destroy(); b.destroy() }
    })
    a.pipe(b).pipe(a)
  }))
  const link = many.link.replace(/:\d+/, `:${port}`), r = await copy(link, [], tmp + "/queued", "--later")
  T("a copy asks for chapter lists together, even across batches", r.code === 0 && r.said.includes("70 works to copy") && turns > 0 && turns < 20, `${turns} turns`)
  turns = 0
  const opened = await copy(link, [], tmp + "/opened", "--opened")
  T("listing one series asks for its chapter lists together too", opened.code === 0 && opened.said.includes("70 works more listed") && turns > 0 && turns < 20, `${turns} turns`)
  cut = true
  const retry = await copy(link, [], tmp + "/interrupted", "--later")
  T("when the line breaks among the lists, every chapter still joins the queue", dropped && retry.code === 0 && retry.said.includes("70 works to copy")) }

// Somebody in the middle, with a private line to each side.
{ let heard = ""; const s = secureServer(certificate, a => { const b = secure({ port: ann.port, host: "127.0.0.1", rejectUnauthorized: false }); a.on("data", d => heard += d); for (const x of [a, b]) x.on("error", () => {}); a.pipe(b).pipe(a) }); s.on("tlsClientError", () => {})
  const port = await listen(s), r = await copy(at(port)); T("somebody in the middle gets nobody in", r.code === 2 && r.here === 0 && /somebody else answered/.test(r.said), r.said.trim().split("\n").at(-1)); T("and all they heard was “who are you?”", /^GET \/line\/[0-9a-f]{64} /.test(heard) && !heard.includes(/invite=([^#]*)/.exec(ann.link)[1]) && heard.split("GET ").length === 2)
  // A public shelf answers everybody, so there it's the signature that gives them away.
  await anybody("ann"); heard = ""
  const open = await copy(`http://127.0.0.1:${port}/#${ann.key}`); await anybody("ann", "--off"); T("and on a public shelf they're found out by the signature", open.code === 2 && open.here === 0 && /isn't the ferry this link is for/.test(open.said) && /^GET \/line /.test(heard) && heard.split("GET ").length === 2, open.said.trim().split("\n").at(-1)) }
{ const eve = await share("eve"), r = await copy(at(eve.port)); T("another ferry can't let you in for this one", r.code === 2 && /somebody else answered/.test(r.said))
  await anybody("eve"); const open = await copy(at(eve.port)); await anybody("eve", "--off"); T("and can't answer for it when it answers everybody", open.code === 2 && open.here === 0 && /isn't the ferry this link is for/.test(open.said)) }

// A plain file server can't open a private line. The link has to say so, and nothing falls back to it by itself.
{ let asked = 0; const port = await listen(web((q, a) => { asked++; fetch(near(ann.link) + q.url).then(async r => a.writeHead(r.status, { "content-length": r.headers.get("content-length") }).end(Buffer.from(await r.arrayBuffer()))) }))
  const no = await copy(at(port)), quiet = asked, yes = await copy(at(port, ann.key, "?plain")); T("a plain server isn't used by accident", no.code === 2 && quiet === 0 && /isn't a ferry/.test(no.said) && !no.said.includes("?plain"), no.said.trim().split("\n").at(-1)); T("and it's used when the link says it's plain", yes.code === 0 && yes.here === 1 && asked > 0) }

// A plain server you've copied from before. It would help, but asking it would tell everybody on the way what you're copying.
{ let asked = 0; const port = await listen(web((q, a) => { asked++; a.writeHead(404, { "content-length": 0 }).end() })), known = at(port, ann.key.replace(/^./, c => c === "A" ? "B" : "A"), "?plain")
  const r = await copy(ann.link, [known]); T("something copied in private is never asked for in the open", r.code === 0 && r.here === 1 && asked === 0); await copy(at(port, ann.key, "?plain"), [known]); T("and a plain copy may ask plain servers", asked > 0) }

// Every place stays taken until the copy has been told to wait, however long a slow computer takes to get there.
{ const held = new Set(); let full, holding = true
  const hold = () => { if (!holding) return; const s = connect(ann.port, "127.0.0.1"); held.add(s); s.on("error", () => {}); s.on("close", () => { held.delete(s); full(); if (holding) setTimeout(hold, 100) }); s.write("GET /"); s.resume() }
  const taken = new Promise(ok => { full = ok }); for (let n = 0; n < 40; n++) hold()
  await taken; const release = () => { holding = false; for (const s of held) s.destroy() }, late = setTimeout(release, 60_000)
  saying = said => { if (said.includes("Waiting for a place")) release() }
  const r = await copy(ann.link); release(); clearTimeout(late); saying = () => {}
  T("a ferry that's full is waited for, and nobody asks in the open", r.code === 0 && r.said.includes("Waiting for a place") && !r.said.includes("?plain"), r.said.trim().split("\n").at(-1)) }
// Somebody who means to keep a place for ever: one byte now and then, inside a message that never ends.
const drip = async () => { const drip = await new Promise(ok => { const port = listen(createServer(a => { const b = connect(ann.port, "127.0.0.1"); for (const x of [a, b]) x.on("error", () => {}); a.pipe(b, { end: false }); b.pipe(a); ok.up = b }))
    port.then(p => { const s = secure({ port: p, host: "127.0.0.1", rejectUnauthorized: false }, () => ok(ok.up)); s.on("error", () => {}) }) })
  const from = Date.now(), gone = new Promise(ok => drip.on("close", () => ok(Date.now() - from))); drip.write(Buffer.from([0x17, 3, 3, 0x41, 0])); const more = setInterval(() => drip.write(Buffer.from([7])), 2000), took = await Promise.race([gone, new Promise(ok => setTimeout(ok, 25_000, null))]); clearInterval(more)
  T("they get 15 seconds to ask, the same as anybody", took !== null && took < 20_000, `${(took / 1000).toFixed(0)} s`) }
// Every version of Ferry has said these words when it's full, since the first. If the line breaks they can be lost.
const busy = [["one that's full for a moment is waited for, even an old one", a => a.end("HTTP/1.1 503 Busy\r\ncontent-length: 0\r\nretry-after: 1\r\nconnection: close\r\n\r\n")], ["and so is one we never heard say it, because the line broke", a => a.once("data", () => a.resetAndDestroy())]].map(([name, no]) => async () => {
  let calls = 0, until = 0; const port = await listen(createServer(a => { a.on("error", () => {}); if (calls++ === 1) until = Date.now() + 3000; if (calls > 1 && Date.now() < until) return no(a); const b = connect(ann.port, "127.0.0.1"); b.on("error", () => {}); a.pipe(b); b.pipe(a) }))
  const from = Date.now(), r = await copy(at(port)); T(name, r.code === 0 && r.here === 1 && calls > 4, `${calls} calls, ${((Date.now() - from) / 1000).toFixed(1)} s`) })
// A ferry that takes its time isn't full, and isn't a stranger.
const slow = async () => { const port = await listen(createServer(a => { a.on("error", () => {}); a.pause(); setTimeout(() => { const b = connect(ann.port, "127.0.0.1"); b.on("error", () => {}); a.pipe(b); b.pipe(a) }, 3000) }))
  const from = Date.now(), r = await copy(at(port)), took = Date.now() - from; T("a ferry that's slow to answer is waited for", r.code === 0 && r.here === 1 && took >= 3000 && !r.said.includes("Waiting for a place"), `${(took / 1000).toFixed(1)} s`) }
// Whoever isn't a ferry gives themselves away with their first answer, so nobody waits a minute and a half for a place there.
const strangers = async () => { const hears = act => listen(createServer(a => { a.on("error", () => {}); a.once("data", () => act(a)) })), html = "<h1>Welcome</h1>"
  const left = () => new Promise(ok => { const s = createServer().listen(0, "127.0.0.1", () => { const { port } = s.address(); s.close(() => ok(port)) }) })
  const all = [["a website", await hears(a => a.end(`HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-length: ${html.length}\r\n\r\n${html}`))],
    ["a website without that page", await hears(a => a.end("HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n"))],
    ["a website that answers without listening", await listen(createServer({ pauseOnConnect: true }, a => { a.on("error", () => {}); setTimeout(() => a.end("HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n", () => a.destroy()), 200) }))],
    ["something that isn't a website either", await hears(a => a.end("SSH-2.0-OpenSSH_10.0\r\n"))],
    // The first test versions listened for 15 seconds, and hung up. This one is quicker.
    ["a ferry from before private lines", await hears(a => setTimeout(() => a.end(), 1000))], ["a port with nobody behind it", await left()]]
  await Promise.all(all.map(async ([name, port]) => { const from = Date.now(), r = await copy(at(port)), took = Date.now() - from
    T(`${name} is noticed straight away`, r.code === 2 && r.here === 0 && took < 10_000 && (name.startsWith("a port") ? /can't reach/ : name.startsWith("a ferry") ? /hung up before .* may be starting/ : /whoever answered isn't a ferry/).test(r.said) && !/Waiting for a place|\?plain/.test(r.said), `${(took / 1000).toFixed(1)} s, ${r.said.trim().split("\n").at(-1)}`) })) }
// These mostly wait, and each has a line of its own, so they wait together.
await Promise.all([drip, ...busy, slow, strangers].map(story => story()))
{ const from = Date.now(), all = await Promise.all(Array.from({ length: 40 }, () => copy(ann.link))), bad = all.filter(r => r.code !== 0 || r.here !== 1)
  T("forty people want the only copy at once, and all of them get it", bad.length === 0, bad[0]?.said.trim().split("\n").at(-1) ?? `${((Date.now() - from) / 1000).toFixed(1)} s`) }
{ const rebound = connect(ann.port, "127.0.0.1"), said = await new Promise(ok => { let b = ""; rebound.on("data", d => b += d); rebound.on("end", () => ok(b)); rebound.write("GET /works HTTP/1.1\r\nhost: evil.local\r\nconnection: close\r\n\r\n") }); T("a website can't point its own name here and be taken for the owner", said.startsWith("HTTP/1.1 404")) }

// Somebody copies Eve's whole computer. She has her spare code somewhere else.
{ const ferry = (...a) => new Promise(ok => { const p = spawn(FERRY, a); let said = ""; for (const out of [p.stdout, p.stderr]) out.on("data", d => said += d); p.on("close", code => ok({ code, said })) }), eve = await share("eve"), code = `${tmp}/safe.txt`, home = `${tmp}/eve-data`
  const moved = await ferry("spare", code, `${tmp}/eve`, "--data", home), twice = await ferry("spare", code + "2", `${tmp}/eve`, "--data", home); T("the spare code leaves this computer", moved.code === 0 && !existsSync(home + "/spare") && twice.code === 2 && !moved.said.includes(readFileSync(code, "utf8").trim().split("\n").at(-1)))
  cpSync(home, `${tmp}/thief-data`, { recursive: true }); const ben = `${tmp}/ben`; T("Ben knew her before", (await copy(eve.link, [], ben)).code === 0)
  const back = await ferry("restore", code, `${tmp}/eve`, "--stolen", "--data", home), again = await share("eve"), heard = await copy(again.link, [], ben); T("her new key has the same name, and Ben hears about it", back.code === 0 && again.key === eve.key && heard.code === 0, heard.said.trim().split("\n").at(-1))
  const thief = await share("eve", "thief"), fooled = await copy(thief.link, [], ben); T("then whoever has the old key can't answer as her", thief.key === eve.key && fooled.code === 2 && /they've since replaced/.test(fooled.said), fooled.said.trim().split("\n").at(-1))
  const wrote = readFileSync(code, "utf8"), fresh = await ferry("restore", code, `${tmp}/eve`, "--data", `${tmp}/new-data`), third = await new Promise(ok => setTimeout(ok, 1100)) ?? /* a shelf is numbered by the second */ await share("eve", "new"), met = await copy(third.link, [], ben); T("on a new computer she's herself again", fresh.code === 0 && third.key === eve.key && met.code === 0, met.said.trim().split("\n").at(-1))
  writeFileSync(code, wrote.replace(/[0-9A-Z](?=-[^-]*$)/, c => c === "7" ? "8" : "7")); T("a slip of the pen is noticed", (await ferry("restore", code, `${tmp}/eve`, "--data", `${tmp}/new-data`)).code === 2) }

process.exit(bad ? 1 : 0)
