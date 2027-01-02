// Runs the real program the way people would: two homes, one shelf, and then one goes away. node ferry/test.mjs
import { fileURLToPath } from "node:url"
import { shelfActions } from "./mcp-scope.mjs"
import { spawn, spawnSync } from "node:child_process"; import { createHash, randomBytes } from "node:crypto"; import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, utimesSync, writeFileSync, existsSync } from "node:fs"; import { createServer } from "node:http"; import { connect } from "node:net"; import { networkInterfaces, tmpdir } from "node:os"; import { deflateRawSync } from "node:zlib"
import { fromCbz, toCbz } from "../prototype/cbz.mjs"; import { audit, copy, share as shelf, visit } from "../prototype/library.mjs"; import { zip } from "../prototype/onefile.mjs"; import { newKey, pack, sha } from "../prototype/pack.mjs"; import { keyOf, link as invited, near, own } from "./invited.mjs"
const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url)), tmp = mkdtempSync(tmpdir() + "/ferry-"), dir = n => `${tmp}/${n}`, nap = ms => new Promise(r => setTimeout(r, ms))
let bad = 0; const T = (n, ok, x = "") => { bad += !ok; console.log((ok ? "ok   " : "FAIL ") + n + (x ? ` (${x})` : "")) }
const run = (who, ...a) => { const r = spawnSync(FERRY, [...a, "--data", dir(who + "-data")], { encoding: "utf8" }); return { code: r.status, said: r.stdout + r.stderr } }
const share = (who, folder, ...a) => new Promise(ok => { const p = spawn(FERRY, ["share", folder, "--port", "0", "--data", dir(who + "-data"), ...a]); let said = ""; p.stdout.on("data", d => said += d); invited(FERRY, p, folder, dir(who + "-data")).then(link => ok({ link, url: near(link), key: keyOf(link), said, pid: p.pid, off: () => new Promise(d => { p.on("exit", d); p.kill("SIGKILL") }) })) })
const pic = kb => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(kb * 1024)]), tree = d => readdirSync(d, { recursive: true, withFileTypes: true }).filter(e => e.isFile()).map(e => `${e.parentPath}/${e.name}`).sort(), prints = d => tree(d).map(f => f + createHash("sha256").update(readFileSync(f)).digest("hex")).join()

// Ann's folder: plain CBZs, one squeezed, one with a publisher's seal, a folder of pictures, and some nasty things.
const ANN = dir("ann"), credits = pic(40), chapter = n => [...Array.from({ length: n }, (_, i) => [`${i + 1}.png`, pic(60)]), ["credits.png", credits]]; mkdirSync(ANN + "/Night Garden", { recursive: true }); mkdirSync(ANN + "/Paper Fox/Chapter 1", { recursive: true })
for (const n of [1, 2, 10]) writeFileSync(`${ANN}/Night Garden/Chapter ${n}.cbz`, zip(chapter(11)))
for (const [n, b] of chapter(4)) writeFileSync(`${ANN}/Paper Fox/Chapter 1/${n}`, b)
const pub = newKey(), pages = chapter(5).map(([, bytes]) => ({ bytes, type: "image/png", alt: "" })), print = pack(dir("pub"), pub, { title: "../../Low Tide", number: 1, pages, docks: [] }), sealed = readFileSync(`${dir("pub")}/f/${print}`); writeFileSync(`${ANN}/Low Tide.cbz`, toCbz(sealed.toString(), p => readFileSync(`${dir("pub")}/f/${p}`)))
const squeezed = pic(20)
{ const one = squeezed, small = deflateRawSync(one), z = zip([["1.png", one]]), at = 30 + 5, tail = Buffer.from(z.subarray(at + one.length)); for (const [b, o] of [[z, 0], [tail, 2]]) { b.writeUInt16LE(8, o + 8); b.writeUInt32LE(small.length, o + 18) } tail.writeUInt32LE(at + small.length, tail.length - 6); writeFileSync(`${ANN}/Squeezed.cbz`, Buffer.concat([z.subarray(0, at), small, tail])) }
writeFileSync(`${ANN}/broken.cbz`, randomBytes(5000)); writeFileSync(`${ANN}/old.cbr`, "Rar!"); writeFileSync(`${ANN}/page.jpg`, "<script>steal()</script>")
for (const f of tree(ANN)) utimesSync(f, new Date(Date.now() - 1e7), new Date(Date.now() - 1e7))

