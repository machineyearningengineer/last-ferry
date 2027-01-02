// Breaks a copy in every way we can think of, and checks that it carries on from the same byte. node ferry/arrive.test.mjs
import { fileURLToPath } from "node:url"
import { spawn } from "node:child_process"
import { createHash, randomBytes } from "node:crypto"
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import { createServer as privateServer } from "node:https"
import { tmpdir } from "node:os"
import { fromCbz } from "../prototype/cbz.mjs"
import { share as shelf } from "../prototype/library.mjs"
import { newKey, pack, seal, sha } from "../prototype/pack.mjs"
import { certificate } from "./certificate.mjs"
import { own } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-arrive-"), nap = ms => new Promise(r => setTimeout(r, ms))
let bad = 0
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok   " : "FAIL "}${name}${more && ` (${more})`}`) }
const until = async (what, ms = 15000) => { for (const end = Date.now() + ms; Date.now() < end; await nap(5)) { const got = await what(); if (got) return got } throw Error("it never happened") }

// Two chapters of four pages, 400 KB each, from somebody whose line we control.
const picture = () => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(400_000)])
const key = newKey(), dock = tmp + "/dock"
const chapters = [1, 2].map(n => {
  const pages = Array.from({ length: 4 }, picture)
  return { title: `Chapter ${n}`, pages, prints: pages.map(p => createHash("sha256").update(p).digest("hex")), release: pack(dock, key, { title: `Chapter ${n}`, number: n, pages: pages.map(bytes => ({ bytes, type: "image/png", alt: "" })), docks: [] }) }
})
shelf(dock, key, { name: "Ann", number: 1, items: chapters.map(c => ({ from: key.id, title: c.title, series: "Blue Hour", release: c.release })) })

/** Serves the dock. `line` decides what happens to each page: how many bytes to send before hanging up, and how fast. */
async function serve(line = () => ({}), at = dock, have, privateLine = false) {
  const asked = [], requests = [], s = privateLine ? privateServer(certificate) : createServer()
  s.on("request", async (q, a) => {
    if (q.url === "/line") {
      const line = sha(q.socket.exportKeyingMaterial(32, "EXPORTER-Channel-Binding", Buffer.alloc(0)))
      const proof = seal(key, { kind: "line", by: key.id, line })
      return a.writeHead(200, { "content-length": proof.length }).end(proof)
    }
    requests.push(q.url)
    if (have && q.url.startsWith("/have/")) return a.writeHead(200, { "content-length": have.length }).end(have)
    let b; try { b = readFileSync(at + q.url) } catch { return a.writeHead(404, { "content-length": 0 }).end() }
    const from = Number(/bytes=(\d+)-/.exec(q.headers.range ?? "")?.[1] ?? 0), page = q.url.startsWith("/f/") && b[0] !== 123 /* lists always arrive */
    const { gate, cut = Infinity, slow = 0, whole = false, lie = false, silent = 0, before = 0, pause = 0, reject = false } = page ? s.line(q.url.slice(3), from) : {}
    if (page) {
      const request = { print: q.url.slice(3), from, start: performance.now(), end: Infinity }
      asked.push(request)
      a.once("finish", () => { request.end = performance.now() })
      a.once("close", () => { request.end = Math.min(request.end, performance.now()) })
    }
    if (gate) await gate
    if (from && reject) return a.writeHead(416, { "content-length": 0 }).end()
    if (before) await nap(before)
    const start = whole ? 0 : from, rest = Buffer.from(b.subarray(start)); if (lie) rest[rest.length - 1] ^= 1
    a.writeHead(start ? 206 : 200, { "content-length": rest.length, ...(start && { "content-range": `bytes ${start}-${b.length - 1}/${b.length}` }) })
    if (silent) { a.flushHeaders(); await nap(silent) }
    for (let i = 0; i < rest.length && !a.destroyed; i += 20_000) {
      if (i >= cut) { await nap(20); return a.destroy() }
      a.write(rest.subarray(i, i + 20_000)); if (slow) await nap(slow)
      if (!i && pause) await nap(pause)
    }
    a.end()
  })
  s.line = line; await new Promise(ok => s.listen(0, "127.0.0.1", ok))
  return { asked, requests, link: `http://127.0.0.1:${s.address().port}/${privateLine ? "" : "?plain"}#${key.id}`, line: l => { s.line = l }, off: () => { s.close(); s.closeAllConnections() } }
}
const home = name => {
  const folder = `${tmp}/${name}`, data = `${tmp}/${name}-data`, all = a => [a[0], ...a.slice(1), folder, "--data", data, "--json"]; mkdirSync(folder)
  const read = r => { try { return JSON.parse(r) } catch { return null } }
  return {
    folder, data,
    run(...a) { return this.start(...a).done },
    start: (...a) => { const p = spawn(FERRY, all(a)); let out = "", err = ""; p.stdout.on("data", d => out += d); p.stderr.on("data", d => err += d); p.done = new Promise(ok => p.on("close", code => ok({ code, said: err, ...read(out) }))); return p },
    parts: () => { try { return readdirSync(`${folder}/.ferry-coming/pages`).map(f => ({ print: f.slice(0, 64), part: f.endsWith(".part"), size: statSync(`${folder}/.ferry-coming/pages/${f}`).size })) } catch { return [] } },
    left: () => existsSync(`${folder}/.ferry-coming`),
    right: async () => { for (const c of chapters) { const b = await fromCbz(readFileSync(`${folder}/Blue Hour/${c.title}.cbz`)); if (b.release?.print !== c.release || b.missing) return false } return true }
  }
}

