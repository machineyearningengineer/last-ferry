// Shows a shelf and reads from it. Every page is checked by ferry.js before it's drawn.
// Each screen has its own address: #SERIES for a series and #/LIST for a chapter, #/LIST/PLACE for a picture. So Back, bookmarks and a reload all work.
import { get, shelf as whole, signed, sha, sound, page, opens, CANT } from "./ferry.js"
const $ = s => document.querySelector(s), here = new URL(".", location.href).href.slice(0, -1), many = (n, one, more = one + "s") => `${n.toLocaleString()} ${n === 1 ? one : more}`
const el = (tag, text, name) => { const e = document.createElement(tag); if (text) e.textContent = text; if (name) e.className = name; return e }
const button = (text, name, run) => Object.assign(el("button", text, name), { type: "button", onclick: run }), go = to => { location.hash = to }

/* Lists and pages */
const lists = new Map
/** Share a request with the cover. A failed request can be tried again. */
const open = i => {
  if (!lists.has(i.release)) {
    const pending = (async () => {
      const raw = await get(`${here}/f/${i.release}`, 4 << 20)
      if (await sha(raw) !== i.release) throw Error("This list was changed")
      const r = await signed(raw, i.from)
      if (!sound(r.files)) throw Error("This list is broken")
      return { ...r, docks: [here] }
    })()
    lists.set(i.release, pending)
    pending.catch(() => lists.delete(i.release))
  }
  return lists.get(i.release)
}
const draw = async (r, n, into) => {
  const [blob] = await page(r, n), img = new Image; img.src = URL.createObjectURL(blob); img.alt = r.files[n].alt ?? ""; try { await img.decode() } catch (error) { URL.revokeObjectURL(img.src); throw error }
  if (!into.isConnected) return URL.revokeObjectURL(img.src)
  // Some lists don't say how tall a page is. Keep the same picture in view as earlier ones arrive.
  const bottom = into.classList.contains("page") ? into.getBoundingClientRect().bottom : Infinity
  into.replaceChildren(img); into.classList.add("in"); into.style.removeProperty("aspect-ratio")
  if (bottom <= 0) scrollBy(0, into.getBoundingClientRect().bottom - bottom)
}
const near = (margin, run) => new IntersectionObserver((all, eye) => all.forEach(e => { if (e.isIntersecting) { eye.unobserve(e.target); run(e.target) } }), { rootMargin: margin })
const covers = near("300px", async e => { try { const r = await open(e.item), n = r.files.findIndex(opens); if (n >= 0) await draw(r, n, e) } catch (x) { e.title = x.message; console.warn(`ferry: no cover for ${e.item.title}: ${x.message}`) } })
const cover = i => { const e = el("div", "", "cover"); e.item = i; covers.observe(e); return e }

/* Where you are. On your own computer it's kept with everything else you did, so your other devices hear about it. Anybody else's
   stays in their browser, and so does yours if the ferry has stopped, until it's back. */
const KEEP = "ferry-places"; let places = {}, mine = false, late, held = {}
const kept = () => { try { return JSON.parse(localStorage.getItem(KEEP)) ?? {} } catch { return {} } }, hold = all => { try { if (Object.keys(all).length) localStorage.setItem(KEEP, JSON.stringify(all)); else localStorage.removeItem(KEEP) } catch { } }
const tell = async (release, p) => { try { return (await fetch(here + "/places", { method: "PUT", body: JSON.stringify({ release, page: p.at }), keepalive: true })).ok } catch { return false } }
/** Tells the ferry where you got to. Turning quickly past ten pages only sends the last. */
const send = async () => { clearTimeout(late); const now = held; held = {}; for (const [release, p] of Object.entries(now)) if (!await tell(release, p)) hold({ ...kept(), [release]: p }) }
const keep = (i, at, of) => { const p = places[i.release] = { at, of, done: at >= of || places[i.release]?.done === true, when: Date.now() }; if (!mine) return hold(places); held[i.release] = p; clearTimeout(late); late = setTimeout(send, 600) }
/** Reads where you are everywhere. What this browser kept by itself goes to the ferry first, unless another device got further since. */
async function catchUp() {
  const r = await fetch(here + "/places").catch(() => null), own = kept(); if (mine && (!r || r.status === 503)) return; mine = !!r?.ok; if (!mine) { places = own; return }
  let all = await r.json(), left = {}; for (const [release, p] of Object.entries(own)) if (!(all[release]?.[3] >= p.when)) { if (await tell(release, p)) all[release] = [p.at, p.of, p.done, p.when]; else if (shelf.items.some(i => i.release === release)) left[release] = p }
  hold(left); places = Object.fromEntries(Object.entries(all).map(([release, [at, of, done, when]]) => [release, { at, of, done, when }]))
}
const place = i => places[i.release], started = i => place(i) && !(place(i).at >= place(i).of), done = i => place(i)?.done === true
const route = far => { const e = el("span", "", "route"); e.style.setProperty("--far", `${Math.round(far * 100)}%`); return e }

