// One community: its members, wishes, ratings and rules. It runs on somebody's ferry and is the only place that decides for its own members.
// Everything is a signed message. Losing a community never closes a comic, because pages don't pass through here.
import { createServer } from "node:http"
import { signed } from "./ferry.js"
import { seal } from "./pack.mjs"

const DAY = 864e5, RANK = { owner: 3, moderator: 2, member: 1 }
/** Every state a wish can be in, and the only ways out. Anything not listed here is refused. */
export const WISH = { open: { claim: "claimed", fill: "filled", expire: "expired" }, claimed: { drop: "open", fill: "filled", expire: "expired" }, filled: {}, expired: {} }
export const move = (table, state, step) => table[state]?.[step] ?? (() => { throw Error(`It's already ${state}`) })()

export function community(key, { now = Date.now, wishDays = 90, claimDays = 30, newcomerDays = 3 } = {}) {
  const people = new Map([[key.id, { role: "owner", since: 0, by: null, last: 0 }]]), banned = new Map, wishes = new Map, stars = new Map, ears = new Set, log = []
  const no = m => { throw Error(m) }, rank = id => RANK[people.get(id)?.role] ?? 0
  const tell = e => { const raw = seal(key, JSON.stringify({ kind: "news", by: key.id, number: log.length + 1, ...e })); log.push(raw); for (const a of ears) a.write(`id: ${log.length}\ndata: ${raw}\n\n`) }
  // Time moves wishes on. It happens when somebody looks, so there are no timers to lose.
  const settle = w => { if (WISH[w.state].expire && now() > w.until) w.state = move(WISH, w.state, "expire"); else if (w.state === "claimed" && now() > w.claimUntil) { w.state = move(WISH, w.state, "drop"); w.claimer = null } return w }
  const wish = id => settle(wishes.get(id) ?? no("No such wish"))
  const drop = id => { for (const w of wishes.values()) w.votes.delete(id); for (const s of stars.values()) { const v = s.votes.get(id); if (v) { s.sum -= v; s.votes.delete(id) } } }
  const does = {
    invite: (m, me) => { if (rank(m.by) < 1) no("Members only"); if (banned.has(m.who)) no("Banned here"); if (!people.has(m.who)) people.set(m.who, { role: "member", since: now(), by: m.by, last: 0 }) },
    role: m => { if (rank(m.by) < 3 || !(m.role in RANK) || m.role === "owner") no("Only the owner can do that"); (people.get(m.who) ?? no("Not a member")).role = m.role },
    ban: m => { if (rank(m.by) < 2 || rank(m.by) <= rank(m.who)) no("You can't ban that person"); banned.set(m.who, m.why ?? ""); people.delete(m.who); drop(m.who); tell({ ban: m.who, why: m.why ?? "" }) },
    wish: m => { const id = m.work; if (typeof id !== "string" || !id || id.length > 200) no("Name the work"); const w = wishes.get(id); if (w && settle(w).state === "expired") wishes.delete(id); if (!wishes.has(id)) wishes.set(id, { work: id, want: m.want ?? "publish", state: "open", votes: new Set, until: 0 }); const x = wishes.get(id); if (x.state === "filled") no("Already here"); x.votes.add(m.by); x.until = now() + wishDays * DAY },
    claim: m => { const w = wish(m.work); w.state = move(WISH, w.state, "claim"); w.claimer = m.by; w.claimUntil = now() + claimDays * DAY; tell({ claimed: m.work }) },
    fill: m => { if (!/^[0-9a-f]{64}$/.test(m.release)) no("Say which release"); const w = wish(m.work); if (w.state === "claimed" && w.claimer !== m.by && rank(m.by) < 2) no("Somebody else is working on it"); w.state = move(WISH, w.state, "fill"); w.release = m.release; tell({ filled: m.work, release: m.release }) },
    rate: m => { if (!["story", "release"].includes(m.about) || !Number.isInteger(m.stars) || m.stars < 1 || m.stars > 5) no("One to five stars"); if (rank(m.by) < 2 && now() - people.get(m.by).since < newcomerDays * DAY) no("New members can rate after a few days"); const k = `${m.about}:${m.of}`, s = stars.get(k) ?? { sum: 0, votes: new Map }; s.sum += m.stars - (s.votes.get(m.by) ?? 0); s.votes.set(m.by, m.stars); stars.set(k, s) }
  }
  /** The only way in. Checks the seal, the ban list, membership and the order, then does one thing. */
  async function hear(raw) {
    const m = await signed(Buffer.from(raw), JSON.parse(JSON.parse(raw).body).by), me = people.get(m.by)
    if (banned.has(m.by)) no("Banned here"); if (!me) no("Members only"); if (m.to !== key.id) no("Meant for another community")
    if (!Object.hasOwn(does, m.kind)) no("Unknown"); if (!(Number.isInteger(m.number) && m.number > me.last)) no("Already heard"); me.last = m.number
    does[m.kind](m, me)
  }
  /** One signed line per wish for other beacons. They pass on totals, never who asked. */
  const totals = () => seal(key, JSON.stringify({ kind: "totals", by: key.id, members: people.size, at: now(), wishes: [...wishes.values()].map(settle).filter(w => w.state === "open" || w.state === "claimed").map(w => ({ work: w.work, want: w.want, votes: w.votes.size, state: w.state, until: w.until })) }))
  const score = (about, of) => { const s = stars.get(`${about}:${of}`), n = s?.votes.size ?? 0; return n < 5 ? { votes: n } : { votes: n, stars: +(s.sum / n).toFixed(1) } } // too few votes to mean anything
  const server = createServer((q, a) => {
    if (q.method === "POST") { let b = ""; q.on("data", d => { if ((b += d).length > 4096) q.destroy() }).on("end", () => hear(b).then(() => a.writeHead(202).end(), e => a.writeHead(403).end(e.message))); return }
    if (q.url === "/totals") return a.end(totals())
    a.writeHead(200, { "content-type": "text/event-stream", "cache-control": "no-store" }); a.flushHeaders(); for (let i = +(q.headers["last-event-id"] ?? log.length); i < log.length; i++) a.write(`id: ${i + 1}\ndata: ${log[i]}\n\n`); ears.add(a); q.on("close", () => ears.delete(a))
  })
  return { hear, totals, score, wish, server, ears, people, banned }
}

/** A person's side: sign one message for one community. */
export const speaker = (key, to) => { let number = 0; return (kind, more = {}) => seal(key, JSON.stringify({ kind, by: key.id, to, number: ++number, ...more })) }

/** Put several communities' totals side by side. They aren't added up, because one person can be in many. */
export async function gather(list, trusted) {
  const out = new Map
  for (const raw of list) { const by = JSON.parse(JSON.parse(raw).body).by; if (!trusted.has(by)) continue; const t = await signed(Buffer.from(raw), by); for (const w of t.wishes) { if (!out.has(w.work)) out.set(w.work, []); out.get(w.work).push({ community: by, votes: w.votes, of: t.members, state: w.state }) } }
  return out
}