// A best-effort cover must survive both a broken connection and a bad answer.
for (const privateLine of [true, false]) {
  const way = privateLine ? "private" : "plain", s = await serve(undefined, dock, undefined, privateLine)
  try {
    for (const fault of ["healthy", "dropped", "corrupt"]) {
      const h = home(way + fault), cover = chapters[0].prints[0], file = h.folder + "/.ferry-coming/pages/" + cover
      const sync = async () => {
        s.asked.length = s.requests.length = 0
        const result = await h.run("copy", s.link, "--opened", "--keep-free", "0")
        T(way + " " + fault + " lists the shelf", result.code === 0, result.said)
      }
      s.line((_, from) => ({ cut: fault === "dropped" ? 160000 - from : Infinity, lie: fault === "corrupt" }))
      await sync()
      if (fault !== "healthy") {
        const kept = fault === "dropped" ? 160000 : 0
        T(way + " " + fault + " leaves only resumable bytes", !existsSync(file) && statSync(file + ".part", { throwIfNoEntry: false })?.size === kept)
        s.line(() => ({}))
        await sync()
        T(way + " retries only the missing cover", s.requests.length === 2 && s.asked.length === 1 && s.asked[0].print === cover && s.asked[0].from === kept, JSON.stringify(s.asked))
      }
      T(way + " " + fault + " has the exact picture", existsSync(file) && readFileSync(file).equals(chapters[0].pages[0]) && !existsSync(file + ".part"))
      await sync()
      T(way + " " + fault + " asks only for the latest list", s.requests.length === 1 && s.requests[0].startsWith("/by/"))
    }
  } finally { s.off() }
}

// The lists were committed, but the process never got to record the outcome of the first cover.
{
  const h = home("stop-cover"), s = await serve()
  try {
    const args = ["copy", s.link, "--opened", "--keep-free", "0"]
    const child = h.start(...args)
    s.line(() => { child.kill("SIGKILL"); return { cut: 0 } })
    const stopped = await child.done
    s.line(() => ({})); s.asked.length = 0
    const retry = await h.run(...args)
    T("a stop before recording the cover recovers from the saved lists", stopped.code === null && retry.code === 0 && retry.queued === 0 && s.asked.length === 1 && s.asked[0].print === chapters[0].prints[0])
  } finally { s.off() }
}