/* Screens */
let shelf, groups, fine = "", turn = 0, spots = {}, shown = "", free = []
const label = (name, items) => items.length > 1 ? items.some(done) ? `${items.filter(done).length} of ${items.length} read` : many(items.length, "chapter") : done(items[0]) ? "Read" : name === items[0].title ? "" : items[0].title
/** What to open next in a series: what you're in the middle of, or else the first you haven't read. */
const next = items => items.filter(started).sort((a, b) => place(b).when - place(a).when)[0] ?? items.find(i => !done(i)) ?? items[0]
const head = (title, says) => { $("h1").textContent = document.title = title; $("[role=status]").textContent = says }
const show = reading => { $("#shelf").hidden = reading; $("#read").hidden = !reading }

function home() {
  head(shelf.name, shelf.items.length ? `${groups.size === shelf.items.length ? "" : `${many(groups.size, "series", "series")}, `}${many(shelf.items.length, "chapter")}${fine}` : "Nothing here yet"); $("header").hidden = false; $("#all").replaceChildren()
  const now = shelf.items.filter(started).sort((a, b) => place(b).when - place(a).when)[0]
  if (now) { const box = el("section"), says = el("div"), at = place(now); box.id = "now"; says.append(el("h2", now.series || now.title), el("small", `${now.series ? `${now.title}, ` : ""}page ${at.at} of ${at.of}`), route(at.at / at.of), button("Carry on", "go", () => go(`/${now.release}`))); box.append(cover(now), says); $("#all").append(box) }
  const row = el("div", "", "row"); for (const [id, items] of groups) { const name = items[0].series || items[0].title, b = button("", "", () => go(items.length > 1 ? encodeURIComponent(id) : `/${items[0].release}`)), read = items.filter(done).length, under = label(name, items); b.append(cover(items[0])); if (read && read < items.length) b.append(route(read / items.length)); b.append(el("b", name)); if (under) b.append(el("small", under)); row.append(b) } $("#all").append(row)
}
function series(items) {
  const name = items[0].series, top = el("div"), says = el("div"), on = next(items), list = el("ol"); document.title = name; $("header").hidden = true; top.id = "top"
  says.append(el("h1", name), el("p", label(name, items)), button(started(on) ? "Carry on" : items.some(done) ? `Read ${on.title}` : "Start reading", "go", () => go(`/${on.release}`))); top.append(cover(items[0]), says)
  for (const i of items) { const li = el("li", "", done(i) ? "done" : started(i) ? "on" : ""), b = button("", "", () => go(`/${i.release}`)); b.append(el("i"), el("b", i.title)); if (place(i)) b.append(el("small", done(i) ? "Read" : `Page ${place(i).at} of ${place(i).of}`)); li.append(b); list.append(li) }
  $("#all").replaceChildren(button("Shelf", "plain", () => go("")), top, list)
}
async function read(i, raw) {
  const mine = ++turn, items = groups.get(i.series || i.release), after = items[items.indexOf(i) + 1]; $("#pages").replaceChildren(); $("#after").hidden = true; $("#bar b").textContent = document.title = i.title; $("#bar small").textContent = i.series ?? ""; $("#bar output").textContent = ""
  try {
    const r = await open(i); if (mine !== turn) return
    // A fragment is a destination, not a hint. Never silently land on another page.
    let start = started(i) ? place(i).at - 1 : 0
    if (raw !== undefined) {
      const file = decodeURIComponent(raw)
      if (!/^[1-9][0-9]{0,3}$/.test(file) || file > r.files.length || r.files.some(f => f.whole) || !opens(r.files[file - 1])) throw Error("This link doesn’t point to a picture in this chapter.")
      start = file - 1
    }
    // Observe reading progress only after a page is on screen. A placeholder can also intersect.
    const load = near("1800px", async e => {
      if (!opens(r.files[e.n])) { e.textContent = `Page ${e.n + 1}. ${CANT}.`; return }
      try {
        await draw(r, e.n, e)
        if (mine === turn && e.classList.contains("in")) seen.observe(e)
      } catch (x) { e.textContent = `Page ${e.n + 1}: ${x.message}` }
    })
    const seen = new IntersectionObserver(all => all.forEach(e => { if (e.isIntersecting && mine === turn) { $("#bar output").textContent = `${e.target.n + 1} of ${r.files.length}`; keep(i, e.target.n + 1, r.files.length) } }), { rootMargin: "-45% 0px -45% 0px" }); free = [() => load.disconnect(), () => seen.disconnect()]
    for (const [n, { wide, tall }] of r.files.entries()) {
      const e = el("div", "", "page"); e.n = n
      // Images arriving above the target mustn't move it after we scroll.
      if (n < start && Number.isSafeInteger(wide) && Number.isSafeInteger(tall) && wide > 0 && tall > 0 && tall / wide <= 100) {
        e.style.aspectRatio = `${wide} / ${tall}`; e.style.minHeight = "0"
      }
      $("#pages").append(e)
    }
    // Start from the page you were on, with it at the top, and only then watch where you are.
    $("#pages").children[start].scrollIntoView(); for (const e of $("#pages").children) load.observe(e)
    $("#after").replaceChildren(el("h2", after ? "Next" : "That’s all of it"), ...after ? [button(after.title, "go", () => location.replace(`#/${after.release}`))] : [], button("Back to the shelf", after ? "plain" : "go", () => go(""))); $("#after").hidden = false
  } catch (e) { if (mine === turn) $("#pages").replaceChildren(el("div", e.message, "page")) }
}
/** Shows whatever the address says. */
function follow() {
  const to = location.hash.slice(1); spots[shown] = scrollY; shown = to; turn++; free.forEach(f => f()); free = []; document.querySelectorAll("img").forEach(i => URL.revokeObjectURL(i.src)); $("#pages").replaceChildren()
  const [, release, raw] = /^\/([^/]+)(?:\/(.*))?$/.exec(to) ?? []
  const chapter = release && shelf.items.find(i => i.release === release); let group; try { group = groups.get(decodeURIComponent(to)) } catch { }
  show(!!chapter); if (chapter) { scrollTo(0, 0); return read(chapter, raw) }
  if (group?.length > 1) series(group); else home(); scrollTo(0, spots[to] ?? 0); const title = [...document.querySelectorAll("#shelf h1")].at(-1); title.tabIndex = -1; title.focus({ preventScroll: true })
}
$("#back").onclick = () => { const i = shelf.items.find(i => i.release === shown.split("/")[1]), items = groups.get(i?.series); go(items?.length > 1 ? encodeURIComponent(i.series) : "") }

