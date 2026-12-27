// Offline. Only the reviewed Rust policy and local descriptors participate.
import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"

const here = fileURLToPath(new URL(".", import.meta.url))
const read = path => JSON.parse(readFileSync(join(here, path), "utf8"))
const schema = read("descriptor.schema.json")
const examples = ["kavita.json", "mihon.json"].map(read)

// Exactly the keywords used by the pinned schema. Refuse changes this runner cannot check.
const supported = new Set(["$schema", "$defs", "$ref", "maxProperties", "propertyNames", "maxLength", "title", "enum", "type", "pattern", "minimum", "maximum", "minItems", "maxItems",
  "uniqueItems", "items", "properties", "required", "additionalProperties"])
function check(rule, value) {
  for (const key of Object.keys(rule)) assert(supported.has(key), "Unsupported schema keyword")
  if (rule.$ref) {
    assert.equal(rule.$ref, "#/$defs/descriptions")
    return check(schema.$defs.descriptions, value)
  }
  if (rule.enum) return assert(rule.enum.includes(value), "Unknown vocabulary")
  if (rule.type === "integer") return assert(Number.isInteger(value) && value >= rule.minimum && value <= rule.maximum, "Invalid version")
  if (rule.type === "boolean") return assert(typeof value === "boolean", "Expected boolean")
  if (rule.type === "string") return assert(typeof value === "string" && new RegExp(rule.pattern).test(value) &&
    (rule.maxLength === undefined || [...value].length <= rule.maxLength), "Invalid identifier")
  if (rule.type === "array") {
    assert(Array.isArray(value) && value.length >= (rule.minItems ?? 0) && value.length <= rule.maxItems, "Invalid list")
    if (rule.uniqueItems) assert(new Set(value).size === value.length, "Repeated extension")
    for (const item of value) check(rule.items, item)
    return
  }
  if (rule.propertyNames) {
    assert(rule.type === "object" && value && typeof value === "object" && !Array.isArray(value), "Expected descriptions")
    assert(Object.keys(value).length <= rule.maxProperties, "Too many descriptions")
    for (const [name, text] of Object.entries(value)) {
      check(rule.propertyNames, name)
      check(rule.additionalProperties, text)
    }
    return
  }
  assert(rule.type === "object" && rule.additionalProperties === false && value && typeof value === "object" && !Array.isArray(value), "Expected closed object")
  for (const field of rule.required) assert(Object.hasOwn(value, field), "Missing field")
  for (const field of Object.keys(value)) {
    assert(Object.hasOwn(rule.properties, field), "Unknown field")
    check(rule.properties[field], value[field])
  }
}

const profiles = new Map([
  ["opds:kavita-atom:0", ["private-opds-link", "connection-key", "server.kavita.link", "catalogue.read"]],
  ["history:mihon:0", ["mihon-backup", "local-file", "history.mihon.backup", "history.read"]]
])
const semantics = new Map([
  ["catalogue.read", ["none", "read-catalogue", "catalogue"]],
  ["page.read", ["temporary-image", "read-image", "image"]],
  ["library.keep", ["private-copy", "read-archive", "copy-receipt"]],
  ["progress.read", ["read-position", "read-position", "comparison"]],
  ["progress.write", ["read-position", "advance-position", "progress-receipt"]],
  ["history.read", ["read-history", "none", "review"]],
  ["history.apply", ["change-history", "none", "history-receipt"]],
  ["history.undo", ["restore-history", "none", "history-receipt"]]
])

