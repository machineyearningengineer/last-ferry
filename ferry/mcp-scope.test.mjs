// Two disposable libraries, one data directory. No configured folders or servers.
import { fileURLToPath } from "node:url"
import assert from "node:assert/strict"
import { execFileSync, spawnSync } from "node:child_process"
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { zip } from "../prototype/onefile.mjs"
import { shelfActions } from "./mcp-scope.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const root = mkdtempSync(join(tmpdir(), "ferry-scope-"))
const home = join(root, "data")
const run = (args, input) => execFileSync(ferry, [...args, "--data", home], {
  input, encoding: "utf8", env: { ...process.env, HOME: root },
})
const ask = (short, method, params = {}) => JSON.parse(run(["mcp", join(root, "Chosen"), short ? "--short" : "--full"],
  JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }) + "\n"))
const call = (short, name, args) => ask(short, "tools/call", { name, arguments: args })
try {
  mkdirSync(join(root, "Chosen"))
  const long = ask(false, "tools/list").result.tools
  assert.deepEqual(long.map(t => t.name).sort(), shelfActions)
  assert.deepEqual(Object.keys(call(true, "actions").result.structuredContent).sort(), shelfActions)
  const tools = ask(true, "tools/list").result.tools
  const request = JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/list" }) + "\n"
  assert.deepEqual(JSON.parse(run(["mcp", join(root, "Chosen")], request)).result.tools, tools)
  const clash = spawnSync(ferry, ["mcp", join(root, "Chosen"), "--data", home, "--short", "--full"], { input: request, encoding: "utf8" })
  assert.equal(clash.status, 2)
  assert.match(clash.stderr, /Choose either --short or --full/)
  const records = ["mark", "read", "stay", "turn"]
  for (const name of ["record", "manage"]) {
    const tool = tools.find(t => t.name === name)
    assert.deepEqual(tool.annotations, { readOnlyHint: false, destructiveHint: name === "manage", openWorldHint: name === "manage" })
    const allowed = shelfActions.filter(a => records.includes(a) === (name === "record"))
    assert.deepEqual(tool.inputSchema.properties.action.enum.sort(), allowed)
    for (const action of allowed) {
      assert.equal(call(true, "actions", { name: action }).result.structuredContent.tool, name)
      const wrong = name === "record" ? "manage" : "record"
      assert.equal(call(true, wrong, { action }).error.message, `Use \`${name}\` for \`${action}\``)
    }
  }
  for (const t of long) {
    assert.equal(t.inputSchema.additionalProperties, false)
    for (const field of ["file", "folder", "to", "from", "path"]) {
      assert.equal(Object.hasOwn(t.inputSchema.properties, field), false, t.name)
    }
  }
  for (const name of ["Chosen", "Elsewhere"]) {
    const shelf = join(root, name)
    mkdirSync(shelf, { recursive: true })
    const image = Buffer.concat([Buffer.from("89504e470d0a1a0a0000000d4948445200000320000004b0", "hex"), Buffer.alloc(300, name.length)])
    writeFileSync(join(shelf, name + ".cbz"), zip([["1.png", image]]))
    run(["look", shelf])
  }
  const local = call(false, "shelf").result.structuredContent.works
  assert.deepEqual(local.map(w => w.title), ["Chosen"])
  assert.deepEqual(call(true, "library").result.structuredContent.series.map(s => s.title), ["Chosen"])
  const release = local[0].release
  assert.equal(call(true, "page", { release, page: 1 }).result.content[1].type, "image")
  for (const name of ["record", "do"]) {
    assert.equal(call(true, name, { action: "remove", with: { id: release } }).error.code, -32602)
  }
  assert.equal(call(true, "manage", { action: "shelf" }).result.structuredContent.works[0].release, release)
  assert.equal(call(true, "record", { action: "mark", with: { release, page: 1 } }).result.isError, false)
  assert.equal(call(false, "marks").result.structuredContent.marks.length, 1)
  assert.equal(call(true, "manage", { action: "mark", with: { release, page: 1, off: true } }).error.code, -32602)
  assert.equal(call(true, "manage", { action: "marks" }).result.structuredContent.marks.length, 1)
  assert.equal(call(true, "script", { code: "return #ferry.shelf{}.works" }).result.structuredContent.result, 1)
  assert.equal(call(false, "state", []).error.code, -32602)
  assert.equal(call(true, "library", null).error.code, -32602)
  assert.equal(ask(false, "events/poll", { name: "work.added", cursor: "9223372036854775807" }).result.truncated, true)
  console.log("ok  Both MCP interfaces and scripts follow the shelf allowlist and read the selected library")
} finally {
  rmSync(root, { recursive: true, force: true })
}
