// One community: its members, wishes, ratings and rules. It runs on somebody's ferry and is the only place that decides for its own members.
// Everything is a signed message. Losing a community never closes a comic, because pages don't pass through here.
import { createServer } from "node:http"
import { signed, sha, newer } from "./ferry.js"
import { seal } from "./pack.mjs"

// Count Unicode scalar values just as the discussion core does, including non-BMP names.
const plain = (s, limit) => typeof s === "string" && s.trim() && !/[\p{Cc}\p{Cs}]/u.test(s) && [...s].length <= limit
// Includes two signed envelopes (message and pass), spare key proofs, and escaped comment text.
const POST_LIMIT = 48 * 1024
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
export function community(key, options) { return start(key, options) }
/** Restore the private admission records before accepting any messages. No post text is in this file. */
export async function restoreCommunity(key, options, bytes) {
  const saved = await signed(bytes, key.id)
  if (saved.kind !== "admissions" || saved.door !== (options?.door ?? "invite")) throw Error("Wrong membership backup")
  return start(key, options, saved)
}
function start(key, { door = "invite", sites = new Set, perMinute = 6, seal: stamp = seal, now = Date.now, wishDays = 90, claimDays = 30, newcomerDays = 3 } = {}, saved) {
  const people = new Map(saved?.people ?? [[key.id, { role: "owner", since: 0, by: null, last: 0 }]]), banned = new Map(saved?.banned), wishes = new Map, views = new Map, ears = new Set, log = [], talk = new Map, threads = new Map
  const no = m => { throw Error(m) }, sitesSeen = new Map(saved?.sitesSeen), refunds = new Map(saved?.refunds)
  const admissions = () => seal(key, { kind: "admissions", by: key.id, door, people: [...people], banned: [...banned], sitesSeen: [...sitesSeen], refunds: [...refunds] })
  const paid = (site, who, term) => Number.isSafeInteger(term) && term > (refunds.get(site + ":" + who) ?? -1)
  const active = p => p && !p.refunded && (p.until === undefined || now() < p.until) && (p.siteLock === undefined || sites.has(p.by) && sitesSeen.get(p.by) === p.siteLock)
  const members = () => new Map([...people].filter(([, p]) => active(p)))
  const rank = id => active(people.get(id)) ? RANK[people.get(id).role] : 0
  const tell = e => { const raw = stamp(key, { kind: "news", by: key.id, number: log.length + 1, ...e }); log.push(raw); for (const a of ears) a.write(`id: ${log.length}\ndata: ${raw}\n\n`) }
  // Time moves wishes on. It happens when somebody looks, so there are no timers to lose.
  const settle = w => { if (WISH[w.state].expire && now() > w.until) w.state = move(WISH, w.state, "expire"); else if (w.state === "claimed" && now() > w.claimUntil) { w.state = move(WISH, w.state, "drop"); w.claimer = null } return w }
  const wish = id => settle(wishes.get(id) ?? no("No such wish"))
  const drop = id => { for (const w of wishes.values()) w.votes.delete(id); for (const v of views.values()) v.delete(id); for (const c of talk.values()) if (c.by === id && COMMENT[c.state].hide) c.state = "hidden" }
  const spot = id => talk.get(id) ?? no("No such comment"), step = (c, how) => { c.state = move(COMMENT, c.state, how); tell({ about: c.about }) }
  const does = {
    invite: (m, me) => {
      if (door !== "invite") no("This community doesn't use invitations")
      if (banned.has(m.who)) no("Banned here")
      const was = people.get(m.who), until = m.until === undefined ? me.until : m.until
      if (until !== undefined && (!Number.isSafeInteger(until) || until <= now() || until > me.until)) no("Check the invitation's end date")
      if (active(was)) return
      if (was && me.role !== "owner" && (was.by !== m.by || was.role !== "member")) no("Only the owner or original inviter can renew this")
      people.set(m.who, { role: "member", since: now(), last: 0, ...was, by: m.by, until })
    },
    role: m => { if (rank(m.by) < 3 || !Object.hasOwn(RANK, m.role) || m.role === "owner") no("Only the owner can do that"); (people.get(m.who) ?? no("Not a member")).role = m.role },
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
      if (!/^[0-9a-f]{64}$/.test(m.about)) no("Say what it's about"); if (!plain(m.say, 2000)) no("Between 1 and 2,000 characters"); if (!plain(m.name, 40)) no("Pick a name")
      if (m.page !== undefined && !(Number.isInteger(m.page) && m.page > 0)) no("Which page?"); if (m.reply && spot(m.reply).about !== m.about) no("That reply belongs somewhere else")
      me.times = (me.times ?? []).filter(t => now() - t < 6e4); if (me.times.length >= perMinute) no("Slow down a little"); me.times.push(now())
      const c = { id, by: m.by, about: m.about, at: now(), raw, state: door === "open" && !me.trusted && rank(m.by) < 2 ? "waiting" : "shown" }; talk.set(id, c); if (!threads.has(m.about)) threads.set(m.about, []); threads.get(m.about).push(c); tell({ about: m.about })
    },
    show: m => { if (rank(m.by) < 2) no("Moderators only"); const c = spot(m.comment); step(c, "show"); const p = people.get(c.by); if (p) p.trusted = true },
    hide: m => { const c = spot(m.comment); if (rank(m.by) < 2 || rank(m.by) < rank(c.by)) no("Moderators only"); step(c, "hide") },
    takeback: m => { const c = spot(m.comment); if (c.by !== m.by) no("That isn't yours"); c.raw = null; step(c, "takeback") }
  }
  async function checkPass(raw) {
    const site = JSON.parse(JSON.parse(raw).body).by
    if (!sites.has(site)) no("We don't know that website")
    return signed(Buffer.from(raw), site)
  }
  /** Check all signatures before touching membership. Two simultaneous renewals must see each other's numbers. */
  async function hear(raw) {
    const bytes = new TextEncoder().encode(raw), m = await signed(bytes, JSON.parse(JSON.parse(raw).body).by), id = await sha(bytes)
    const p = door === "pass" && m.pass ? await checkPass(m.pass) : null
    if (banned.has(m.by)) no("Banned here"); if (m.to !== key.id) no("Meant for another community")
    if (door === "pass" && m.kind === "refund") {
      if (!sites.has(m.by) || typeof m.who !== "string" || !/^[A-Za-z0-9_-]{43}$/.test(m.who) || !Number.isSafeInteger(m.term) || m.term < 0) no("Invalid refund notice")
      if (m.lock < (sitesSeen.get(m.by) ?? 0)) no("Replaced key")
      sitesSeen.set(m.by, m.lock)
      const target = m.by + ":" + m.who
      refunds.set(target, Math.max(m.term, refunds.get(target) ?? -1))
      const member = people.get(m.who)
      if (member?.by === m.by && member.term <= m.term) member.refunded = true
      return id
    }
    if (!Object.hasOwn(does, m.kind)) no("Unknown")
    // Expiry suspends access. Keep the last number, key, and posting limits across renewals.
    const was = people.get(m.by), me = was ?? { role: "member", since: now(), by: null, last: 0 }
    if (m.lock < (me.lock ?? 0)) no("Replaced key")
    if (!(Number.isSafeInteger(m.number) && m.number > 0 && newer(m, { lock: me.lock ?? 0, number: me.last }) > 0)) no("Already heard")
    if (p && m.by !== key.id) {
      if (p.kind !== "pass" || p.who !== m.by || p.to !== key.id || !Number.isSafeInteger(p.until) || p.until <= now() || !sites.has(p.by)) no("That pass isn't yours, or it ran out")
      if (p.lock < (sitesSeen.get(p.by) ?? 0)) no("Replaced key")
      if (!paid(p.by, m.by, p.term ?? 0)) no("This membership was refunded")
      if (me.by === p.by && (p.term ?? 0) < me.term) no("Old membership term")
      sitesSeen.set(p.by, p.lock)
      Object.assign(me, { by: p.by, until: p.until, siteLock: p.lock, term: p.term ?? 0, refunded: false })
    } else if (!active(was) && door !== "open") no(was ? "Membership expired" : "Members only")
    people.set(m.by, me)
    me.lock = m.lock; me.last = m.number
    does[m.kind](m, me, raw, id); return id
  }
  /** One signed line per wish for other beacons. They pass on totals, never who asked. */
  const totals = () => seal(key, { kind: "totals", by: key.id, members: members().size, at: now(), wishes: [...wishes.values()].map(settle).filter(w => w.state === "open" || w.state === "claimed").map(w => ({ work: w.work, want: w.want, votes: w.votes.size, state: w.state, until: w.until })) })
  /** Percentages, never an average, and nothing under five answers. Two people reporting the same fault is enough to show it. */
  const score = (about, of) => {
    const all = [...views.get(`${about}:${of}`)?.values() ?? []], n = all.length, share = (...a) => Math.round(all.filter(x => a.includes(x)).length / n * 100)
    if (about === "story") return n < 5 ? { votes: n } : { votes: n, liked: share("loved", "liked"), loved: share("loved") }
    const faults = ANSWERS.release.slice(1).filter(f => all.filter(x => x === f).length > 1); return { votes: n, ...n < 5 ? {} : { good: share("good") }, ...faults.length ? { faults } : {} }
  }
  /** Everything a website needs for one release. Each comment comes with its signed original, so nobody can put words in someone's mouth. */
  const about = (of, story, start = 0, limit = Infinity) => {
    const all = threads.get(of) ?? [], comments = []
    // Offsets count original slots, so hiding an earlier comment never skips the next one.
    let i = start
    while (i < all.length && comments.length < limit) {
      const c = all[i++]
      if (c.state !== "hidden") comments.push(c.state === "shown" ? { id: c.id, at: c.at, state: c.state, raw: c.raw } : { id: c.id, at: c.at, state: c.state })
    }
    while (i < all.length && all[i].state === "hidden") i++
    return { community: key.id, door, release: score("release", of), ...story ? { story: score("story", story) } : {}, comments, next: i < all.length ? i : null }
  }
  const wanted = () => [...wishes.values()].map(settle).map(({ work, want, state, votes, release }) => ({ work, want, state, votes: votes.size, release }))
  const waiting = () => [...talk.values()].filter(c => c.state === "waiting").map(({ id, about, at, raw }) => ({ id, about, at, raw }))
  const serve = () => createServer((q, a) => {
    a.setHeader("access-control-allow-origin", "*"); const u = new URL(q.url, "http://x"), json = x => { a.setHeader("content-type", "application/json"); a.end(JSON.stringify(x)) }
    if (q.method === "POST") {
      let size = 0
      const chunks = []
      q.on("data", d => {
        if ((size += d.length) <= POST_LIMIT) chunks.push(d)
        else if (!a.writableEnded) a.writeHead(413).end("Message too large")
      }).on("end", () => {
        if (size <= POST_LIMIT) hear(Buffer.concat(chunks).toString("utf8")).then(id => a.writeHead(202).end(id), e => a.writeHead(403).end(e.message))
      })
      return
    }
    if (q.url === "/totals") return a.end(totals())
    if (u.pathname.startsWith("/about/")) {
      const start = Number(u.searchParams.get("start") ?? 0), limit = Number(u.searchParams.get("limit") ?? 100)
      if (!Number.isSafeInteger(start) || start < 0 || !Number.isSafeInteger(limit) || limit < 1 || limit > 100) return a.writeHead(400).end("Use a whole offset and 1 to 100 comments")
      return json(about(u.pathname.slice(7), u.searchParams.get("story"), start, limit))
    }
    if (u.pathname === "/wishes") return json(wanted())
    if (u.pathname !== "/") return a.writeHead(404).end()
    a.writeHead(200, { "content-type": "text/event-stream", "cache-control": "no-store" }); a.flushHeaders(); for (let i = +(q.headers["last-event-id"] ?? log.length); i < log.length; i++) a.write(`id: ${i + 1}\ndata: ${log[i]}\n\n`); ears.add(a); q.on("close", () => ears.delete(a))
  })
  let server; return { hear, admissions, totals, score, wish, about, waiting, ears, get people() { return members() }, banned, get server() { return server ??= serve() } }
}

/** A website's side: vouch for somebody who is signed in with you. Good for an hour. Your user list never leaves your server. */
export const pass = (site, who, to, until = Date.now() + 36e5, term = 0) => seal(site, { kind: "pass", by: site.id, who, to, until, term })
/** A refund cancels every pass for this reader at this site through this term. */
export const refund = (site, who, to, term) => seal(site, { kind: "refund", by: site.id, who, to, term })

/** A person's side: sign one message for one community. */
export const speaker = (key, to) => { let number = 0; return (kind, more = {}) => seal(key, { kind, by: key.id, to, number: ++number, ...more }) }

/** Put several communities' totals side by side. They aren't added up, because one person can be in many. */
export async function gather(list, trusted) {
  const out = new Map
  for (const raw of list) { const by = JSON.parse(JSON.parse(raw).body).by; if (!trusted.has(by)) continue; const t = await signed(Buffer.from(raw), by); for (const w of t.wishes) { if (!out.has(w.work)) out.set(w.work, []); out.get(w.work).push({ community: by, votes: w.votes, of: t.members, state: w.state }) } }
  return out
}
