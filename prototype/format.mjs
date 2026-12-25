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
  const { fields } = LISTS[kind], out = Object.keys(it).filter(k => !(k in fields)).map(k => `${where}.${k} isn't in the format`)
  for (const [k, [type, , optional]] of Object.entries(fields)) {
    const v = it[k], at = `${where}.${k}`, list = Array.isArray(type), name = list ? type[0] : type.replace("?", "")
    if (v === undefined) { if (!optional && !(typeof type === "string" && type.endsWith("?"))) out.push(at + " is missing"); continue }
    for (const [i, x] of (list ? Array.isArray(v) ? v : [Symbol()] : [v]).entries()) if (name in is ? typeof x === "symbol" || !is[name](x) : true) name in LISTS && typeof x === "object" ? out.push(...problems(name, x, list ? `${at}[${i}]` : at)) : out.push(`${at} should be ${name}`)
  }
  return out
}
