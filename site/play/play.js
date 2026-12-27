// A whole small network inside one browser. IndexedDB is the disk, and other tabs are other people's ferries.
// The client is the real one. Only fetch is pretend: it answers from the disk, or asks another tab.
const $ = s => document.querySelector(s), DAY = 864e5, WEB = "source.example", utf = new TextEncoder
const name = () => "tab-" + [...crypto.getRandomValues(new Uint8Array(4))].map(x => x.toString(16).padStart(2, "0")).join(""), born = Date.now() + Math.random()
let me = sessionStorage.ferry ??= name(), MINE = me + ".example"

/* The disk. One table: "place path" -> bytes. A place is the website or one tab's ferry. */
const ask = q => new Promise((ok, no) => { q.onsuccess = () => ok(q.result); q.onerror = () => no(q.error) })
let db; const files = (how = "readonly") => db.transaction("files", how).objectStore("files")
// IndexedDB can run out of room at commit, even after the request succeeded.
const saved = q => new Promise((ok, no) => {
  q.onerror = () => no(q.error)
  q.transaction.onabort = () => no(q.transaction.error)
  q.transaction.oncomplete = () => ok()
})
const put = (place, path, b) => saved(files("readwrite").put(b, `${place} ${path}`)), take = (place, path) => ask(files().get(`${place} ${path}`)), has = async (place, path) => await ask(files().getKey(`${place} ${path}`)) !== undefined
const under = place => IDBKeyRange.bound(place + " ", place + " \uffff"), wipe = () => saved(files("readwrite").clear())
async function start() {
  const q = indexedDB.open("last-ferry-play", 1); q.onupgradeneeded = () => q.result.createObjectStore("files"); db = await ask(q); db.onversionchange = () => db.close()
  const made = await take("about", "made"); if (made && Date.now() - made > DAY) await wipe() // last week's comic isn't yours to find
}

/* Other tabs. They answer for the pages they hold, the way another ferry would over the internet. */
const air = "BroadcastChannel" in globalThis ? new BroadcastChannel("last-ferry-play") : null, crew = new Map, calls = new Map; let call = 0
const say = m => air?.postMessage({ from: me, born, ...m })
if (air) air.onmessage = async ({ data: m }) => {
  if (m.from === me) { if (born > m.born) { me = sessionStorage.ferry = name(); MINE = me + ".example"; await refresh() } else hello(); return } // a duplicated tab copies the name too, so the newer one picks another
  if (m.kind === "here") { const fresh = !crew.has(m.from); crew.set(m.from, { at: Date.now(), have: m.have, of: m.of }); if (fresh) { hello(); draw() } else places() }
  if (m.kind === "bye" && crew.delete(m.from)) draw()
  if (m.kind === "want" && m.to === me) say({ kind: "give", to: m.from, id: m.id, bytes: await take(MINE, m.path) })
  if (m.kind === "give" && m.to === me) { calls.get(m.id)?.(m.bytes); calls.delete(m.id) }
  if (m.kind === "changed") await refresh()
  if (m.kind === "cleared") location.reload()
}
const fromTab = (path, host) => new Promise((ok, no) => { const id = ++call; calls.set(id, ok); say({ kind: "want", to: host.replace(".example", ""), id, path }); setTimeout(() => { if (calls.delete(id)) no(new TypeError("no answer")) }, 3000) })

const website = async path => { if (await take("about", "off")) throw new TypeError("switched off"); const b = await take(WEB, path); if (b && path === "f/" + await take("about", "bent")) { const c = b.slice(); c[c.length >> 1] ^= 1; return c } return b }
const fetch = pretend({ [WEB]: website, "*": (path, host) => host === MINE ? take(MINE, path) : fromTab(path, host) })
const docks = () => [MINE, WEB, ...[...crew.keys()].map(t => t + ".example")].map(h => "https://" + h)
