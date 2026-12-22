// One community: its members, wishes, ratings and rules. It runs on somebody's ferry and is the only place that decides for its own members.
// Everything is a signed message. Losing a community never closes a comic, because pages don't pass through here.
import { createServer } from "node:http"
import { signed, sha } from "./ferry.js"
import { seal } from "./pack.mjs"

const DAY = 864e5, RANK = { owner: 3, moderator: 2, member: 1 }
/** Every state a wish can be in, and the only ways out. Anything not listed here is refused. */
export const WISH = { open: { claim: "claimed", fill: "filled", expire: "expired" }, claimed: { drop: "open", fill: "filled", expire: "expired" }, filled: {}, expired: {} }
/** The same for a comment. "gone" keeps its place so replies still make sense, but the words are deleted. */
export const COMMENT = { waiting: { show: "shown", hide: "hidden", takeback: "gone" }, shown: { hide: "hidden", takeback: "gone" }, hidden: { show: "shown", takeback: "gone" }, gone: {} }
/** What you can say about a story, and about one copy of it. */
export const ANSWERS = { story: ["loved", "liked", "no"], release: ["good", "missing", "order", "blurry", "words"] }
export const move = (table, state, step) => table[state]?.[step] ?? (() => { throw Error(`It's already ${state}`) })()

/** `door` is who may join. "invite": a member asks them in. "open": anyone, and their first comment waits for a moderator.
 *  "pass": a website in `sites` vouches for its own signed-in people, so the site's normal login is all they ever see. */