const before = prints(ANN); let r = run("ann", "look", ANN); T("look finds every work", r.said.startsWith("6 works, 48 pages"), r.said.split("\n")[0]); T("and says what it can't read", /broken\.cbz: not a CBZ/.test(r.said) && /page\.jpg: not a picture/.test(r.said) && /1 file this version/.test(r.said))
r = run("ann", "look", ANN); T("looking again reads nothing", /Read 0 of/.test(r.said))
const ann = await share("ann", ANN, "--name", "Ann's shelf"), list = await visit(ann.url, ann.key); T("the first test programs can open its shelf", list.items.length === 6 && list.name === "Ann's shelf"); T("chapter 2 comes before chapter 10", list.items.filter(i => i.series === "Night Garden").map(i => i.title).join() === "Chapter 1,Chapter 2,Chapter 10")
T("the publisher's own seal is passed on", list.items.some(i => i.from === pub.id && i.release === print)); const got = await copy(dir("node"), list.items); T("they can copy and prove every page", got.pages === 48 && (await Promise.all(list.items.map(i => audit(ann.url, i)))).every(a => a.good === a.asked), "48 pages")

// HEAD must describe the unpacked page exactly, including how GET treats an unusable range.
{
  const folder = dir("head"), file = `${folder}/One.cbz`, archive = readFileSync(`${ANN}/Squeezed.cbz`)
  mkdirSync(folder)
  writeFileSync(file, archive)
  utimesSync(file, 1, 1)
  const server = await share("head", folder)
  const url = new URL(server.url), path = `${url.pathname}/f/${sha(squeezed)}`
  const ask = (method, range) => new Promise((ok, no) => {
    const s = connect(+url.port, "127.0.0.1"), chunks = []
    s.on("data", b => chunks.push(b)).on("error", no).on("end", () => ok(Buffer.concat(chunks)))
    s.end(`${method} ${path} HTTP/1.1\r\nhost: ${url.host}\r\nconnection: close\r\n${range ? `range: bytes=${range}\r\n` : ""}\r\n`)
  })
  const lost = connect(+url.port, "127.0.0.1")
  lost.on("error", () => {}).write(`HEAD ${path} HTTP/1.1\r\nhost: ${url.host}\r\n\r\n`, () => lost.destroy())
  for (const [range, from] of [["", 0], ["37-", 37], [`${squeezed.length}-`, 0], ["bad-", 0]]) {
    const head = await ask("HEAD", range), get = await ask("GET", range)
    T(`HEAD matches GET without the squeezed page (${range || "whole"})`,
      head.toString().startsWith(`HTTP/1.1 ${from ? 206 : 200}`) && head.length === head.indexOf("\r\n\r\n") + 4 &&
      get.equals(Buffer.concat([head, squeezed.subarray(from)])))
  }
  for (const [why, change] of [
    ["changed at the same length", () => writeFileSync(file, Buffer.alloc(archive.length))],
    ["truncated", () => writeFileSync(file, archive.subarray(0, 40))],
    ["gone", () => rmSync(file)],
  ]) {
    change()
    const head = await ask("HEAD")
    T(`HEAD and GET refuse a page that's ${why}`, head.toString().startsWith("HTTP/1.1 404") && head.equals(await ask("GET")))
  }
  await server.off()
}