// A second source lists the very same release. Only the source of the waiting note may hear the retry.
{
  const h = home("source-cover"), other = newKey(), at = tmp + "/other-cover", s = await serve(() => ({ lie: true }), at)
  const item = { from: key.id, title: chapters[0].title, series: "Blue Hour", release: chapters[0].release }
  const sync = who => h.run("copy", s.link.replace(key.id, who.id), "--opened", "--keep-free", "0")
  try {
    for (const who of [key, other]) shelf(at, who, { name: "Shared", number: 1, items: [item] })
    for (const print of [item.release, chapters[0].prints[0]]) writeFileSync(at + "/f/" + print, readFileSync(dock + "/f/" + print))
    const first = await sync(key), attempts = s.asked.length
    s.line(() => ({})); s.asked.length = 0
    const second = await sync(other)
    T("a matching release from another source cannot take over the retry", first.code === 0 && attempts > 0 && second.code === 0 && !s.asked.length)
    shelf(at, key, { name: "Shared", number: 2, items: [] })
    const removed = await sync(key), again = await sync(key)
    T("removing a pending release forgets the retry", removed.code === 0 && again.code === 0 && !s.asked.length && !existsSync(h.folder + "/.ferry-coming/" + item.release))
  } finally { s.off() }
}

// The first chapter fails. Finishing the other one gives it another turn.
for (const recovers of [true, false]) {
  let tries = 0
  const s = await serve(print => ({ lie: print === chapters[0].prints[0] && (++tries === 1 || !recovers) }))
  const h = home(recovers ? "retry" : "partial"), r = await h.run("copy", s.link, "--keep-free", "0")
  if (recovers) T("a retry that finishes both chapters clears the earlier error", tries === 2 && r.code === 0 && r.copied === 2 && r.left === 0 && await h.right(), r.said)
  else T("a chapter still missing after the retry stays an error", tries === 2 && r.code === 2 && /changed on the way/.test(r.said) && (await h.run("coming")).coming.length === 1 && existsSync(h.folder + "/Blue Hour/Chapter 2.cbz"))
  s.off()
}

// A signed list can promise a picture that isn't one. Dropping it mustn't look like success.
{ const at = tmp + "/false", pages = [Buffer.from("no picture"), picture()]
  const items = pages.map((bytes, number) => {
    const title = `Part ${number}`, release = pack(at, key, { title, number: number + 1, pages: [{ bytes, type: "image/png", alt: "" }], docks: [] })
    return { title, release, from: key.id, series: "False" }
  })
  shelf(at, key, { name: "False", number: 1, items })
  const s = await serve(() => ({}), at), h = home("dropped"), r = await h.run("copy", s.link, "--keep-free", "0")
  T("a discarded false list still reports its error after another chapter arrives", r.code === 2 && /picture/.test(r.said) && !h.left() && existsSync(h.folder + "/False/Part 1.cbz"), r.said)
  s.off() }

// The line drops in the middle of every page, again and again.
{ const s = await serve((_, from) => ({ cut: from < 300_000 ? 100_000 : Infinity })), h = home("drops"), r = await h.run("copy", s.link, "--keep-free", "0")
  T("a line that drops in the middle of every page still finishes", r.code === 0 && await h.right(), r.said)
  const exact = chapters.flatMap(c => c.prints).every(print =>
    s.asked.filter(a => a.print === print).map(a => a.from).join() === "0,100000,200000,300000")
  T("each time it carries on from the same byte", exact && s.asked.length === 32, `${s.asked.length} requests for 8 pages`)
  T("nothing is left behind", !h.left()); s.off() }

