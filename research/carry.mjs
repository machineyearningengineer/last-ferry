// Who repairs a missing copy when nobody is in charge? A seeded simulation, not a network test.
// node carry.mjs            runs every rule and seed in parallel and prints one table
import { createHash } from "node:crypto"
import { Worker, isMainThread, parentPort, workerData } from "node:worker_threads"
const NODES = 60, HOSTS = 6, RELEASES = 600, COPIES = 3, COPY_TIME = 10, END = 120, STEP = 12
const RULES = ["everyone at once", "random wait", "ranked"], SEEDS = [1, 2, 3, 4, 5]
const host = n => n % HOSTS                                   // six hosting companies, ten holders on each
function run(rule, seed) {
  let s = seed * 7919; const rnd = () => { s = s + 0x6D2B79F5 | 0; let t = Math.imul(s ^ s >>> 15, 1 | s); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296 }
  const delay = () => 1 + Math.floor(rnd() * 8)               // news reaches each holder 1 to 8 ticks late
  const nodes = [...Array(NODES).keys()], up = nodes.filter(n => host(n) !== 0)   // company 0 fails at tick 0
  const quiet = new Set(up.filter(() => rnd() < .08))         // healthy, but look dead until tick 40
  const out = { needed: 0, made: 0, gone: 0, short: 0, sharing: 0, stopped: 0, last: 0, releases: 0 }
  for (let r = 0; r < RELEASES; r++) {
    const key = createHash("sha256").update(`${seed}:${r}`).digest()
    const score = n => createHash("sha256").update(key).update(`${n}`).digest().readUInt32BE()
    const order = nodes.map(n => [score(n), n]).sort((a, b) => a[0] - b[0]).map(x => x[1])
    const first = []; for (const n of order) if (first.length < COPIES && (rule !== "ranked" || !first.some(h => host(h) === host(n)))) first.push(n)
    const alive = first.filter(h => host(h) !== 0); if (alive.length === COPIES) continue
    out.releases++; if (!alive.length) { out.gone++; continue }
    const pulled = r % 20 === 0 ? 10 : Infinity               // some are withdrawn while repair is running
    const loss = new Map(up.map(n => [n, delay()])), pull = new Map(up.map(n => [n, pulled + delay()])), wait = new Map(up.map(n => [n, Math.floor(rnd() * 40)]))
    const claims = []; let final = [...alive]
    for (let t = 0; t < END; t++) {
      for (const c of claims) if (c.end === t) { if (t >= pull.get(c.n)) { c.off = true; out.stopped++ } else { final.push(c.n); if (pulled === Infinity) out.last = Math.max(out.last, t) } }
      const seen = alive.filter(h => t >= 40 || !quiet.has(h))
      for (const n of up) {
        const waited = t - loss.get(n)
        if (waited < 0 || t >= pull.get(n) || alive.includes(n) || claims.some(c => c.n === n)) continue
        if (rule === "random wait" && waited < wait.get(n)) continue
        const have = [...seen, ...claims.filter(c => !c.off && t >= c.at + c.lag[n]).map(c => c.n)], short = COPIES - have.length
        if (short <= 0) continue
        if (rule === "ranked") {                              // best score goes first; the next steps up every 12 ticks
          const used = new Set(have.map(host)); if (used.has(host(n))) continue
          let ahead = 0; for (const x of order) { if (x === n) break; if (host(x) !== 0 && !used.has(host(x))) ahead++ }
          if (ahead >= short + Math.floor(waited / STEP)) continue
        }
        claims.push({ n, at: t, end: t + COPY_TIME, lag: nodes.map(delay) }); if (pulled === Infinity) out.made++
      }
    }
    if (pulled === Infinity) { out.needed += COPIES - alive.length; if (final.length < COPIES) out.short++; if (new Set(final.map(host)).size < COPIES) out.sharing++ }
  }
  return out
}
if (!isMainThread) parentPort.postMessage(run(...workerData))
else {
  const all = await Promise.all(RULES.map(rule => Promise.all(SEEDS.map(seed => new Promise((ok, no) => new Worker(new URL(import.meta.url), { workerData: [rule, seed] }).on("message", ok).on("error", no))))))
  console.table(Object.fromEntries(RULES.map((rule, i) => { const sum = k => all[i].reduce((a, r) => a + r[k], 0)
    return [rule, { "releases hit": sum("releases"), "lost outright": sum("gone"), "copies needed": sum("needed"), "copies made": sum("made"), ratio: +(sum("made") / sum("needed")).toFixed(2), "still short": sum("short"), "copies share a company": sum("sharing"), "withdrawn copies stopped at the end": sum("stopped"), "last repair, ticks": Math.max(...all[i].map(r => r.last)) }] })))
}
