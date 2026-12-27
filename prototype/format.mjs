// Reads spec/format.json, the one description of every signed list and request, and checks lists against it.
import { readFileSync } from "node:fs"
const FORMAT = JSON.parse(readFileSync(new URL("../spec/format.json", import.meta.url)))
/** Each field is [type, what it means, whether it can be left out]. A type in brackets is a list of another shape. */
export const LISTS = Object.fromEntries(Object.entries(FORMAT.lists).map(([k, l]) => [k, { ...l, fields: Object.fromEntries(Object.entries(l.fields).map(([f, o]) => [f, [o.list ? [o.list] : o.type + (o.optional ? "?" : ""), o.what, !!o.optional]])) }]))
export const REQUESTS = FORMAT.requests.map(r => [r.method, r.path, r.who, r.what])
const is = {
  text: v => typeof v === "string", count: v => Number.isInteger(v) && v >= 0, key: v => /^[\w-]{43}$/.test(v), print: v => /^[0-9a-f]{64}$/.test(v),
  web: v => { try { return /^https?:$/.test(new URL(v).protocol) } catch { return false } }, any: v => v !== undefined, kind: v => /^(?=.{3,100}$)[a-z0-9][a-z0-9+._-]*\/[a-z0-9][a-z0-9+._-]*$/.test(v)
}
/** Everything wrong with a list. An empty answer means it fits, with no missing and no undocumented fields. */
export function problems(kind, it, where = kind) {
  if (!it || typeof it !== "object" || Array.isArray(it)) return [`${where} should be ${kind}`]
  const { fields } = FORMAT.lists[kind]
  const out = Object.keys(it).filter(k => !Object.hasOwn(fields, k)).map(k => `${where}.${k} isn't in the format`)
  for (const [k, field] of Object.entries(fields)) {
    const at = `${where}.${k}`, v = it[k], name = field.list ?? field.type
    if (!Object.hasOwn(it, k) || v === undefined) {
      if (!field.optional) out.push(at + " is missing")
      continue
    }
    if (field.list) {
      if (!Array.isArray(v)) { out.push(`${at} should be a list`); continue }
      if (field.least !== undefined && v.length < field.least) { out.push(`${at} needs at least ${field.least} entries`); continue }
      if (field.most !== undefined && v.length > field.most) { out.push(`${at} allows at most ${field.most} entries`); continue }
    }
    for (const [i, x] of (field.list ? v : [v]).entries()) {
      const path = field.list ? `${at}[${i}]` : at
      if (Object.hasOwn(LISTS, name)) out.push(...problems(name, x, path))
      else if (!is[name](x)) out.push(`${path} should be ${name}`)
    }
  }
  return out
}