// The plug is pulled in the middle of a page. Another run carries on from there.
{ const s = await serve(() => ({ slow: 15 })), h = home("killed"), p = h.start("copy", s.link, "--keep-free", "0")
  await until(() => h.parts().some(x => x.part && x.size > 60_000)); p.kill("SIGKILL"); await p.done
  const had = h.parts().filter(x => x.part && x.size > 0); s.line(() => ({})); s.asked.length = 0
  const c = (await h.run("coming")).coming; T("what was arriving is still known", c?.length === 1 && c[0].pages === 4 && c[0].after === 1 && !c[0].paused)
  const r = await h.run("resume", "--keep-free", "0")
  T("killed halfway through a page, it carries on from the byte it reached", r.code === 0 && had.length > 0 && had.every(x => s.asked.some(a => a.print === x.print && a.from === x.size)) && await h.right(), had.map(x => x.size).join(", "))
  T("and forgets the queue when it's done", !h.left() && (await h.run("coming")).coming.length === 0); s.off() }

// Removed from all your devices in the middle of a page, and then brought back.
{ const s = await serve(() => ({ slow: 15 })), h = home("unwanted"), p = h.start("copy", s.link, "--keep-free", "0")
  await until(() => h.parts().some(x => x.part && x.size > 60_000)); const r = await h.run("remove", chapters[0].release, "--everywhere"); s.line(() => ({})); await p.done
  T("a chapter you remove while it's arriving never lands", r.removed === 1 && !existsSync(`${h.folder}/Blue Hour/Chapter 1.cbz`) && existsSync(`${h.folder}/Blue Hour/Chapter 2.cbz`) && (await h.run("removed")).removed[0].title === "Chapter 1")
  await h.run("undo", r.id); const c = (await h.run("coming")).coming; await h.run("resume", "--keep-free", "0"); T("and arrives after all if you change your mind", c.length === 1 && await h.right() && !h.left()); s.off() }

// Paused from another program, in the middle of a page.
{ const s = await serve(() => ({ slow: 15 })), h = home("paused"), p = h.start("copy", s.link, "--keep-free", "0")
  await until(() => h.parts().some(x => x.part && x.size > 60_000)); const from = Date.now(), n = (await h.run("hold")).paused, r = await p.done
  T("another program can pause it", n === 2 && r.code === 0 && r.left === 2 && r.copied === 0, `${Date.now() - from} ms`)
  const before = s.asked.length, kept = h.parts(); await nap(200); T("nothing is asked for while it's paused", s.asked.length === before && kept.length > 0)
  T("copying again doesn't start it", (await h.run("copy", s.link, "--keep-free", "0")).left === 2 && s.asked.length === before)
  s.line(() => ({})); s.asked.length = 0; const done = await h.run("resume", "--keep-free", "0")
  T("carrying on fetches only the rest", done.copied === 2 && await h.right() && kept.filter(x => !x.part).every(x => !s.asked.some(a => a.print === x.print)) && kept.filter(x => x.part && x.size).every(x => s.asked.some(a => a.print === x.print && a.from === x.size)))
  s.off() }

// Reading before it's all here, and what other ferries are told.
{ const s = await serve(p => ({ cut: chapters[0].prints.indexOf(p) === 2 ? Infinity : 0 })), h = home("half")
  await h.run("copy", s.link, "--later", "--keep-free", "0"); T("--later only makes the queue", s.asked.length === 0 && (await h.run("coming")).coming[0].have === 0)
  await h.run("read", chapters[0].release, "--page", "3"); s.line(p => ({ slow: p === chapters[0].prints[2] ? 1 : 25 })); const p = h.start("resume", "--keep-free", "0")
  await until(() => h.parts().some(x => !x.part)); await h.run("hold"); await p.done
  const it = await h.run("pages", chapters[0].release); T("a chapter that's half here opens, and says what's missing", it.pages.length === 4 && it.missing.length > 0 && it.missing.length < 4 && !it.missing.includes(3), `missing ${it.missing}`)
  const door = spawn(FERRY, ["share", h.folder, "--port", "0", "--data", h.data]); let said = ""; door.stdout.on("data", d => said += d); const url = await until(() => own(said))
  const bits = new Uint8Array(await (await fetch(`${url}/have/${chapters[0].release}`)).arrayBuffer()), has = [0, 1, 2, 3].filter(n => bits[0] >> n & 1).map(n => n + 1)
  T("`have` tells other ferries the same", bits.length === 1 && has.join() === [1, 2, 3, 4].filter(n => !it.missing.includes(n)).join(), `has ${has}`)
  const page = Buffer.from(await (await fetch(`${url}/f/${chapters[0].prints[2]}`)).arrayBuffer()); T("and they can take what's here already", page.equals(chapters[0].pages[2]))
  T("`have` for something nobody has is 404", (await fetch(`${url}/have/${"0".repeat(64)}`)).status === 404); door.kill()
  await h.run("forget", (await h.run("coming")).coming[0].id); T("forgetting it leaves nothing", !h.left()); s.off() }

