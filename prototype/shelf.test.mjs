// A long shelf comes in parts, several at once. What has to stay true while they do. node shelf.test.mjs
// `dock` is made up, so it can count, lie and say exactly when each answer comes. Nothing here depends on how fast this computer is.
import { newKey, seal, sha } from "./pack.mjs"
import { shelf } from "./ferry.js"

let bad = 0; const T = (name, ok, note = "") => { bad += !ok; console.log((ok ? "ok   " : "FAIL ") + name + (note ? ` (${note})` : "")) }
const MB = 1 << 20, A = "https://a.example", B = "https://b.example", key = newKey(), loose = []; process.on("unhandledRejection", e => loose.push(e))
const release = sha("older shelf"), first = { from: key.id, release, title: "first" }
const list = (parts, item = first) => seal(key, { kind: "library", by: key.id, name: "Long", number: 1, items: [item], ...parts && { parts: parts.map(p => sha(p)) } }), few = n => Array.from({ length: n }, (_, i) => Buffer.from(JSON.stringify([{ from: key.id, release, title: `${i}` }]))), whole = (it, n) => it.items?.length === n + 1 && it.items.every((x, i) => x.title === (i ? `${i - 1}` : "first"))
// A part of exactly this many bytes.
const sized = (i, bytes) => { const b = Buffer.alloc(bytes, "x"); b.write(`[{"from":"${key.id}","release":"${release}","title":"${i} `); b.write(`"}]`, bytes - 3); return b }
/** Opens a shelf. `turn` runs before each answer, and what it gives back is sent instead. */
const visit = async (parts, { item, docks = [A], turn = () => {} } = {}) => {
  const raw = Buffer.from(list(parts, item)), name = sha(raw), files = new Map([[name, raw], ...(parts ?? []).map(p => [sha(p), p])]), at = new Map((parts ?? []).map((p, i) => [sha(p), i])), s = { cancelled: 0, asked: 0, most: 0, held: 0, peak: 0, why: [], all: 0 }; let now = 0
  // Advance only the retry delay. Leave the dock, timeouts and cancellation checks on real timers.
  const timer = setTimeout, real = globalThis.fetch; s.waited = 0
  globalThis.setTimeout = (fn, ms, ...args) => {
    if (ms === 1000) { s.waited += ms; ms = 0 }
    return timer(fn, ms, ...args)
  }
  globalThis.fetch = async url => {
    s.all++; const { origin, pathname } = new URL(url), print = pathname.slice(3), n = at.get(print); if (pathname.startsWith("/by/")) return new Response(seal(key, { kind: "latest", by: key.id, number: 1, list: name })); if (n == null) return new Response(files.get(print))
    s.asked++; s.most = Math.max(s.most, ++now); const alone = now === 1; await new Promise(r => setTimeout(r, (n * 7) % 5)); const said = await turn(n, origin, alone, s.waited); if (said === null) { now--; return new Response(new ReadableStream({ cancel() { s.cancelled++ } }), { status: 404 }) }
    const b = said ?? files.get(print); let o = 0; return new Response(new ReadableStream({ pull(c) { if (o >= b.length) { now--; return c.close() } const next = new Uint8Array(b.subarray(o, o + 65536)); o += next.length; s.held += next.length; s.peak = Math.max(s.peak, s.held); c.enqueue(next) }, cancel() { now--; s.held -= o } }, { highWaterMark: 0 }))
  }
  try { s.it = await shelf(key.id, docks, s.why).catch(e => e); s.then = s.asked; await new Promise(r => setTimeout(r, 30)) } finally { globalThis.fetch = real; globalThis.setTimeout = timer } return s
}

{ const s = await visit(few(60)); T("parts come six at once, and never more", s.most === 6 && s.asked === 60 && !s.waited, `${s.most} at once`); T("in the order that was signed, whichever came first", whole(s.it, 60)) }
{ const s = await visit(few(4096)); T("the longest list of parts there can be", whole(s.it, 4096) && s.most === 6); T("one more is refused before any is asked for", await visit(few(4097)).then(s => s.it.message === "Not a library" && !s.asked)) }
{ const s = await visit(); T("a short shelf asks for what it always did", whole(s.it, 0) && s.all === 2, `${s.all} requests`) }
{ const s = await visit(few(60), { turn: (n, from, alone) => alone ? undefined : null }); T("a dock or a line that can only do one at a time still gives all of it", whole(s.it, 60) && s.asked <= 80, `${s.asked} requests for 60 parts`) }
{ const real = Date.now; let clock = 0; Date.now = () => clock; const s = await visit(few(12), { turn: () => { clock += 4000 } }); T("on a slow line they take turns, so none runs out of time", whole(s.it, 12) && s.most === 1)
  clock = 0; const t = await visit(few(40), { turn: n => { clock += n === 20 ? 4000 : 1 } }); Date.now = real; T("and one slow moment doesn't stop the rest", whole(t.it, 40) && t.most === 6) }
{ let once = 0; const s = await visit(few(60), { turn: n => n === 20 && !once++ ? null : undefined }); T("one that drops is asked for again, and nothing else is", whole(s.it, 60) && s.asked === 61 && s.why.join() === `${A}: missing`) }

