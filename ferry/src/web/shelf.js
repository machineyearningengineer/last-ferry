// Shows a shelf and reads from it. Every page is checked by ferry.js before it's drawn.
import { get, signed, sha, sound, page } from "/ferry.js"
const $ = s => document.querySelector(s), here = location.origin, el = (tag, text, name) => { const e = document.createElement(tag); if (text) e.textContent = text; if (name) e.className = name; return e }
const lists = new Map, open = i => { if (!lists.has(i.release)) lists.set(i.release, (async () => { const raw = await get(`${here}/r/${i.release}`, 4 << 20); if (await sha(raw) !== i.release) throw Error("This list was changed"); const r = await signed(raw, i.from); if (!sound(r.pages)) throw Error("This list is broken"); return { ...r, docks: [here] } })()); return lists.get(i.release) }
const draw = async (r, n, into) => { const [blob] = await page(r, n), img = new Image; img.src = URL.createObjectURL(blob); img.alt = r.pages[n].alt ?? ""; await img.decode(); into.replaceChildren(img); into.classList.add("in") }
const near = (margin, run) => new IntersectionObserver((all, eye) => all.forEach(e => { if (e.isIntersecting) { eye.unobserve(e.target); run(e.target) } }), { rootMargin: margin })
const covers = near("300px", async e => { try { await draw(await open(e.item), 0, e) } catch { e.textContent = "" } })
let spot = 0, turn = 0
async function read(i) {
  spot = scrollY; const mine = ++turn; $("#shelf").hidden = true; $("#read").hidden = false; $("#pages").replaceChildren(); $("#bar span").textContent = i.title; $("#bar output").textContent = ""; scrollTo(0, 0); $("#back").focus()
  try {
    const r = await open(i); if (mine !== turn) return
    const load = near("1800px", e => draw(r, e.n, e).catch(x => { e.textContent = `Page ${e.n + 1}: ${x.message}` })), seen = new IntersectionObserver(all => all.forEach(e => { if (e.isIntersecting) $("#bar output").textContent = `${e.target.n + 1} of ${r.pages.length}` }), { rootMargin: "-45% 0px -45% 0px" })
    for (const n of r.pages.keys()) { const e = el("div", "", "page"); e.n = n; $("#pages").append(e); load.observe(e); seen.observe(e) }
  } catch (e) { $("#pages").textContent = e.message }
}
const back = () => { turn++; document.querySelectorAll("#pages img").forEach(i => URL.revokeObjectURL(i.src)); $("#pages").replaceChildren(); $("#read").hidden = true; $("#shelf").hidden = false; scrollTo(0, spot) }
$("#back").onclick = () => history.back(); addEventListener("popstate", back)
// Only the computer that's sharing gets an answer to this. Everybody else sees the shelf and nothing more.
const size = n => { const i = Math.min(4, Math.floor(Math.log10(Math.max(n, 1)) / 3)); return `${Math.round(n / 1000 ** i)} ${["bytes", "KB", "MB", "GB", "TB"][i]}` }
fetch(here + "/state").then(r => r.ok ? r.json() : null).then(s => {
  if (!s) return; const days = s.last_check && Math.floor((Date.now() / 1000 - s.last_check) / 86400), bad = s.troubles.length
  const checked = s.last_check ? days ? `Last checked ${days} ${days === 1 ? "day" : "days"} ago` : "Checked today" : "Run ferry check to read every page"
  $("#how").append(el("b", bad ? `${bad} ${bad === 1 ? "file needs" : "files need"} you` : s.last_check ? "Everything’s fine" : "Not checked yet"), el("p", `${size(s.bytes)} kept, ${size(s.bytes_free)} free. ${checked}`)); $("#how").classList.toggle("bad", bad > 0)
  if (bad) { const list = el("ul"); s.troubles.slice(0, 20).forEach(t => list.append(el("li", `${t.file}: ${t.why.replaceAll("\n", "; ")}`))); if (bad > 20) list.append(el("li", `and ${bad - 20} more. Run ferry state`)); $("#how").append(list) } $("#how").hidden = false
}).catch(() => {})
try {
  if (!globalThis.crypto?.subtle) throw Error("Browsers only check pages on a secure address. Open this on the computer that’s sharing, or run ferry copy on this one")
  const by = new TextDecoder().decode(await get(here + "/who", 64)), shelf = await signed(await get(here + "/library.json", 16 << 20), by), groups = Map.groupBy(shelf.items, i => i.series ?? "")
  $("h1").textContent = document.title = shelf.name; $("[role=status]").textContent = `${shelf.items.length} ${shelf.items.length === 1 ? "work" : "works"}`
  for (const [series, items] of groups) { if (series) $("#all").append(el("h2", series)); const row = el("div", "", "row"); for (const i of items) { const b = el("button"), c = el("div", "", "cover"); c.item = i; b.type = "button"; b.append(c, el("b", i.title)); b.onclick = () => { history.pushState(1, ""); read(i) }; row.append(b); covers.observe(c) } $("#all").append(row) }
  if (!shelf.items.length) $("[role=status]").textContent = "Nothing here yet"
} catch (e) { $("h1").textContent = "This shelf didn’t open"; $("[role=status]").textContent = e.message }