// Things that go wrong on the disk, or on purpose.
{ const s = await serve(() => ({})), h = home("rot"); await h.run("copy", s.link, "--later", "--keep-free", "0"); const at = `${h.folder}/.ferry-coming/pages`; mkdirSync(at)
  const [one, two, three] = chapters[0].prints; writeFileSync(`${at}/${one}`, randomBytes(400_024)); writeFileSync(`${at}/${two}.part`, randomBytes(90_000)); writeFileSync(`${at}/${three}.part`, chapters[0].pages[2]); s.asked.length = 0
  const r = await h.run("resume", "--keep-free", "0"); T("a page that went bad while it waited is fetched again", r.code === 0 && await h.right() && s.asked.some(a => a.print === one && a.from === 0))
  T("half a page of rubbish is thrown away once the whole is wrong", s.asked.filter(a => a.print === two).map(a => a.from).join() === "90000,0")
  T("a page that was all here, but never named, isn't fetched again", !s.asked.some(a => a.print === three)); s.off() }
{ const s = await serve((_, from) => ({ cut: from ? Infinity : 100_000, whole: true })), h = home("whole"); await h.run("copy", s.link, "--later", "--keep-free", "0"); await h.run("read", chapters[0].release, "--page", "3"); const r = await h.run("resume", "--keep-free", "0")
  T("where you’d got to is kept once it’s all here", (await h.run("pages", chapters[0].release)).page === 3)
  T("somebody who can't send part of a page sends all of it", r.code === 0 && await h.right()); s.off() }
{ const s = await serve(() => ({ lie: true })), h = home("liar"), r = await h.run("copy", s.link, "--keep-free", "0")
  T("a changed page is never kept", r.code === 2 && /changed on the way/.test(r.said) && h.parts().every(x => x.part && x.size === 0) && !existsSync(h.folder + "/Blue Hour"), r.said.trim().split("\n").at(-1)); T("and `coming` says why it stopped", /changed on the way/.test((await h.run("coming")).coming[0].stuck)); s.off() }

// Two sources. One goes away halfway through a page, and the other finishes it. Whom to ask first is a coin toss, so it's done until the one that dies was asked.
{ const good = await serve(), dying = await serve(() => ({ cut: 200_000 })), over = () => good.asked.filter(a => a.from > 0).length; let right = true
  for (let n = 0; n < 12 && right && !over(); n++) {
    const h = home(`two-${n}`); await h.run("copy", good.link, "--later", "--keep-free", "0"); await h.run("forget", (await h.run("coming")).coming[0].id)
    await h.run("copy", dying.link, "--later", "--keep-free", "0"); writeFileSync(`${h.data}/sources.json`, JSON.stringify([{ link: dying.link }, { link: good.link }]))
    right = (await h.run("resume", "--keep-free", "0")).code === 0 && await h.right()
  }
  T("when one source stops, another carries on from the same byte", right && over() > 0, `${over()} pages taken over`)
  good.off(); dying.off() }