// Agents. The reviewed shelf subset uses the same actions as the command line.
const agent = (who, folder, asks) => { const r = spawnSync(FERRY, ["mcp", "--full", folder, "--data", dir(who + "-data")], { encoding: "utf8", input: asks.map(([method, params], id) => JSON.stringify({ jsonrpc: "2.0", id, method, params: { ...params, _meta: { "io.modelcontextprotocol/protocolVersion": "2026-07-28" } } })).join("\n") + "\n" }); return r.stdout.trim().split("\n").map(l => JSON.parse(l)) }
{ const steady = ({ bytes_free, last_check, ...o }) => JSON.stringify(o), json = (...a) => JSON.parse(run("ann", ...a, "--json").said), calls = [["look", {}], ["state", {}], ["shelf", { most: 2 }], ["series", {}], ["news", {}], ["check", {}]]
  const [found, tools, ...said] = agent("ann", ANN, [["server/discover"], ["tools/list"], ...calls.map(([name, args]) => ["tools/call", { name, arguments: args }])]), names = tools.result.tools.map(t => t.name), help = run("ann", "help").said
  T("MCP offers exactly the reviewed shelf actions", found.result.supportedVersions[0] === "2026-07-28" && names.slice().sort().join() === shelfActions.join() && names.every(n => new RegExp(`^  ${n}\\b`, "m").test(help)), names.join(" "))
  { const keys = ["pair", "join", "spare", "restore", "invite", "password", "public", "private", "connect", "disconnect", "server-progress", "server-page", "server-sharing", "mihon", "approve"], tried = agent("ann", ANN, [["pair", {}], ["join", { link: "ferry://127.0.0.1:1/?pair=x#y" }], ["spare", { to: `${tmp}/code` }], ["restore", { from: `${tmp}/code` }], ["invite", { name: "Ben" }], ["password", { name: "Kobo" }], ["public", {}], ["private", { series: "00", off: true }], ["connect", { address: "http://127.0.0.1:1" }], ["disconnect", { server: "Komga" }], ["server-progress", { at: "Komga", book: "x", send: true }], ["server-page", { at: "Komga", book: "x", to: "page" }], ["server-sharing", { server: "Komga", share: true }], ["mihon", { resume: "none" }], ["approve", { undo: true }]].map(([name, args]) => ["tools/call", { name, arguments: args }]))
    T("but an agent is never given what proves it's you", keys.every((k, i) => !names.includes(k) && new RegExp(`^  ${k}\\b`, "m").test(help) && tried[i].error?.code === -32602 && tried[i].error.message.includes(`ferry ${k}`)) && !existsSync(`${tmp}/code`)) }
  T("and give the same answers", calls.every(([name, args], i) => steady(said[i].result.structuredContent) === steady(json(name, ANN, ...Object.entries(args).flatMap(([k, v]) => ["--" + k, String(v)]))))); const next = json("shelf", ANN, "--most", "2").next; { const all = json("series", ANN).series, night = all.find(s => s.title === "Night Garden"); T("chapters in one folder are one series, and a work on its own is a series too", all.length === 4 && night.works === 3 && json("shelf", ANN, "--series", night.id).works.length === 3 && all.every(s => s.cover && s.works), all.map(s => `${s.title} ${s.works}`).join(", ")) }
  { const nosy = dir("nosy"), info = '<ComicInfo><Series>夜の庭</Series><Writer>Ann Lee</Writer></ComicInfo>'; mkdirSync(nosy); writeFileSync(`${nosy}/Night Garden.cbz`, zip([...chapter(2), ["ComicInfo.xml", Buffer.from(info)]])); writeFileSync(`${nosy}/Low Tide.cbz`, zip(chapter(1)))
    const find = words => JSON.parse(run("nosy", "find", words, nosy, "--json").said); run("nosy", "look", nosy); const got = ["garden", "庭", "ann", "nihgt gardn", "zzz"].map(find), said = agent("nosy", nosy, [["tools/call", { name: "find", arguments: { words: "庭" } }]])[0].result.structuredContent
    T("a comic is found by any part of its name, who made it, or a slip of the finger", got.map(g => g.series.map(s => s.title + s.matched.kind)).join() === "Night Gardenseries,Night Gardenalso,Night Gardenperson,Night Gardenseries," && got[3].guess && !got[0].guess && JSON.stringify(said) === JSON.stringify(got[1]))
    T("a close match names the actual spelling and leaves direct matches alone", run("nosy", "find", "nihgt gardn", nosy).said.startsWith("Closest match for “nihgt gardn” is “Night Garden”.") && !run("nosy", "find", "garden", nosy).said.includes("Closest match")) }
  { const J = (...x) => JSON.parse(run("ann", ...x, ANN, "--json").said), night = J("series").series.find(s => s.title === "Night Garden"), of = () => J("shelf", "--series", night.id).works, [c1] = of(); run("ann", "read", c1.release, ANN, "--page", "3"); const now = J("reading").series, p = J("pages", c1.release); run("ann", "mark", c1.release, ANN)
    T("your place is remembered, and what's next is known", now.length === 1 && now[0].now.page === 3 && p.page === 3 && p.before === null && p.after.title === "Chapter 2"); run("ann", "read", c1.release, ANN); const later = J("about", night.id); T("finishing one opens the next", later.read === 1 && later.now.title === "Chapter 2" && J("marks").marks[0].page === 3)
    run("ann", "turn", night.id, "rtl", ANN); T("you can choose which way it reads", J("pages", c1.release).way === "rtl" && J("shelf", "--series", night.id, "--words", "10").works.map(w => w.title).join() === "Chapter 10"); run("ann", "turn", night.id, "auto", ANN); run("ann", "read", c1.release, ANN, "--off"); T("and forget it all", J("reading").series.length === 0 && J("about", night.id).read === 0) }
  { const many = dir("many"), J = (...x) => JSON.parse(run("many", ...x, many, "--json").said); mkdirSync(many + "/Low Tide/Volume 1", { recursive: true }); for (const n of ["Volume 1/Chapter 1", "Chapter 2 - Salt [Moth]", "Lantern_Ch.2", "Ch.2 [Lantern] [es]", "Ch.5 [Lantern]"]) writeFileSync(`${many}/Low Tide/${n}.cbz`, zip(chapter(2))); run("many", "look", many)
    const [tide] = J("series").series, list = () => J("shelf", "--series", tide.id).works, all = list(); T("every edition of a chapter is listed as one, and what's missing is counted", tide.works === 5 && tide.chapters === 3 && all.map(w => `${w.label}${w.name} ${w.volume ?? "-"} ${w.others.length} ${w.missing}`).join() === "Chapter 1 1 0 0,Chapter 2Salt - 2 0,Chapter 5 - 0 2", all.map(w => w.label).join(", "))
    run("many", "stay", tide.id, "--maker", "Lantern", many); T("and it opens the one by whoever you chose to stay with", list()[1].maker === "Lantern" && J("about", tide.id).maker === "Lantern" && J("pages", list()[1].release).after.missing === 2 && run("many", "stay", tide.id, "--maker", "Nobody", many).code === 2) }
  T("a shelf is listed a screen at a time", json("shelf", ANN, "--most", "50", "--after", next).works.length === 4)
  const [unknown, odd, older] = agent("ann", ANN, [["tools/call", { name: "delete" }], ["tools/call", { name: "look", arguments: { folder: "/" } }], ["events/poll", { name: "nothing" }]]); T("an agent can't invent an action or leave its folder", [unknown, odd].every(x => x.error.code === -32602) && older.error.code === -32023)
  const zed = dir("zed"); mkdirSync(zed); const put = n => { writeFileSync(`${zed}/${n}.cbz`, zip(chapter(2))); run("zed", "look", zed) }; put("One"); const poll = cursor => agent("zed", zed, [["events/poll", { name: "work.added", cursor }]])[0].result, start = poll(null); put("Two"); const later = poll(start.cursor), after = poll(later.cursor)
  T("an agent hears about new work once, and only what's new", !start.events.length && later.events.length === 1 && later.events[0].data.title === "Two" && !after.events.length) }

