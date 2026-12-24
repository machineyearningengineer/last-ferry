// A library is one signed list that points at other people's releases. Copying from one never re-signs anything.
import { mkdirSync, writeFileSync, readFileSync, existsSync, renameSync, statSync } from "node:fs"
import { get, signed, sha, any, more, shelf, sound, newer } from "./ferry.js"; import * as dock from "./pack.mjs"
const PRINT = /^[0-9a-f]{64}$/, KEY = /^[\w-]{43}$/, MB = 1 << 20
const put = (path, b) => { writeFileSync(path + ".part", b); renameSync(path + ".part", path) }
const same = print => async b => { if (await sha(b) !== print) throw Error("changed"); return b }
/** Signs a shelf. A long one is put down in parts. Any cut will do, and Ferry's own program makes cleverer ones. */
export function share(dir, key, { name, number, items }) {
  if (items.length <= 256) return dock.put(dir, key, { kind: "library", by: key.id, name, number, items })
  mkdirSync(`${dir}/f`, { recursive: true }); const parts = []
  for (let i = 0; i < items.length; i += 256) { const raw = JSON.stringify(items.slice(i, i + 256)), print = dock.sha(raw); put(`${dir}/f/${print}`, raw); parts.push(print) }
  return dock.put(dir, key, { kind: "library", by: key.id, name, number, items: [], parts })
}
export async function visit(at, by) {
  const it = await shelf(by, [at])
  if (it.kind !== "library" || !it.items.every(i => KEY.test(i.from) && PRINT.test(i.release))) throw Error("Not a library")
  return { ...it, items: it.items.map(i => ({ ...i, docks: more([at], i.docks) })) }
}
/** The manifest for one item, checked against its fingerprint and its own publisher's seal, not the library's. */
const manifest = async i => { const [raw] = await any(i.docks, "f/" + i.release, 4 * MB, same(i.release)), r = await signed(raw, i.from); if (!sound(r.files)) throw Error("bad manifest"); return { raw, ...r } }
/** How much of these works is already here? Reads fingerprints only, never pages. */
export async function compare(dir, items) {
  const works = [], seen = new Set
  for (const i of items) { const r = await manifest(i), w = { item: i, r, title: r.title, pages: r.files.length, have: 0, need: [], bytes: 0 }
    for (const p of r.files) if (existsSync(`${dir}/f/${p.print}`) || seen.has(p.print)) w.have++; else { seen.add(p.print); w.need.push(p); w.bytes += p.bytes }
    works.push(w) }
  return { works, pages: works.reduce((n, w) => n + w.pages, 0), have: works.reduce((n, w) => n + w.have, 0), bytes: works.reduce((n, w) => n + w.bytes, 0) }
}
/** Copy what's missing. Safe to stop and run again. */
export async function copy(dir, items, limit = Infinity) {
  const plan = await compare(dir, items); if (plan.bytes > limit) throw Error(`Needs ${plan.bytes} bytes, the limit is ${limit}`)
  for (const d of ["by", "f"]) mkdirSync(`${dir}/${d}`, { recursive: true })
  for (const { item, r, need } of plan.works) {
    for (const p of need) put(`${dir}/f/${p.print}`, (await any(more(item.docks, r.docks), "f/" + p.print, p.bytes, same(p.print)))[0])
    put(`${dir}/f/${item.release}`, r.raw)
    // Pass on the publisher's own note, so other apps can open this work from here. Never go backwards.
    const note = `by/${item.from}.json`, mine = existsSync(`${dir}/${note}`) ? (await signed(readFileSync(`${dir}/${note}`), item.from)) : { lock: 0, number: 0 }
    await any(item.docks, note, 8192, async b => { const n = await signed(b, item.from); if (n.list === item.release && newer(n, mine) > 0) put(`${dir}/${note}`, b) }).catch(() => {})
  }
  return plan
}
/** Does that dock really hold it? Ask for a few random pages and check them, instead of believing it. */
export async function audit(at, item, sample = 5) {
  const r = await manifest(item), pick = r.files.map(p => [Math.random(), p]).sort((a, b) => a[0] - b[0]).slice(0, sample).map(x => x[1])
  const good = await Promise.all(pick.map(p => get(`${at}/f/${p.print}`, p.bytes).then(same(p.print)).then(() => 1, () => 0))); return { asked: pick.length, good: good.reduce((a, b) => a + b, 0) }
}
export const size = (dir, prints) => [...new Set(prints)].reduce((n, p) => n + (existsSync(`${dir}/f/${p}`) ? statSync(`${dir}/f/${p}`).size : 0), 0)