// Everybody at once. One long chapter, so there's enough for all of them.
{ const wide = tmp + "/wide", pages = Array.from({ length: 40 }, () => picture().subarray(0, 100_000)), prints = pages.map(p => createHash("sha256").update(p).digest("hex"))
  const release = pack(wide, key, { title: "Long", number: 9, pages: pages.map(bytes => ({ bytes, type: "image/png", alt: "" })), docks: [] }); shelf(wide, key, { name: "Ann", number: 2, items: [{ from: key.id, title: "Long", release }] })
  const bits = has => { const b = Buffer.alloc(5); prints.forEach((_, n) => { if (has(n)) b[n >> 3] |= 1 << (n & 7) }); return b }, speed = ms => () => ({ slow: ms })
  const go = async (name, ...all) => { const h = home(name); mkdirSync(h.data); await h.run("copy", all[0].link, "--later", "--keep-free", "0"); writeFileSync(`${h.data}/sources.json`, JSON.stringify(all.map(s => ({ link: s.link })))); const from = Date.now(), r = await h.run("resume", "--keep-free", "0"); return { ms: Date.now() - from, right: r.code === 0 && (await fromCbz(readFileSync(`${h.folder}/Long/Long.cbz`))).release?.print === release } }
  const once = (...all) => { const asked = all.flatMap(s => s.asked.map(a => a.print)); return asked.length === 40 && new Set(asked).size === 40 }
  // Hold replies so that wire timing cannot reorder the decisions we observe.
  const blocked = async has => {
    const held = []
    const s = await serve(() => ({ gate: new Promise(resume => held.push(resume)) }), wide, bits(has))
    return { ...s, held, open() { s.line(() => ({})); for (const resume of held) resume() } }
  }
  { const a = await blocked(() => true), b = await blocked(n => n < 30), h = home("window")
    try {
      await h.run("copy", a.link, "--later", "--keep-free", "0")
      writeFileSync(h.data + "/sources.json", JSON.stringify([{ link: a.link }, { link: b.link }]))
      const p = h.start("resume", "--keep-free", "0")
      await until(() => a.held.length >= 4 && b.held.length >= 4)
      // Both availability replies have arrived. Pick three untouched common pages, whatever the initial shuffle.
      const taken = new Set([...a.asked, ...b.asked].map(q => q.print))
      const at = prints.findIndex((_, n) => n < 28 && prints.slice(n, n + 3).every(print => !taken.has(print)))
      const read = await h.run("read", release, "--page", String(at + 1))
      T("the reader moved while all eight slots were busy", at >= 0 && read.code === 0 && a.held.length === 4 && b.held.length === 4)
      for (let i = 0; i < 3; i++) {
        a.held[i]()
        await until(() => a.held.length >= 5 + i)
      }
      const next = a.asked.slice(4).map(q => prints.indexOf(q.print))
      T("the current page, the next one, then a page only one ferry has",
        next.length === 3 && next[0] === at && next[1] === at + 1 && next[2] >= 30 && b.held.length === 4, `reading at ${at}, got ${next}`)
      a.open(); b.open()
      T("moving the reading window left no page behind", (await p.done).copied === 1 && once(a, b))
    } finally { a.open(); b.open(); a.off(); b.off() } }
  { const all = await Promise.all(Array.from({ length: 5 }, (_, i) => blocked(n => n % 5 === i)))
    try {
      const done = go("limits", ...all)
      await until(() => all.every(s => s.requests.some(url => url.startsWith("/have/"))) && all.flatMap(s => s.held).length >= 16)
      const busy = all.map(s => s.held.length)
      for (const s of all) s.open()
      T("at most four page requests per ferry and sixteen in total", (await done).right && once(...all)
        && busy.every(n => n <= 4) && busy.reduce((a, b) => a + b) === 16, busy.join())
    } finally { for (const s of all) { s.open(); s.off() } } }
  // Keep four requests busy together so the other hands keep checking what this same ferry has.
  for (const answers of [true, false]) {
    const first = new Set(), a = await serve(print => {
      if (first.size < 4) first.add(print)
      return { before: first.has(print) ? 5000 : 0 }
    }, wide, answers ? bits(() => true) : undefined)
    const x = await go(answers ? "answered" : "quiet", a)
    const times = [...first].map(print => a.asked.filter(q => q.print === print).length)
    T(answers ? "a later answer on another line moves a silent page only once" : "without a later page list a busy line keeps its turn", x.right && times.every(n => n === (answers ? 2 : 1)), times.join())
    a.off()
  }
  // A quick page list says nothing about a reply already under way. Pause one after headers
  // and three after 20 KB, with servers that honour, ignore or reject a request for the rest.
  { const delays = [{ silent: 4800 }, { pause: 4800 }, { pause: 4800, whole: true }, { pause: 4800, reject: true }]
    const first = new Map(), a = await serve(print => {
      if (!first.has(print) && delays.length) first.set(print, delays.shift())
      return first.get(print) ?? {}
    }, wide, bits(() => true)), x = await go("paused-body", a)
    T("a pause after headers or part of a page costs no extra requests", x.right && once(a), `${a.asked.length} requests for 40 pages`)
    a.off() }
  { const a = await serve(speed(20), wide), b = await serve(speed(20), wide, bits(() => true)), x = await go("both", a, b)
    const overlap = a.asked.some(x => b.asked.some(y => x.start < y.end && y.start < x.end))
    T("two sources send different pages at the same time", overlap && x.right && a.asked.length > 10 && b.asked.length > 10 && once(a, b), `${a.asked.length} and ${b.asked.length}`); a.off(); b.off() }
  { const a = await serve(speed(60), wide), b = await serve(speed(3), wide, bits(() => true)), x = await go("quick", a, b)
    T("whoever is quickest sends the most", x.right && b.asked.length > a.asked.length * 2, `${b.asked.length} and ${a.asked.length}`); a.off(); b.off() }
  { const a = await serve(speed(1500), wide), b = await serve(speed(3), wide, bits(() => true)), x = await go("crawl", a, b)
    T("somebody much quicker takes over in the middle of a page", x.right && x.ms < 6000 && b.asked.some(q => q.from > 0), `${x.ms} ms, where one page from the slow one takes 7500`); a.off(); b.off() }
  { const a = await serve(() => ({ silent: 9000 }), wide), b = await serve(speed(3), wide, bits(() => true)), x = await go("queue", a, b)
    T("nobody waits long for a busy one while somebody else is free", x.right && x.ms < 6000, `${x.ms} ms, where the busy one takes 9000 to begin`); a.off(); b.off() }
  { const a = await serve(speed(20), wide), b = await serve(speed(3), wide, bits(n => n % 2)), x = await go("part", a, b)
    T("somebody with half of it is only asked for that half", x.right && b.asked.length > 5 && b.asked.every(q => prints.indexOf(q.print) % 2), `${b.asked.length} pages`); a.off(); b.off() }
  { const a = await serve(speed(20), wide), b = await serve(() => ({ lie: true }), wide, bits(() => true)), x = await go("mixed", a, b)
    T("one liar in the crowd changes nothing, and is soon left alone", x.right && b.asked.length > 0 && b.asked.length <= 12, `${b.asked.length} wrong pages`); a.off(); b.off() }
  { const a = await serve(speed(200), wide), b = await serve(speed(3), wide, bits(() => true)), h = home("late"), p = h.start("copy", a.link, "--keep-free", "0"); await until(() => a.asked.length > 3)
    await h.run("copy", b.link, "--later", "--keep-free", "0"); const r = await p.done; T("a source you add halfway through helps with the rest", r.code === 0 && r.copied === 1 && b.asked.length > 10, `${b.asked.length} of 40 pages`); a.off(); b.off() } }

