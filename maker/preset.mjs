// Pure fixture operations shared by the CLI and the optional maker server.
import { createHash } from "node:crypto"
import { readFileSync } from "node:fs"
import { isDeepStrictEqual } from "node:util"
import { createPresetHost } from "./host.mjs"
import schema from "./preset.schema.json" with { type: "json" }

export const sample = readFileSync(new URL("./sample.json",import.meta.url),"utf8")
const choices = schema.properties.settings.properties
const fixture = Object.fromEntries(Object.entries(choices).map(([key,rule])=>[key,rule.enum[0]]))
const fixtures = Object.entries(choices).reduce((rows,[key,rule])=>
  rows.flatMap(row=>rule.enum.map(value=>({...row,[key]:value}))),[{}])

function fail(code,field,message) {
  throw Object.assign(new Error(message),{code,field})
}
export function run(operation, {manifest, previous, lock} = {}) {
  const host = createPresetHost(schema)
  const result = {api:1,operation}
  if (operation === "undo") return {...result,fixture:{...fixture}}
  const doc = host.validate(manifest)
  const {id,version,author,license,contract,settings,optional} = doc
  const info = {...result,id,version,skipped:optional}
  switch (operation) {
    case "check": return {...info,contract,settings}
    case "preview": {
      const review = host.review(manifest,fixture)
      return {...info,before:{...fixture},changes:review.changes,after:host.apply(review,fixture)}
    }
    case "test": {
      for (const before of fixtures) {
        const after = host.apply(host.review(manifest,before),before)
        if (!isDeepStrictEqual(after,{...before,...settings}) || !isDeepStrictEqual(host.undo(after),before))
          fail("fixture","settings","The preset did not round-trip on the sample shelf.")
      }
      return {...info,passed:fixtures.length}
    }
    case "diff": {
      const old = host.validate(previous)
      if (old.id !== id) fail("identity","id","Compare two versions of the same preset.")
      const changes = ["version","author","license","optional",...Object.keys(choices)].flatMap(field=>{
        const before = (Object.hasOwn(choices,field) ? old.settings : old)[field] ?? null
        const after = (Object.hasOwn(choices,field) ? settings : doc)[field] ?? null
        return isDeepStrictEqual(before,after) ? [] : [{field,before,after}]
      })
      return {...info,changes,requires:[]}
    }
    case "pack":
    case "verify": {
      // The file itself is the package. Hash its exact UTF-8 bytes, including whitespace.
      const expected = {format:1,contract,id,version,author,license,dependencies:[],
        sha256:createHash("sha256").update(manifest).digest("hex")}
      if (operation === "pack") return {...info,manifest,lock:expected}
      if (!isDeepStrictEqual(host.parse(lock),expected))
        fail("mismatch","lock","Check the exact file and the lock from a trusted source.")
      return {...info,matched:true}
    }
    default: fail("operation","operation","Choose a supported preset operation.")
  }
}
