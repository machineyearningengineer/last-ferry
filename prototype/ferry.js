// The whole client. <ferry-reader from="PUBLISHER KEY" at="https://any.dock https://another.dock"></ferry-reader>
import { check } from "./keys.js"
const text = b => new TextDecoder("utf-8", { fatal: true }).decode(b)
export const sha = async b => [...new Uint8Array(await crypto.subtle.digest("SHA-256", b))].map(x => x.toString(16).padStart(2, "0")).join("")
const PICTURES = new Set(["image/png", "image/jpeg", "image/webp", "image/avif"]), PRINT = /^[0-9a-f]{64}$/, KIND = /^(?=.{3,100}$)[a-z0-9][a-z0-9+._-]*\/[a-z0-9][a-z0-9+._-]*$/, ENTRY = 64 << 20, PIECE = 16 << 20
/** Whether this version can show a file. A list may name kinds that nobody had thought of when this was written. */
export const opens = p => PICTURES.has(p.type), CANT = "This version can’t open this yet"
/** Deliver each chunk with its offset. Stop after quiet ms without data or whole ms in total. */
async function drink(url, { most, headers, quiet, whole, seen, start, chunk }) {
  const stop = new AbortController, hush = () => stop.abort(Error("went quiet")), end = setTimeout(() => stop.abort(Error("too slow")), whole); let t = setTimeout(hush, quiet), n = 0
  try {
    const r = await fetch(url, { signal: stop.signal, headers, credentials: "omit", referrerPolicy: "no-referrer" }); if (!r.ok) { await r.body?.cancel(); throw Error("missing") }; seen?.(r.headers); n = start?.(r.status) ?? 0
    for (const s = r.body.getReader(); ;) { const { done, value } = await s.read(); if (done) return n; if (n + value.length > most) { await s.cancel(); throw Error("too big") } chunk(value, n); n += value.length; clearTimeout(t); t = setTimeout(hush, quiet) }
  } finally { clearTimeout(t); clearTimeout(end) }
}
export async function get(url, most, headers, seen) { // for small lists. Never read more than we agreed to
  const parts = [], n = await drink(url, { most, headers, seen, quiet: 8000, whole: 30000, chunk: v => parts.push(v) }), out = new Uint8Array(n); let o = 0; for (const p of parts) { out.set(p, o); o += p.length } return out
}
const nap = ms => new Promise(r => setTimeout(r, ms))
/** One page over a bad line. Every dock holds the same bytes under this name, so if one drops, the next carries on from the same byte. */
export async function pull(docks, print, bytes, { why, quiet = 2000, tries = 6 } = {}) {
  const fresh = () => ({ out: new Uint8Array(bytes), have: 0, from: new Set }), bad = new Set, own = new Map; let shared = fresh(), alone = false
  for (let round = 0; round < tries && bad.size < docks.length; round++) {
    let moved = false
    for (const d of docks) { if (bad.has(d)) continue; if (alone && !own.has(d)) own.set(d, fresh()); const job = alone ? own.get(d) : shared, at = job.have
      try { await drink(`${d}/f/${print}`, { most: bytes, headers: at ? { range: `bytes=${at}-` } : undefined, quiet: quiet * 2 ** round, whole: 15000 + bytes, start: s => { if (s !== 206) { job.have = 0; job.from.clear() } return job.have }, chunk: (v, n) => { job.out.set(v, n); job.have = n + v.length; job.from.add(d) } }) } catch (e) { why?.push(`${d}: ${e.message}`); if (e.message === "too big") { bad.add(d); shared = fresh(); continue } }
      moved ||= job.have > at; if (job.have < bytes) continue
      if (await sha(job.out) === print) return job.out
      why?.push(`${d}: changed page, thrown away`); if (job.from.size === 1) { bad.add(d); shared = fresh() } else alone = true // two docks shared the job and one lied. From now on each does the whole page itself
    }
    if (moved) round = Math.max(-1, round - 2); else if (round < tries - 1) await nap(250 * 2 ** round * (.5 + Math.random() / 2)) // getting somewhere. Otherwise wait longer each time
  }
  throw Error("No copy can be reached")
}
export async function signed(bytes, by) { const { body, key, sig } = JSON.parse(text(bytes)); const lock = await check(by, body, key, sig), it = JSON.parse(body); if (it.v !== 1) throw Error("made for a newer Ferry than this one"); if (it.by !== by) throw Error("wrong publisher"); return { ...it, lock } }
/** Which of two notices from one publisher is newer. A replaced key loses to the one after it, whatever number a thief signed. */
export const newer = (a, b) => a.lock - b.lock || a.number - b.number
// A signed list can suggest more addresses. It can't point you at your own router unless you started on that network.
const inside = u => /^(localhost|127\.|10\.|192\.168\.|169\.254\.|172\.(1[6-9]|2\d|3[01])\.|0\.|\[)|\.(local|internal|home\.arpa)$|^[^.]+$/.test(new URL(u).hostname)
export const more = (typed, told = []) => [...new Set([...typed, ...told.filter(u => { try { return new URL(u).protocol === "https:" && !inside(u) || /^https?:/.test(u) && typed.some(inside) } catch { return false } })])]
/** A file over 64 MB is a run of pieces. The first one says what they make, and they have to add up to exactly that. */
const adds = files => {
  for (let i = 0; i < files.length;) {
    const { whole: w, type } = files[i]; if (w == null) { i++; continue }
    const n = Math.ceil(w.bytes / PIECE), run = files.slice(i, i += n)
    if (!PRINT.test(w.print) || !Number.isSafeInteger(w.bytes) || w.bytes <= ENTRY || PICTURES.has(type) || run.length < n) return false
    if (run.some((p, k) => p.type !== type || k && p.whole != null || p.bytes !== (k < n - 1 ? PIECE : w.bytes - PIECE * k))) return false
  }
  return true
}
export const sound = pages => Array.isArray(pages) && pages.length > 0 && pages.length <= 5000 && pages.every(p => PRINT.test(p.print) && KIND.test(p.type) && Number.isInteger(p.bytes) && p.bytes > 0 && p.bytes <= ENTRY) && adds(pages)
/** Ask each dock in turn. A dock that is down, wrong or lying is skipped, and `why` says so. */
export async function any(docks, path, most, ok, why) { for (const d of docks) try { const b = await get(`${d}/${path}`, most); return [await ok(b), d] } catch (e) { why?.push(`${d}: ${e.message}`) } throw Error("No copy can be reached") }
/** The newest signed shelf or release. */
export async function newest(by, docks, why) {
  if (!globalThis.crypto?.subtle) throw Error("This browser only checks pages on a secure address")
  const heads = (await Promise.allSettled(docks.map(async d => signed(await get(`${d}/by/${by}.json`, 8192), by)))).flatMap(r => r.status === "fulfilled" && PRINT.test(r.value.list) ? [r.value] : []).sort((a, b) => newer(b, a)); if (!heads.length) throw Error("No copy can be reached")
  const { list } = heads[0]; if (heads.some(h => !newer(h, heads[0]) && h.list !== list)) throw Error("This publisher signed two different versions. Its key may be stolen")
  const [[raw, it]] = await any(docks, "f/" + list, 16 << 20, async b => { if (await sha(b) !== list) throw Error("changed"); return [b, await signed(b, by)] }, why); return { ...it, print: list, raw }
}
/** Up to six parts at once. Drain before retrying each miss alone. */
export async function shelf(by, docks, why) {
  const { parts = [], ...it } = await newest(by, docks, why)
  const print = p => typeof p === "string" && PRINT.test(p)
  const checked = a => { if (!Array.isArray(a) || !a.every(i => print(i?.release))) throw Error("Not a library"); return a }
  const items = checked(it.items)
  if (!Array.isArray(parts) || parts.length > 4096 || !parts.every(print)) throw Error("Not a library")
  const got = {}, todo = [...parts], failed = []; let wide = 1, busy = 0, left = (64 << 20) - it.raw.length
  const next = async retry => {
    const p = retry ?? todo.shift(), most = Math.min(1 << 20, left), t = Date.now(); left -= most; busy++
    let raw
    try { [raw] = await any(docks, "f/" + p, most, async b => { if (await sha(b) !== p) throw Error("changed"); return b }, why) }
    catch (e) { if (retry) throw e; failed.push(p) }
    left += most; busy--
    if (raw) {
      try { got[p] = checked(JSON.parse(text(raw))) } catch (e) { todo.length = 0; throw e }
      left -= raw.length; wide = Date.now() - t < 2000 ? Math.min(6, wide + 1) : -5
    }
    if (failed.length) return
    const more = []; while (todo.length && (!busy || busy < wide && left >= 1 << 20)) more.push(next()); await Promise.all(more)
  }
  while (todo.length) {
    await next()
    if (failed.length) {
      await nap(1000)
      for (const p of failed) await next(p)
      failed.length = 0; wide = -5
    }
  }
  for (const p of parts) items.push(...got[p])
  return { ...it, items }
}
export async function open(by, docks, why) {
  const release = await newest(by, docks, why); if (!sound(release.files)) throw Error("Not something this reader can show")
  return { ...release, docks: more(docks, release.docks) }
}
// A browser runs some kinds of file. One we don't know is only ever handed on as bytes.
export const page = async (release, i, why) => { const p = release.files[i], from = []; const b = await pull(release.docks.map(d => d), p.print, p.bytes, { why: { push: m => { why?.push(m); from.push(m) } } }); return [new Blob([b], { type: opens(p) ? p.type : "application/octet-stream" }), release.docks.find(d => !from.some(m => m.startsWith(d + ":"))) ?? release.docks[0]] }
if (globalThis.customElements) customElements.define("ferry-reader", class extends HTMLElement {
  async connectedCallback() { const root = this.attachShadow({ mode: "open" }), bar = document.createElement("p"), next = document.createElement("button"); next.textContent = "Next page"; next.part = "next"; bar.setAttribute("role", "status"); let img = new Image, at = -1, lost = -1, turn = 0, r; root.append(img, bar, next)
    const fail = e => { bar.textContent = e.message }
    // The picture, its words and the page number change together, only for the last page asked for. If it can't be had, Next asks once more, then goes on.
    const show = async () => {
      const n = at = (at + 1) % r.files.length, mine = ++turn; let pic = new Image; pic.style = "display:block;width:100%;height:auto"
      if (!opens(r.files[n])) { pic.alt = ""; img.replaceWith(pic); img = pic; lost = -1; bar.textContent = `${r.title}, page ${n + 1} of ${r.files.length}. ${CANT}`; return }
      try {
        const [blob, from] = await page(r, n); if (mine !== turn) return; pic.src = URL.createObjectURL(blob); await pic.decode(); if (mine !== turn) return
        pic.alt = r.files[n].alt ?? ""; img.replaceWith(pic); [img, pic] = [pic, img]; lost = -1; bar.textContent = `${r.title}, page ${n + 1} of ${r.files.length}, from ${new URL(from).host}`; this.dispatchEvent(new CustomEvent("page", { detail: { page: n + 1, from } }))
      } catch (e) { if (mine === turn) { if (lost !== n) at = n - 1; lost = n; fail(e) } } finally { URL.revokeObjectURL(pic.src) }
    }
    next.onclick = show; try { r = await open(this.getAttribute("from"), this.getAttribute("at").split(/\s+/)); await show() } catch (e) { fail(e) }
  }
})
