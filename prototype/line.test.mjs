// One bar of signal. Does a page still arrive? node line.test.mjs
// `line` is a dock behind a bad connection: slow, laggy, and it hangs up every so often.
import { createServer } from "node:http"
import { randomBytes } from "node:crypto"
import { pull } from "./ferry.js"
import { sha } from "./pack.mjs"

let bad = 0; const T = (name, ok, note = "") => { bad += !ok; console.log((ok ? "ok   " : "FAIL ") + name + (note ? ` (${note})` : "")) }
const KB = 1024, nap = ms => new Promise(r => setTimeout(r, ms)), page = randomBytes(200 * KB), print = sha(page)
const line = ({ rate = 20 * KB, lag = 400, hangUp = Infinity, freeze = Infinity, body = page, ranges = true, bigger = false } = {}) => new Promise(ok => {
  const s = createServer(async (q, a) => {
    s.asked++; if (q.headers.range) s.range = q.headers.range; await nap(lag); const from = ranges && q.headers.range ? +q.headers.range.match(/\d+/)[0] : 0, b = bigger ? Buffer.concat([body, body]) : body; a.writeHead(from ? 206 : 200)
    for (let i = from, n = 0; i < b.length; i += 2 * KB, n += 2 * KB) { if (n >= hangUp) return a.destroy(); if (n >= freeze) return; if (a.destroyed) return; a.write(b.subarray(i, i + 2 * KB)); s.sent += 2 * KB; await nap(2 * KB / rate * 1000) } a.end()
  }); s.asked = s.sent = 0; s.listen(0, "127.0.0.1", () => ok(Object.assign(s, { url: `http://127.0.0.1:${s.address().port}`, off: () => { s.close(); s.closeAllConnections() } })))
})
const timed = async f => { const t = performance.now(), r = await f().catch(e => e); return [r, (performance.now() - t) / 1000] }, whole = r => r instanceof Uint8Array && sha(r) === print, s = x => x.toFixed(1) + " s"

await Promise.all([
  (async () => { const l = await line(), [r, t] = await timed(() => pull([l.url], print, page.length)); T("a slow line is only slow", whole(r), `200 KB at 20 KB a second took ${s(t)}`); l.off() })(),
  (async () => { const l = await line({ hangUp: 50 * KB }), [r, t] = await timed(() => pull([l.url], print, page.length)); T("a line that keeps dropping still finishes", whole(r) && l.sent < 215 * KB, `${l.asked} connections, ${Math.round(l.sent / KB)} KB sent for a 200 KB page, ${s(t)}`); l.off() })(),
  (async () => { const a = await line({ freeze: 80 * KB }), b = await line(), [r, t] = await timed(() => pull([a.url, b.url], print, page.length)); T("one dock freezes halfway, another carries on from the same byte", whole(r) && b.sent < 125 * KB, `the second sent ${Math.round(b.sent / KB)} KB, ${s(t)}`); a.off(); b.off() })(),
  (async () => { const a = await line({ hangUp: 60 * KB }), b = await line({ ranges: false, rate: 200 * KB }), [r] = await timed(() => pull([a.url, b.url], print, page.length)); T("a dock that can't resume does no harm", whole(r) && b.range === `bytes=${60 * KB}-` && b.sent === page.length); a.off(); b.off() })(),
  (async () => { const lie = await line({ body: randomBytes(200 * KB), hangUp: 60 * KB, rate: 400 * KB }), b = await line({ rate: 400 * KB }), [r] = await timed(() => pull([lie.url, b.url], print, page.length)); T("half a page from a liar is found and thrown away", whole(r)); lie.off(); b.off() })(),
  (async () => { const a = await line({ rate: 400 * KB, bigger: true }), [r] = await timed(() => pull([a.url], print, page.length)); T("a dock can't send more than the list says", r instanceof Error); a.off() })(),
  (async () => { const [r, t] = await timed(() => pull(["http://127.0.0.1:9"], print, page.length, { quiet: 100, tries: 3 })); T("no signal at all gives a clear answer", r.message === "No copy can be reached" && t < 5, s(t)) })()
])
console.log(bad ? bad + " failed" : "all passed"); process.exit(bad ? 1 : 0)