export function community(key, { door = "invite", sites = new Set, perMinute = 6, seal: stamp = seal, now = Date.now, wishDays = 90, claimDays = 30, newcomerDays = 3 } = {}) {
  const people = new Map([[key.id, { role: "owner", since: 0, by: null, last: 0 }]]), banned = new Map, wishes = new Map, views = new Map, ears = new Set, log = [], talk = new Map, threads = new Map
  const no = m => { throw Error(m) }, rank = id => RANK[people.get(id)?.role] ?? 0
  const tell = e => { const raw = stamp(key, JSON.stringify({ kind: "news", by: key.id, number: log.length + 1, ...e })); log.push(raw); for (const a of ears) a.write(`id: ${log.length}\ndata: ${raw}\n\n`) }
  // Time moves wishes on. It happens when somebody looks, so there are no timers to lose.
  const settle = w => { if (WISH[w.state].expire && now() > w.until) w.state = move(WISH, w.state, "expire"); else if (w.state === "claimed" && now() > w.claimUntil) { w.state = move(WISH, w.state, "drop"); w.claimer = null } return w }
  const wish = id => settle(wishes.get(id) ?? no("No such wish"))
  const drop = id => { for (const w of wishes.values()) w.votes.delete(id); for (const v of views.values()) v.delete(id); for (const c of talk.values()) if (c.by === id && COMMENT[c.state].hide) c.state = "hidden" }
  const spot = id => talk.get(id) ?? no("No such comment"), step = (c, how) => { c.state = move(COMMENT, c.state, how); tell({ about: c.about }) }
  const does = {
    invite: (m, me) => { if (rank(m.by) < 1) no("Members only"); if (banned.has(m.who)) no("Banned here"); if (!people.has(m.who)) people.set(m.who, { role: "member", since: now(), by: m.by, last: 0 }) },
    role: m => { if (rank(m.by) < 3 || !(m.role in RANK) || m.role === "owner") no("Only the owner can do that"); (people.get(m.who) ?? no("Not a member")).role = m.role },
    ban: m => { if (rank(m.by) < 2 || rank(m.by) <= rank(m.who)) no("You can't ban that person"); banned.set(m.who, m.why ?? ""); people.delete(m.who); drop(m.who); tell({ ban: m.who, why: m.why ?? "" }) },
    wish: m => { const id = m.work; if (typeof id !== "string" || !id || id.length > 200) no("Name the work"); const w = wishes.get(id); if (w && settle(w).state === "expired") wishes.delete(id); if (!wishes.has(id)) wishes.set(id, { work: id, want: m.want ?? "publish", state: "open", votes: new Set, until: 0 }); const x = wishes.get(id); if (x.state === "filled") no("Already here"); x.votes.add(m.by); x.until = now() + wishDays * DAY },
    claim: m => { const w = wish(m.work); w.state = move(WISH, w.state, "claim"); w.claimer = m.by; w.claimUntil = now() + claimDays * DAY; tell({ claimed: m.work }) },
    fill: m => { if (!/^[0-9a-f]{64}$/.test(m.release)) no("Say which release"); const w = wish(m.work); if (w.state === "claimed" && w.claimer !== m.by && rank(m.by) < 2) no("Somebody else is working on it"); w.state = move(WISH, w.state, "fill"); w.release = m.release; tell({ filled: m.work, release: m.release }) },
    // Three answers, not five stars. People use stars as "loved it" or "hated it" anyway, and one tap gets far more answers.
    // A copy isn't a matter of taste, so it gets a different question: is anything wrong with it?
    rate: m => {
      if (!Object.hasOwn(ANSWERS, m.about) || !ANSWERS[m.about].includes(m.answer)) no("That isn't one of the answers"); if (typeof m.of !== "string" || !m.of || m.of.length > 200) no("Say what it's about")
      if (rank(m.by) < 2 && now() - people.get(m.by).since < newcomerDays * DAY) no("New members can rate after a few days"); const k = `${m.about}:${m.of}`; if (!views.has(k)) views.set(k, new Map); views.get(k).set(m.by, m.answer)
    },
    // A comment belongs to a release, or one page of it, never to a web address. So it's there on every site that asks this community.
    comment: (m, me, raw, id) => {
      if (!/^[0-9a-f]{64}$/.test(m.about)) no("Say what it's about"); if (typeof m.say !== "string" || !m.say.trim() || m.say.length > 2000) no("Between 1 and 2,000 characters"); if (typeof m.name !== "string" || !m.name.trim() || m.name.length > 40) no("Pick a name")
      if (m.page !== undefined && !(Number.isInteger(m.page) && m.page > 0)) no("Which page?"); if (m.reply && spot(m.reply).about !== m.about) no("That reply belongs somewhere else")
      me.times = (me.times ?? []).filter(t => now() - t < 6e4); if (me.times.length >= perMinute) no("Slow down a little"); me.times.push(now())
      const c = { id, by: m.by, about: m.about, at: now(), raw, state: door === "open" && !me.trusted && rank(m.by) < 2 ? "waiting" : "shown" }; talk.set(id, c); if (!threads.has(m.about)) threads.set(m.about, []); threads.get(m.about).push(c); tell({ about: m.about })
    },
    show: m => { if (rank(m.by) < 2) no("Moderators only"); const c = spot(m.comment); step(c, "show"); const p = people.get(c.by); if (p) p.trusted = true },
    hide: m => { const c = spot(m.comment); if (rank(m.by) < 2 || rank(m.by) < rank(c.by)) no("Moderators only"); step(c, "hide") },
    takeback: m => { const c = spot(m.comment); if (c.by !== m.by) no("That isn't yours"); c.raw = null; step(c, "takeback") }
  }
  /** Is this new person allowed in? A pass is a short note signed by a website: "this key is one of our signed-in people". */
  async function letIn(m) {
    if (door === "open") return people.set(m.by, { role: "member", since: now(), by: null, last: 0 })
    if (door === "pass" && m.pass) { const site = JSON.parse(JSON.parse(m.pass).body).by; if (!sites.has(site)) no("We don't know that website"); const p = await signed(new TextEncoder().encode(m.pass), site); if (p.kind !== "pass" || p.who !== m.by || p.to !== key.id || !(p.until > now())) no("That pass isn't yours, or it ran out"); return people.set(m.by, { role: "member", since: now(), by: site, last: 0 }) }
    no("Members only")
  }
  /** The only way in. Checks the seal, the ban list, membership and the order, then does one thing. */
  async function hear(raw) {
    const bytes = new TextEncoder().encode(raw), m = await signed(bytes, JSON.parse(JSON.parse(raw).body).by), id = await sha(bytes)
    if (banned.has(m.by)) no("Banned here"); if (m.to !== key.id) no("Meant for another community")
    if (!people.has(m.by)) await letIn(m); const me = people.get(m.by); if (!Object.hasOwn(does, m.kind)) no("Unknown"); if (!(Number.isInteger(m.number) && m.number > me.last)) no("Already heard"); me.last = m.number
    does[m.kind](m, me, raw, id); return id
  }
  /** One signed line per wish for other beacons. They pass on totals, never who asked. */
  const totals = () => seal(key, JSON.stringify({ kind: "totals", by: key.id, members: people.size, at: now(), wishes: [...wishes.values()].map(settle).filter(w => w.state === "open" || w.state === "claimed").map(w => ({ work: w.work, want: w.want, votes: w.votes.size, state: w.state, until: w.until })) }))
  /** Percentages, never an average, and nothing under five answers. Two people reporting the same fault is enough to show it. */
  const score = (about, of) => {
    const all = [...views.get(`${about}:${of}`)?.values() ?? []], n = all.length, share = (...a) => Math.round(all.filter(x => a.includes(x)).length / n * 100)
    if (about === "story") return n < 5 ? { votes: n } : { votes: n, liked: share("loved", "liked"), loved: share("loved") }
    const faults = ANSWERS.release.slice(1).filter(f => all.filter(x => x === f).length > 1); return { votes: n, ...n < 5 ? {} : { good: share("good") }, ...faults.length ? { faults } : {} }
  }
  /** Everything a website needs for one release. Each comment comes with its signed original, so nobody can put words in someone's mouth. */
  const about = (of, story) => ({ community: key.id, door, release: score("release", of), ...story ? { story: score("story", story) } : {}, comments: (threads.get(of) ?? []).filter(c => c.state !== "hidden").map(c => c.state === "shown" ? { id: c.id, at: c.at, state: c.state, raw: c.raw } : { id: c.id, at: c.at, state: c.state }) })
  const wanted = () => [...wishes.values()].map(settle).map(({ work, want, state, votes, release }) => ({ work, want, state, votes: votes.size, release }))
  const waiting = () => [...talk.values()].filter(c => c.state === "waiting").map(({ id, about, at, raw }) => ({ id, about, at, raw }))
  const serve = () => createServer((q, a) => {
    a.setHeader("access-control-allow-origin", "*"); const u = new URL(q.url, "http://x"), json = x => { a.setHeader("content-type", "application/json"); a.end(JSON.stringify(x)) }
    if (q.method === "POST") { let b = ""; q.on("data", d => { if ((b += d).length > 4096) q.destroy() }).on("end", () => hear(b).then(id => a.writeHead(202).end(id), e => a.writeHead(403).end(e.message))); return }
    if (q.url === "/totals") return a.end(totals()); if (u.pathname.startsWith("/about/")) return json(about(u.pathname.slice(7), u.searchParams.get("story"))); if (u.pathname === "/wishes") return json(wanted())
    if (u.pathname !== "/") return a.writeHead(404).end()
    a.writeHead(200, { "content-type": "text/event-stream", "cache-control": "no-store" }); a.flushHeaders(); for (let i = +(q.headers["last-event-id"] ?? log.length); i < log.length; i++) a.write(`id: ${i + 1}\ndata: ${log[i]}\n\n`); ears.add(a); q.on("close", () => ears.delete(a))
  })
  let server; return { hear, totals, score, wish, about, waiting, ears, people, banned, get server() { return server ??= serve() } }
}

/** A website's side: vouch for somebody who is signed in with you. Good for an hour. Your user list never leaves your server. */
export const pass = (site, who, to, until = Date.now() + 36e5) => seal(site, JSON.stringify({ kind: "pass", by: site.id, who, to, until }))

/** A person's side: sign one message for one community. */
export const speaker = (key, to) => { let number = 0; return (kind, more = {}) => seal(key, JSON.stringify({ kind, by: key.id, to, number: ++number, ...more })) }

/** Put several communities' totals side by side. They aren't added up, because one person can be in many. */
export async function gather(list, trusted) {
  const out = new Map
  for (const raw of list) { const by = JSON.parse(JSON.parse(raw).body).by; if (!trusted.has(by)) continue; const t = await signed(Buffer.from(raw), by); for (const w of t.wishes) { if (!out.has(w.work)) out.set(w.work, []); out.get(w.work).push({ community: by, votes: w.votes, of: t.members, state: w.state }) } }
  return out
}