// The newest thing a key has signed: a shelf, or one release. Nobody can show an old one and say it's new.
{ const one = tmp + "/one", me = newKey(), page = [{ bytes: chapters[0].pages[0], type: "image/png", alt: "" }], s = await serve(() => ({}), one), h = home("one"), link = s.link.replace(key.id, me.id), notice = `${one}/by/${me.id}.json`
  pack(one, me, { title: "First", number: 1, pages: page, docks: [] }); const old = readFileSync(notice)
  const a = await h.run("copy", link, "--keep-free", "0"); T("a dock with one release and no shelf can be copied", a.code === 0 && a.copied === 1 && existsSync(h.folder + "/First/First.cbz"), a.said.trim().split("\n").at(-1))
  pack(one, me, { title: "Second", number: 2, pages: page, docks: [] }); await h.run("copy", link, "--keep-free", "0"); writeFileSync(notice, old); const b = await h.run("copy", link, "--keep-free", "0")
  T("an old copy of a shelf is refused once you've seen a newer one", existsSync(h.folder + "/Second/Second.cbz") && b.code === 2 && /already seen a newer one/.test(b.said), b.said.trim().split("\n").at(-1))
  pack(one, me, { title: "Third", number: 2, pages: page, docks: [] }); const c = await h.run("copy", link, "--keep-free", "0"); T("two different shelves with one number are refused", c.code === 2 && /key may be stolen/.test(c.said)); s.off() }