{ let lost = false; const s = await visit(few(60), { turn: n => { if (!n && !lost) { lost = true; return null } } })
  T("even the first part gets another turn", whole(s.it, 60) && s.asked === 61 && s.most === 6 && s.cancelled === 1) }
{ const real = Date.now; let clock = 0, lost = false; Date.now = () => clock
  try { const s = await visit(few(60), { turn: n => { clock += 3000; if (n === 29 && !lost) { lost = true; return null } } })
    T("one drop on a slow line costs just one request", whole(s.it, 60) && s.asked === 61 && s.most === 1)
  } finally { Date.now = real } }
{ const lost = new Set; let down = false, solo = true
  const s = await visit(few(60), { turn: (n, from, alone, waited) => {
    if (n === 20) down = true
    if (down && waited < 800) { lost.add(n); return null }
    if (lost.has(n)) solo &&= alone
  } })
  T("after a brief disconnect only the missing parts come again, one at a time", whole(s.it, 60) && lost.size > 1 && s.waited === 1000 && solo && s.asked === 60 + lost.size) }
{ const s = await visit(few(60), { turn: () => null })
  T("a persistent drop ends after one retry and both replies are cancelled", s.it instanceof Error && s.asked === 2 && s.cancelled === 2) }
for (const [reason, item] of Object.entries({ empty: null, missing: {}, array: { release: [release] }, uppercase: { release: release.toUpperCase() }, short: { release: "abc" } })) {
  const s = await visit(few(2), { item }), parts = few(60); parts[0] = Buffer.from(JSON.stringify([first, item]))
  const t = await visit(parts)
  T("a bad release stops the list or part on receipt", s.it.message === "Not a library" && !s.asked && t.it.message === "Not a library" && t.asked === 1, reason)
}

// 64 MB is the most a shelf can be, counting the list itself.
{ const full = Array.from({ length: 63 }, (_, i) => sized(i, MB)), room = MB - Buffer.from(list([...full, full[0]])).length, over = 64 * MB + 65536
  const s = await visit([...full, sized(63, room)]); T("a shelf of exactly 64 MB opens", s.it.items?.length === 65, s.it.message); const t = await visit([...full, sized(63, room + 1)]); T("one byte more is refused", t.it.message === "No copy can be reached" && t.why.every(x => x === `${A}: too big`))
  const u = await visit([...full, ...Array.from({ length: 20 }, (_, i) => sized(i + 63, MB))]); T("what's on its way counts, so a shelf that says too much takes no more room than before", u.it instanceof Error && u.peak <= over, `${(u.peak / MB).toFixed(1)} MB held`)
  const w = await visit(few(30), { turn: () => Buffer.alloc(3 * MB) }); T("nor can one part be too big", w.it instanceof Error && w.why.every(x => x === `${A}: too big`) && w.peak <= 6 * (MB + 65536)) }

{ const s = await visit(few(60), { turn: n => n === 20 ? null : undefined }); T("one that can't be had stops the rest", s.it.message === "No copy can be reached" && s.asked === s.then && s.asked <= 40, `asked for ${s.asked} of 60`); T("and it says why", s.why.join() === `${A}: missing,${A}: missing`) }
{ const s = await visit(few(60), { turn: n => n > 9 ? null : undefined }); T("six failing together is one answer", s.it instanceof Error && s.asked === s.then && s.asked <= 30, `asked for ${s.asked} of 60`) }
{ const parts = few(60); parts[5] = Buffer.from("not a list"); const s = await visit(parts); T("a part that isn't a list stops it too", s.it instanceof Error && s.asked === s.then && s.asked < 30) }
{ const s = await visit(few(60), { docks: [A, B], turn: (n, from) => from !== A ? undefined : n % 3 === 0 ? null : n % 3 === 1 ? Buffer.from("[]") : undefined }); T("each part can come from the next dock", whole(s.it, 60) && s.asked === 100, `${s.asked} requests`); T("and it says what the first one did", s.why.filter(x => x === `${A}: missing`).length === 20 && s.why.filter(x => x === `${A}: changed`).length === 20 && s.why.length === 40) }
T("no failure is left lying about", !loose.length, loose.map(e => e.message).join())
console.log(bad ? bad + " failed" : "all passed"); process.exit(bad ? 1 : 0)