// Strangers.
const raw = (text, wait = 1500) => new Promise(ok => { const s = connect(+new URL(ann.url).port, "127.0.0.1"); let out = ""; s.on("data", d => out += d); s.on("close", () => ok(out)); s.on("error", () => ok(out)); s.write(text); setTimeout(() => s.destroy(), wait) }), h = "\r\nhost: localhost\r\n\r\n"
const codes = await Promise.all([`GET /../../etc/passwd HTTP/1.1${h}`, `GET /f/${"0".repeat(64)} HTTP/1.1${h}`, "GET /who HTTP/1.1\r\nhost: evil.example\r\n\r\n", `POST / HTTP/1.1${h}`, "GET / HTTP/1.1\r\nx: " + "a".repeat(20000), "\0\xff\xfe\r\n\r\n"].map(x => raw(x))); T("strange requests from this computer hear what any stranger does", codes.every(c => c === codes[0] && c.startsWith("HTTP/1.1 404")), codes.map(c => c.slice(9, 12)).join(" "))
const memory = () => +spawnSync("ps", ["-o", "rss=", "-p", ann.pid], { encoding: "utf8" }).stdout / 1024, calm = memory(), flood = Array.from({ length: 600 }, () => { const s = connect(+new URL(ann.url).port, "127.0.0.1"); s.on("error", () => {}); s.resume(); s.write("GET /"); return s }); const left = () => flood.filter(s => !s.destroyed && s.readyState === "open").length; await nap(1200); const busy = memory(); for (let n = 0; n < 25 && left() > 32; n++) await nap(200); const open = left(); /* It hangs up on anybody after 10 seconds, so this stops well before that. */ T("600 silent connections from one address get at most 32 places", open > 0 && open <= 32, `${open} open, ${calm.toFixed(0)} MB before, ${busy.toFixed(0)} MB during`); flood.forEach(s => s.destroy()); await nap(300); T("and it answers straight after", (await visit(ann.url, ann.key)).items.length === 6)