// A shelf where some chapters can't be read. The rest still come, and each one left out is named.
{ const torn = tmp + "/torn-dock", me = newKey(), made = n => { const page = picture().subarray(0, 40_000); return { from: me.id, title: `Part ${n}`, series: "Torn", release: pack(torn, me, { title: `Part ${n}`, number: n, pages: [{ bytes: page, type: "image/png", alt: "" }], docks: [] }) } }
  const all = [1, 2, 3, 4, 5].map(made), at = n => `${torn}/f/${all[n - 1].release}`, whole = [1, 2].map(n => readFileSync(at(n)))
  rmSync(at(1)); writeFileSync(at(2), whole[0]); const odd = Buffer.from("{}"); all[2].release = createHash("sha256").update(odd).digest("hex"); writeFileSync(at(3), odd)
  shelf(torn, me, { name: "Bea", number: 9, items: all }); const s = await serve(() => ({}), torn), link = s.link.replace(key.id, me.id), names = r => r.unreadable?.map(u => u.title).join(), here = h => [1, 2, 3, 4, 5].filter(n => existsSync(`${h.folder}/Torn/Part ${n}.cbz`)).join()
  const a = home("torn"), r = await a.run("copy", link, "--keep-free", "0"); T("a chapter that can't be read doesn't stop the others", r.code === 0 && r.copied === 2 && here(a) === "4,5", r.said.trim().split("\n").at(-1))
  T("each one left out is named, with why", names(r) === "Part 1,Part 2,Part 3" && r.unreadable.every(u => u.why.length > 5), JSON.stringify(r.unreadable))
  const b = home("torn-list"), l = await b.run("copy", link, "--opened", "--keep-free", "0"); T("the same when a shelf is only listed", l.code === 0 && l.queued === 2 && names(l) === "Part 1,Part 2,Part 3", l.said.trim().split("\n").at(-1))
  writeFileSync(at(1), whole[0]); writeFileSync(at(2), whole[1]); const m = await b.run("copy", link, "--opened", "--keep-free", "0"); T("they come later, once they can be read, though the shelf didn't change", m.queued === 2 && names(m) === "Part 3")
  const files = `${b.folder}/.ferry-coming`, list = `${files}/${all[3].release}/list.json`; writeFileSync(list, "rubbish")
  const c = await b.run("copy", link, "--keep-free", "0"); T("a waiting chapter whose list went bad on the disk is fetched again", c.code === 0 && here(b) === "1,2,4,5", c.said.trim().split("\n").at(-1))
  for (const n of [1, 2, 4, 5]) rmSync(at(n)); const n = await home("torn-all").run("copy", link, "--keep-free", "0"); T("a shelf where nothing can be read says so", n.code === 2 && /Part 1/.test(n.said), n.said.trim()); s.off() }

rmSync(tmp, { recursive: true }); console.log(bad ? `${bad} failed` : "Every copy came back"); process.exit(bad ? 1 : 0)