/** What needs you, from the owner's own computer. Nobody else gets an answer, so they see the shelf and nothing more. */
async function health() {
  const r = await fetch(here + "/state"), s = r.ok ? await r.json() : null, bad = s?.troubles.length; if (!s) return
  if (!bad) { fine = s.last_check ? ". Everything’s fine" : ". Not checked yet"; return }
  const list = el("ul"); s.troubles.slice(0, 20).forEach(t => list.append(el("li", `${t.file}: ${t.why.replaceAll("\n", "; ")}`))); if (bad > 20) list.append(el("li", `and ${bad - 20} more. Run ferry state`)); $("#how").append(el("b", `${many(bad, "file needs", "files need")} you`), list); $("#how").hidden = false
}
try {
  if (!globalThis.crypto?.subtle) throw Error("Browsers only check pages on a secure address. Open this on the computer that’s sharing, or run ferry copy on this one")
  const by = new TextDecoder().decode(await get(here + "/who", 64)); [shelf] = await Promise.all([whole(by, [here]), health().catch(() => {})]); groups = Map.groupBy(shelf.items, i => i.series || i.release)
  await catchUp(); addEventListener("hashchange", follow); follow()
  // Leaving sends the last page you saw. Coming back asks where you got to somewhere else.
  addEventListener("pagehide", send); document.addEventListener("visibilitychange", async () => { if (document.hidden) return send(); if (!mine || !$("#read").hidden) return; const was = JSON.stringify(places); await catchUp(); if (JSON.stringify(places) !== was && $("#read").hidden) follow() })
} catch (e) { $("h1").textContent = "This shelf didn’t open"; $("[role=status]").textContent = e.message }
