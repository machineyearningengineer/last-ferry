// A new stdio session for each test, with only inline fixture data.
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { test } from "node:test"
import { fileURLToPath } from "node:url"
import { run, sample } from "./preset.mjs"

const server = fileURLToPath(new URL("./mcp.mjs", import.meta.url))
const rpc = (id, method, params = {}) => ({ jsonrpc: "2.0", id, method, params })
const call = (id, name, args) => rpc(id, "tools/call", { name, arguments: args })
const initialize = rpc(0, "initialize", {
  protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "test", version: "1" },
})
const ready = rpc(undefined, "notifications/initialized")
function exchange(...messages) {
  const input = Buffer.concat(messages.map(message => Buffer.isBuffer(message) ? message :
    Buffer.from(JSON.stringify(message) + "\n")))
  const child = spawnSync(process.execPath, [server], { input, encoding: "utf8", timeout: 10000, maxBuffer: 8 << 20 })
  assert.ifError(child.error)
  assert.equal(child.status, 0, child.stderr)
  assert.equal(child.stderr, "")
  return child.stdout.trimEnd().split("\n").map(line => JSON.parse(line))
}

test("tools wait for initialization, notifications stay silent, ping remains available", () => {
  const replies = exchange(ready, rpc(1, "tools/list"), rpc(2, "ping"), initialize,
    call(3, "undo"), ready, call(undefined, "check", { manifest: sample }),
    rpc("list", "tools/list"), initialize, rpc(4, "resources/list"))
  assert.deepEqual(replies.map(reply => reply.id), [1, 2, 0, 3, "list", 0, 4])
  assert.equal(replies[0].error.code, -32002)
  assert.deepEqual(replies[1].result, {})
  assert.equal(replies[2].result.protocolVersion, "2025-06-18")
  assert.deepEqual(replies[2].result.capabilities, { tools: {} })
  assert.equal(replies[3].error.code, -32002)
  assert.equal(replies[5].error.code, -32602)
  assert.equal(replies[6].error.code, -32601)
  const { tools } = replies[4].result
  assert.deepEqual(tools.map(t => t.name).sort(), ["check", "diff", "pack", "preview", "test", "undo", "verify"])
  for (const tool of tools) {
    assert.equal(tool.annotations.readOnlyHint, true)
    assert.equal(tool.annotations.openWorldHint, false)
    assert.equal(tool.inputSchema.additionalProperties, false)
    assert.deepEqual(Object.keys(tool.inputSchema.properties), tool.inputSchema.required)
  }
})

test("all maker operations return the same data as the local runner", () => {
  const manifest = sample
  const lock = JSON.stringify(run("pack", { manifest }).lock)
  const cases = {
    check: { manifest }, preview: { manifest }, test: { manifest },
    diff: { manifest, previous: JSON.stringify({ ...JSON.parse(sample), version: "0.0.1" }) }, pack: { manifest }, undo: {}, verify: { manifest, lock },
  }
  const replies = exchange(initialize, ready, ...Object.entries(cases).map(([name, args]) => call(name, name, args)))
  assert.equal(replies.length, 1 + Object.keys(cases).length)
  for (const { id, result } of replies.slice(1)) {
    const expected = JSON.parse(JSON.stringify(run(id, cases[id])))
    assert.equal(result.isError, false, id)
    assert.deepEqual(result.structuredContent, expected)
    assert.deepEqual(JSON.parse(result.content[0].text), expected)
  }
})

test("only declared string inputs are accepted, including the UTF-8 byte limit", () => {
  const manifest = sample
  const bad = [
    call(1, "check", { manifest, path: "other" }), call(2, "undo", { manifest }),
    call(3, "diff", { manifest }), call(4, "verify", { manifest, lock: {} }),
    call(5, "preview", { manifest: "é".repeat(32769) }), call(6, "manage", {}),
    call(7, "test", []), call(8, "pack", null), call(9, "__proto__", {}),
    rpc(10, "tools/call", { name: "undo", file: "other" }),
    rpc(11, "tools/call", { name: "undo", _meta: null }), rpc(12, "ping", { path: "other" }),
  ]
  const replies = exchange(initialize, ready, ...bad, call(13, "undo"))
  assert.deepEqual(replies.slice(1, -1).map(r => [r.id, r.error.code]), bad.map(r => [r.id, -32602]))
  assert.equal(replies.at(-1).result.isError, false)
})

test("parser and tool errors keep private text out of replies and preserve the next request", () => {
  const secret = "privateTestValue"
  const replies = exchange(initialize, ready, Buffer.from(secret + "\n"), Buffer.from([0xff, 10]),
    Buffer.from("x".repeat((1 << 20) + 1) + "\n"), call(1, "check", { manifest: secret }),
    Buffer.from(JSON.stringify(rpc(2, "ping"))))
  assert.equal(replies.length, 6)
  assert.deepEqual(replies.slice(1, 4).map(r => r.error.code), [-32700, -32700, -32600])
  assert.equal(replies[4].result.isError, true)
  assert.equal(replies[4].result.structuredContent.code, "json")
  assert.ok(!JSON.stringify(replies).includes(secret))
  assert.deepEqual(replies[5].result, {})
})

test("verification checks the exact bytes and rejected documents stay private", () => {
  const lock = JSON.stringify(run("pack", { manifest: sample }).lock)
  const manifest = JSON.stringify({ ...JSON.parse(sample), privateTestValue: true })
  const replies = exchange(initialize, ready, call(1, "verify", { manifest: sample + " ", lock }),
    call(2, "check", { manifest }), call(3, "verify", { manifest: sample, lock }))
  assert.deepEqual(replies.slice(1, 3).map(reply => reply.result.structuredContent.code), ["mismatch", "unknown"])
  assert.ok(!JSON.stringify(replies).includes("privateTestValue"))
  assert.equal(replies[3].result.structuredContent.matched, true)
})