function policy() {
  const tmp = mkdtempSync(join(tmpdir(), "ferry-host-"))
  try {
    const lib = join(tmp, "libferry_integrations.rlib"), bin = join(tmp, "policy")
    const build = args => execFileSync("rustc", ["--edition=2024", ...args], { cwd: here })
    build(["--crate-name", "ferry_integrations", "--crate-type", "rlib", "../../core/integrations/src/lib.rs", "-o", lib])
    build(["policy.rs", "--extern", "ferry_integrations=" + lib, "-o", bin])
    const cases = [...profiles.keys(), "unknown:provider:0"].flatMap(id =>
      [...semantics.keys(), "unknown.effect", "share"].map(effect => id + " " + effect))
    const lines = execFileSync(bin, [], { input: cases.join("\n"), encoding: "utf8" }).trim().split("\n")
    assert.equal(lines.length, cases.length)
    return new Map(cases.map((key, i) => [key, lines[i]]))
  } finally {
    rmSync(tmp, { recursive: true, force: true })
  }
}
const rules = policy()
function negotiate(doc) {
  check(schema, doc)
  const { id, contract, input, authentication, help } = doc
  assert(contract.major === 0 && profiles.has(id), "Upgrade or migrate this profile")
  if (contract.minor === 0) {
    assert(!doc.descriptions && !doc.capabilities.some(op => op.descriptions), "Descriptions require minor 1")
  }
  const [source, auth, hint, base] = profiles.get(id)
  assert(input === source && authentication === auth && help === hint, "Wrong source requirements")
  const seen = new Set(), available = [], skipped = []
  for (const op of doc.capabilities) {
    const effect = op.effect
    assert(!seen.has(effect), "Duplicate effect")
    seen.add(effect)
    const decision = rules.get(id + " " + effect)
    if (op.version !== 0 || !decision?.startsWith("true ") || !semantics.has(effect)) {
      assert(!op.required, "Unsupported mandatory capability")
      skipped.push(effect)
      continue
    }
    assert(effect === op.permission, "Mismatched permission")
    assert(op.preview === (decision === "true true"), "Wrong preview effects")
    assert.deepEqual([op.local, op.remote, op.result], semantics.get(effect), "Wrong effects or result")
    available.push(effect)
  }
  assert(doc.capabilities.some(op => op.effect === base && op.required) && available.includes(base), "Missing required inspection")
  return { available, skipped }
}

assert.deepEqual(examples.map(x => x.id), [...profiles.keys()])
for (const doc of examples) {
  const { available, skipped } = negotiate(doc)
  assert.deepEqual(skipped, [])
  assert.deepEqual(available, [...semantics.keys()].filter(effect => rules.get(doc.id + " " + effect).startsWith("true ")))
  const changed = (edit) => { const copy = structuredClone(doc); edit(copy, copy.capabilities); return copy }
  const reject = edit => assert.throws(() => negotiate(changed(edit)))
  reject(d => d.descriptions = { summary: "Needs a later minor" })
  for (const invalid of [{ name: 123 }, { path: { endpoint: "x" } }, { text: "x".repeat(513) },
    { text: "two\nlines" }, { text: "two\u2028lines" }, { "": "bad" }, Object.fromEntries(Array.from({ length: 33 }, (_, i) => ["key" + i, "x"]))]) {
    reject(d => { d.contract.minor++; d.descriptions = invalid })
  }
  reject((d, c) => { d.contract.minor++; c[0].descriptions = { label: "Title" }; c[0].permission = "unknown" })
  reject((d, c) => { d.contract.minor++; c[0].endpoint = "unapproved" })
  reject(d => d.contract.major++)
  reject(d => d.id = "unknown:provider:0")
  reject(d => d.endpoint = "unapproved")
  reject((_, c) => c[0].credential = "forbidden")
  reject((_, c) => c.push(c[0]))
  reject((_, c) => c[0].version++)
  reject((_, c) => c[0].required = false)
  reject((_, c) => c[1].permission = c[0].permission)
  reject((_, c) => c[1].preview = true)
  reject((_, c) => c[1].remote = "advance-position")
  reject((_, c) => c.push({ ...c[0], effect: "share" }))
  const future = changed((d, c) => {
    d.contract.minor++
    d.extensions.push("optional.notes")
    c.push({ ...c[1], effect: "unknown.effect", permission: "unknown.effect" })
  })
  future.descriptions = { "publisher.label": "Example catalogue" }
  future.capabilities[0].descriptions = { "new.summary": "Read titles" }
  assert.deepEqual(negotiate(future), { available, skipped: ["unknown.effect"] })
  assert.deepEqual(negotiate(changed((_, c) => c[1].version++)).skipped, [available[1]])
  console.log("ok  " + doc.id + " host descriptor, " + available.length + " effects, version and permission controls")
}

// A caller can check a local candidate without executing it or printing its contents.
for (const path of process.argv.slice(2)) {
  try {
    const raw = readFileSync(path)
    assert(raw.length <= 65536)
    const offer = negotiate(JSON.parse(raw.toString("utf8")))
    console.log("accepted " + offer.available.join(", ") + ". Skipped " + offer.skipped.length + " unknown optional capabilities.")
  } catch (e) {
    const reason = e.code === "ERR_ASSERTION" ? e.message.split("\n")[0] : "Unreadable descriptor"
    console.error("Refused. " + reason)
    process.exitCode = 1
  }
}