// A website somebody else runs. Its page asks from a visitor's browser, which says so and keeps back whatever it isn't let have.
{ const site = "https://reader.example", mine = new URL(ann.url).pathname, ask = async (path, origin = site) => { const s = await raw(`GET ${path} HTTP/1.1\r\nhost: localhost\r\n${origin && `origin: ${origin}\r\n`}connection: close\r\n\r\n`); return { ok: s.startsWith("HTTP/1.1 200"), open: /^access-control-allow-origin: (.*)\r$/m.exec(s)?.[1] ?? null } }, note = `/by/${ann.key}.json`
  const first = await ask(mine + note), let_in = JSON.parse(run("ann", "allow", site, ANN, "--json").said), lent = new URL(let_in.links[0]).pathname.slice(0, -1)
  const [now, other, state, works, bare, silent] = await Promise.all([ask(lent + note), ask(lent + note, "https://other.example"), ask(lent + "/state"), ask(lent + "/works"), ask(note), ask(lent + note, "")]), named = JSON.parse(run("ann", "sites", ANN, "--json").said).sites; run("ann", "allow", site, ANN, "--off"); const last = await ask(lent + note)
  T("no website can read a ferry until its owner lets it, and changing your mind works at once", first.open === null && now.open === site && !other.ok && !last.ok && named.join() === site); T("and it never sees what's only the owner's", now.ok && !state.ok && !works.ok); T("its link works for nobody else, and its name isn't enough without the link", lent !== mine && !bare.ok && !silent.ok)
  const put = (origin, host = "localhost") => raw(`PUT ${mine}/places HTTP/1.1\r\nhost: ${host}\r\n${origin}content-length: 2\r\nconnection: close\r\n\r\n{}`), tries = await Promise.all([put(`origin: ${site}\r\n`), put("origin: null\r\n"), put("", "evil.example"), put("")]), long = await raw(`PUT ${mine}/places HTTP/1.1\r\nhost: localhost\r\ncontent-length: 99999\r\n\r\n`)
  T("no website can change where you are, and nonsense changes nothing", tries.every(t => t.startsWith("HTTP/1.1 404")) && long.startsWith("HTTP/1.1 404"), tries.map(t => t.slice(9, 12)).join(" ")); T("an address that isn't a website's is refused", run("ann", "allow", "reader.example/x", ANN).code === 2) }

