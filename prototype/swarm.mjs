// Ferries sharing one release while they are still downloading it. Real HTTP, no central scheduler.
import { createServer } from "node:http"; import { mkdirSync, writeFileSync, readFileSync, existsSync, renameSync } from "node:fs"
import { get, signed, sha, sound } from "./ferry.js"; import { newKey, seal } from "./pack.mjs"
const PRINT = /^[0-9a-f]{64}$/, nap = ms => new Promise(r => setTimeout(r, ms)), up = s => new Promise(ok => s.listen(0, "127.0.0.1", () => ok(`http://127.0.0.1:${s.address().port}`))), json = (a, x) => a.end(JSON.stringify(x))
/** The beacon's list of who carries what. A claim is signed by the ferry, checked by calling back, and runs out unless the same ferry renews it. */
export async function claims({ lease = 1000, company = at => new URL(at).host } = {}) {
  const book = new Map, rowFor = r => { const row = book.get(r) ?? new Map; for (const [at, c] of row) if (c.till < Date.now()) row.delete(at); book.set(r, row); return row }
  // Does that address answer with this key, and does it know the release? Nobody can sign up someone else's address.
  const answers = async (at, by, r) => { try { await get(`${at}/have/${r}`, 1024); return new TextDecoder().decode(await get(`${at}/who`, 64)) === by } catch { return false } }
  const s = createServer(async (q, a) => {
    const [, what, r] = q.url.split("/"); if (!PRINT.test(r)) return a.writeHead(400).end()
    if (what === "fleet") return json(a, [...rowFor(r).keys()])
    if (what === "spread") { const row = rowFor(r); return json(a, { copies: row.size, companies: [...new Set([...row.keys()].map(company))] }) }
    let raw = "", c; for await (const d of q) if ((raw += d).length > 1000) return q.destroy()
    try { c = await signed(Buffer.from(raw), JSON.parse(JSON.parse(raw).body).by); if (c.kind !== what || c.release !== r || !Number.isInteger(c.number)) throw 0 } catch { return a.writeHead(400).end() }
    const row = rowFor(r), old = row.get(c.at), same = old?.by === c.by
    if (same && c.number <= old.number) return a.writeHead(409).end() // an old message played again
    if (what === "leave") { if (same) row.delete(c.at); return a.writeHead(same ? 200 : 403).end() }
    if (!same && !await answers(c.at, c.by, r)) return a.writeHead(409).end()
    row.set(c.at, { by: c.by, number: c.number, till: Date.now() + lease }); a.end()
  }); const url = await up(s); return { url, stop: () => { s.close(); s.closeAllConnections() } }
}
/** One ferry. `slots` is how many pages it will send at once, `pace` pretends to be a slower line. `lie` is for tests. */
export async function ferry({ dir, beacon, slots = 4, pace = 0, lie = false, lease = 1000, key = newKey() }) {
  mkdirSync(dir + "/f", { recursive: true }); mkdirSync(dir + "/r", { recursive: true })
  const mine = new Map, me = { sent: 0, early: 0, bad: 0, busy: 0, live: true }, beat = []
  const s = createServer(async (q, a) => { const [, what, x] = q.url.split("/"); if (what === "who") return a.end(key.id); if (!PRINT.test(x)) return a.writeHead(404).end()
    if (what === "have") { const m = mine.get(x); return m ? a.end(lie ? Buffer.alloc(m.bits.length, 255) : m.bits) : a.writeHead(404).end() } // one bit per page
    if (what === "r") return existsSync(`${dir}/r/${x}`) ? a.end(readFileSync(`${dir}/r/${x}`)) : a.writeHead(404).end()
    if (!lie && !existsSync(`${dir}/f/${x}`)) return a.writeHead(404).end(); if (me.busy >= slots) return a.writeHead(503).end()
    me.busy++; await nap(pace); me.busy--; if (!me.live) return a.destroy(); me.sent++; if ([...mine.values()].some(m => m.left)) me.early++
    const [r, m] = [...mine].find(([r]) => r === q.headers["x-release"]) ?? []; if (m) a.setHeader("x-have", (lie ? Buffer.alloc(m.bits.length, 255) : m.bits).toString("base64")); a.end(lie ? Buffer.from("not the page you wanted") : readFileSync(`${dir}/f/${x}`)) })
  me.url = await up(s); me.stop = () => { me.live = false; beat.forEach(clearInterval); s.close(); s.closeAllConnections() }
  let count = 0; me.say = (kind, release) => seal(key, JSON.stringify({ kind, by: key.id, at: me.url, release, number: ++count }))
  /** Carry a release. Resolves when every page is here. Anyone can already fetch the pages we have. */
  me.carry = async (release, by, { docks = [], hands = 4, on } = {}) => {
    const fleet = async () => (await fetch(`${beacon}/fleet/${release}`).then(r => r.json()).catch(() => [])).filter(u => u !== me.url); let raw = existsSync(`${dir}/r/${release}`) ? readFileSync(`${dir}/r/${release}`) : null; if (raw && await sha(raw) !== release) raw = null
    while (!raw && me.live) { for (const u of [...docks, ...await fleet()]) try { const b = await get(`${u}/r/${release}`, 4 << 20); if (await sha(b) === release) { raw = b; break } } catch {} if (!raw) await nap(50) } if (!raw) return
    const { pages } = await signed(raw, by); if (!sound(pages)) throw Error("bad manifest"); writeFileSync(`${dir}/r/${release}`, raw)
    const m = { bits: Buffer.alloc(Math.ceil(pages.length / 8)), left: 0 }, got = i => m.bits[i >> 3] >> (i & 7) & 1, mark = i => { m.bits[i >> 3] |= 1 << (i & 7) }
    for (let i = 0; i < pages.length; i++) if (existsSync(`${dir}/f/${pages[i].print}`) && await sha(readFileSync(`${dir}/f/${pages[i].print}`)) === pages[i].print) mark(i); else m.left++
    mine.set(release, m); const claim = () => fetch(`${beacon}/claim/${release}`, { method: "POST", body: me.say("claim", release) }).catch(() => {}); await claim(); beat.push(setInterval(claim, lease / 3))
    const peers = new Map, banned = new Set, flying = new Set, rest = new Map
    const look = async () => { const all = await fleet(), now = new Set(all); for (const u of peers.keys()) if (!now.has(u)) peers.delete(u); await Promise.all(all.filter(u => !banned.has(u)).sort(() => Math.random() - .5).slice(0, 8).map(async u => { try { peers.set(u, await get(`${u}/have/${release}`, 1024)) } catch { peers.delete(u) } })) }
    const hand = async () => { while (m.left && me.live) { const now = Date.now(), open = u => !banned.has(u) && (rest.get(u) ?? 0) < now, ps = [...peers].filter(([u]) => open(u)), ds = docks.filter(open); let best = -1, low = 1e9, from
        for (let i = 0; i < pages.length; i++) { if (got(i) || flying.has(i)) continue; const who = ps.filter(([, b]) => b[i >> 3] >> (i & 7) & 1); if (!who.length && !ds.length) continue; const v = who.length + Math.random() * .9; if (v < low) { low = v; best = i; from = who.length ? who[Math.floor(Math.random() * who.length)][0] : ds[Math.floor(Math.random() * ds.length)] } } // rarest first
        if (best < 0) { await nap(15 + Math.random() * 15); continue }
        const p = pages[best]; flying.add(best); try { const b = await get(`${from}/f/${p.print}`, p.bytes, { "x-release": release }, h => { const v = h.get("x-have"), x = v && Buffer.from(v, "base64"); if (x?.length === m.bits.length && !docks.includes(from)) peers.set(from, x) }); if (await sha(b) !== p.print) { me.bad++; banned.add(from); peers.delete(from) } else { writeFileSync(`${dir}/f/${p.print}.part`, b); renameSync(`${dir}/f/${p.print}.part`, `${dir}/f/${p.print}`); if (!got(best)) { mark(best); m.left--; on?.(m.left) } } } catch { rest.set(from, Date.now() + 20 + Math.random() * 40) } flying.delete(best) } }
    await look(); let looking = false; const eye = setInterval(async () => { if (looking) return; looking = true; await look(); looking = false }, 250); beat.push(eye); await Promise.all(Array.from({ length: hands }, hand)); clearInterval(eye); return me }
  /** Volunteer. Ten copies at one company count as one. If fewer than `want` companies hold it and ours isn't one of them, wait a random moment, look again, then step in. */
  me.tend = (release, by, { want = 3, wait = 400, company = new URL(me.url).host } = {}) => { const t = setInterval(async () => { if (mine.has(release) || me.thinking) return; me.thinking = true
    const needed = () => fetch(`${beacon}/spread/${release}`).then(r => r.json()).then(x => x.companies.length < want && !x.companies.includes(company), () => false)
    if (await needed()) { await nap(Math.random() * wait); if (me.live && await needed()) await me.carry(release, by) } me.thinking = false }, 100); beat.push(t) }
  me.left = r => mine.get(r)?.left; return me }