// Ben copies it. First with no room, then while being killed again and again.
const BEN = dir("ben"); mkdirSync(BEN); r = run("ben", "copy", ann.link, BEN, "--keep-free", "9999999"); T("with no room it says so and writes nothing", r.code === 2 && /Nothing was changed/.test(r.said) && !tree(BEN).length)
r = run("ben", "copy", ann.link.replace(/#./, "#" + (ann.key[0] === "A" ? "B" : "A")), BEN); T("with the wrong key it copies nothing", r.code === 2 && !tree(BEN).length)
let kills = 0, checked = 0, whole = true
const visible = () => tree(BEN).filter(f => f.endsWith(".cbz"))
for (let i = 0; i < 30; i++) {
  const beforeCopy = visible().length
  const p = spawn(FERRY, ["copy", ann.link, BEN, "--keep-free", "0", "--data", dir("ben-data")])
  const done = new Promise(ok => p.on("close", (_, signal) => ok(signal)))
  // Watch the first archive land. Stopping before startup proves nothing about publication.
  const end = Date.now() + 10000
  let progress = beforeCopy
  while (p.exitCode === null && progress === beforeCopy && Date.now() < end) {
    // A completed chapter can remove its staging directory during readdir.
    try { progress = visible().length } catch (e) { if (e.code !== "ENOENT") throw e }
    if (progress === beforeCopy) await nap(1)
  }
  if (p.exitCode === null) p.kill("SIGKILL")
  const signal = await done
  if (signal === "SIGKILL" && progress > beforeCopy && progress < 6) kills++
  for (const f of visible()) {
    checked++
    try { const c = await fromCbz(readFileSync(f)); if (!c.release || c.missing !== 0) whole = false }
    catch { whole = false }
  }
  if (i % 6 === 5) { rmSync(BEN, { recursive: true }); mkdirSync(BEN) }
}
r = run("ben", "copy", ann.link, BEN, "--keep-free", "0"); T(`killed ${kills} times while copying, no half-finished CBZ was ever visible`, kills > 0 && checked > 0 && whole); T("run once more, it finishes and cleans up", r.code === 0 && tree(BEN).length === 6 && tree(BEN).every(f => f.endsWith(".cbz")), r.said.trim().split("\n").at(-1)); T("a page used in many chapters is fetched once", /164 KB already here/.test(r.said)); T("a name like ../../ stays inside the folder", existsSync(`${BEN}/Low Tide/Low Tide.cbz`))
T("copying again fetches nothing", /Copied 0 works.*6 works you already had/.test(run("ben", "copy", ann.link, BEN).said)); T("Ann's files were never changed", prints(ANN) === before)

// A publisher signs a program and calls it a picture. The signature is real. The claim isn't.
{ const bad = dir("bad"), rel = pack(bad, pub, { title: "Free comic", number: 2, pages: [{ bytes: Buffer.from("#!/bin/sh\necho hello"), type: "image/png", alt: "" }], docks: [] }); shelf(bad, pub, { name: "Bad", number: 1, items: [{ from: pub.id, title: "Free comic", release: rel }] })
  const s = createServer((q, a) => { try { const b = readFileSync(bad + q.url); a.setHeader("content-length", b.length); a.end(b) } catch { a.writeHead(404, { "content-length": 0 }).end() } }); await new Promise(ok => s.listen(0, "127.0.0.1", ok)); mkdirSync(dir("dan"))
  const p = spawn(FERRY, ["copy", `http://127.0.0.1:${s.address().port}/?plain#${pub.id}`, dir("dan"), "--keep-free", "0", "--data", dir("dan-data")]); let said = ""; p.stderr.on("data", d => said += d); const code = await new Promise(ok => p.on("close", ok)); T("a program signed as a picture is refused, and nothing is left behind", code === 2 && /says it's a picture and it isn't/.test(said) && !tree(dir("dan")).length); s.close(); s.closeAllConnections() }

// Sharing on the network. The owner can see who's reading, and stop it at once. This computer is its own guest here, through its network address.
{ const lan = Object.values(networkInterfaces()).flat().find(a => a.family === "IPv4" && !a.internal)?.address, net = await share("ann", ANN, "--network"), shut = await fetch(`http://${lan}:${new URL(net.link).port}/`).then(a => a.status), _open = run("ann", "public", ANN), near = own(net.said), port = new URL(near).port, far = `http://${lan}:${port}`, state = () => JSON.parse(run("ann", "state", ANN, "--json").said), works = () => JSON.parse(run("ann", "shelf", ANN, "--json").said).works
  const work = works().find(w => w.title.endsWith("Low Tide")), page = JSON.parse(run("ann", "pages", work.release, ANN, "--json").said), get = async (at, path) => { const a = await fetch(at + path); await a.arrayBuffer(); return a.status }
  const before = state().sending_to; await get(near, `/f/${page.pages[0].print}`); const after = state().sending_to; T("reading your own shelf isn't sharing", after <= before, `${before} before, ${after} after`); const got = await get(far, `/f/${page.pages[0].print}`), s = state(); T("the owner sees who's being sent what", got === 200 && s.sending_to === 1 && works().filter(w => w.sending).map(w => w.title).join() .endsWith("Low Tide"))
  T("nobody uninvited gets anything, until you say it's public", shut === 404); T("a guest can't see the owner's view", await get(far, "/works") === 404 && await get(near, "/works") === 200); run("ann", "pause", ANN); const stopped = await get(far, `/f/${page.pages[1].print}`), mine = await get(near, `/f/${page.pages[1].print}`); run("ann", "pause", ANN, "--off"); T("pause stops everybody else at once, and not you", stopped === 503 && mine === 200 && await get(far, `/f/${page.pages[1].print}`) === 200)
  // The most it may send in a day. Set small enough to reach, by hand, because nobody needs a limit of a few KB.
  { const { DatabaseSync } = await import("node:sqlite"), set = n => { const d = new DatabaseSync(`${dir("ann-data")}/yours.db`); d.prepare("update choice set value = ? where name = 'limit'").run(String(n)); d.close() }, day = () => JSON.parse(run("ann", "limit", ANN, "--json").said), path = `/f/${page.pages[1].print}`, had = day()
    T("it counts what it sent today", had.sent_today > 0 && had.limit === null); run("ann", "limit", ANN, "--gigabytes", "20"); T("a limit can be set", day().limit === 20e9 && await get(far, path) === 200); await nap(1100); await get(far, path); const now = day().sent_today; T("and today isn't forgotten", now > had.sent_today)
    set(now + 1000); const over = await get(far, path), own = await get(near, path); T("at the limit it stops for everybody else, and not for you", over === 503 && own === 200); T("nothing more was sent", day().sent_today <= now + 1000); run("ann", "limit", ANN, "--off"); T("and it carries on when you lift it", await get(far, path) === 200 && day().limit === null) }
  T("pages know which of them go side by side", page.rows.join() === "2,2,2"); run("ann", "public", ANN, "--off"); T("and that ends when you say so", await get(far, "/") === 404); await net.off(); for (const quiet = Date.now() + 8000; Date.now() < quiet && state().sending_to;) await nap(200); T("and when nobody's reading, it says so", state().sending_to === 0) }

// Ann switches off.
// Ben's copies are his alone until he shares them.
for (const { id } of JSON.parse(run("ben", "shown", BEN, "--json").said).private) run("ben", "private", id, BEN, "--off")
await ann.off(); const ben = await share("ben", BEN), theirs = await visit(ben.url, ben.key), all = await copy(dir("cat"), theirs.items); T("Ann is gone and Ben's copy opens everything", all.pages === 48 && theirs.items.every(i => list.items.some(x => x.release === i.release && x.from === i.from)), "48 pages, same seals"); await ben.off()

// A disk goes bad: the bytes change, but nobody edited the file.
const { DatabaseSync } = await import("node:sqlite"), f = `${BEN}/Low Tide/Low Tide.cbz`, b = readFileSync(f), at = b.lastIndexOf("PK\x03\x04", 3000, "latin1"), hurt = b.toString("latin1", at + 30, at + 30 + b.readUInt16LE(at + 26)); b[3000] ^= 1; /* pages are kept in the order they arrived */ writeFileSync(f, b); const s = statSync(f, { bigint: true }), db = new DatabaseSync(`${dir("ben-data")}/${readdirSync(dir("ben-data")).find(x => /^[0-9a-f]+-.*\.db$/.test(x))}`); db.prepare("update file set size = ?, changed = ?, touched = ?, inode = ? where cast(path as text) = 'Low Tide/Low Tide.cbz'").run(s.size, s.mtimeNs, s.ctimeNs, s.ino); db.close()
r = run("ben", "check", BEN); T("check finds one changed bit", r.code === 1 && r.said.includes(`Low Tide/Low Tide.cbz: damaged on the disk (${hurt})`), r.said.trim().replaceAll("\n", " / ")); T("and keeps saying so", run("ben", "check", BEN).code === 1); T("the owner still sees it without reading anything", (j => j.troubles.some(t => t.file === "Low Tide/Low Tide.cbz" && t.why.includes(hurt)) && j.last_check > 0)(JSON.parse(run("ben", "state", BEN, "--json").said))); T("a good folder passes", run("ann", "check", ANN).code === 0)

// Mending it. With nobody to ask, nothing is touched. Then Ann comes back.
{ const hurtFile = sha(readFileSync(f)); r = run("ben", "repair", BEN); T("with nobody to ask, a damaged file isn't touched", r.code === 1 && /wasn't touched/.test(r.said) && sha(readFileSync(f)) === hurtFile, r.said.trim().split("\n").at(-1).trim())
  const back = await share("ann", ANN); let kills = 0, whole = true; for (let i = 0; i < 25; i++) { const p = spawn(FERRY, ["repair", BEN, "--from", back.link, "--keep-free", "0", "--data", dir("ben-data")]), done = new Promise(d => p.on("exit", d)); await nap(2 + i % 12); if (p.exitCode === null) { p.kill("SIGKILL"); kills++ } await done; const now = readFileSync(f); if (sha(now) !== hurtFile) { const c = await fromCbz(now); whole &&= !!c.release && c.missing === 0; break } }
  r = run("ben", "repair", BEN, "--from", back.link, "--keep-free", "0"); const c = await fromCbz(readFileSync(f)); T(`killed ${kills} times while mending, the file was always the old one or a whole new one`, whole && c.release && c.missing === 0); T("then every page is right, and the publisher's seal is still on it", run("ben", "check", BEN).code === 0 && tree(BEN).every(f => f.endsWith(".cbz")))
  // The list at the end of a CBZ breaks, and one page of it. The pages are still where they were, and one is in another chapter too.
  const g = `${ANN}/Night Garden/Chapter 2.cbz`, was = readFileSync(g), torn = Buffer.from(was); torn.fill(0, was.length - 300); const spoil = (file, bytes) => { writeFileSync(file, bytes); const s = statSync(file, { bigint: true }), d = new DatabaseSync(`${dir("ann-data")}/${readdirSync(dir("ann-data")).find(x => /^[0-9a-f]+-.*\.db$/.test(x))}`); d.prepare("update file set size = ?, changed = ?, touched = ?, inode = ? where cast(path as text) = ?").run(s.size, s.mtimeNs, s.ctimeNs, s.ino, file.slice(ANN.length + 1)); d.close() }
  await back.off(); torn[was.indexOf(credits) + 100] ^= 1; spoil(g, torn); T("a CBZ that won't open any more is noticed", run("ann", "check", ANN).code === 1); r = run("ann", "repair", ANN); T("and it's mended from this disk alone", r.code === 0 && /0 pages came from/.test(r.said) && run("ann", "check", ANN).code === 0, r.said.trim().split("\n").at(-1))
  const evil = createServer((q, a) => a.end(pic(60))); await new Promise(ok => evil.listen(0, "127.0.0.1", ok)); const one = `${ANN}/Night Garden/Chapter 10.cbz`, bad = Buffer.from(readFileSync(one)); bad[5000] ^= 1; spoil(one, bad); run("ann", "check", ANN); const p = spawn(FERRY, ["repair", ANN, "--from", `http://127.0.0.1:${evil.address().port}/?plain#${ann.key}`, "--data", dir("ann-data")]), code = await new Promise(ok => p.on("exit", ok)); T("a wrong page from a stranger is never saved", code === 1 && sha(readFileSync(one)) === sha(bad)); evil.close(); evil.closeAllConnections() }
rmSync(tmp, { recursive: true }); process.exit(bad ? 1 : 0)
