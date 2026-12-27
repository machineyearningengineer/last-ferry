// Exercise the installed interfaces with automatic reporting off and no real library.
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { chmodSync, mkdirSync, mkdtempSync, readdirSync, rmSync, statSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { validateFeedback } from "../prototype/diagnostics/schema.mjs"

const ferry = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url))
const root = mkdtempSync(join(tmpdir(), "ferry-feedback-"))
function run(args, input, success = true) {
  const { error, status, stdout, stderr } = spawnSync(ferry, args, {
    input, encoding: "utf8", env: { PATH: process.env.PATH, HOME: root, DO_NOT_TRACK: "1" },
  })
  if (error) throw error
  if (!success) {
    assert.ok(status > 0)
    assert.equal(stdout, "")
    return stderr
  }
  assert.equal(status, 0, stderr)
  assert.equal(stderr, "")
  return stdout
}

function call(short, fields) {
  const params = short ? { name: "manage", arguments: { action: "feedback", with: fields } }
    : { name: "feedback", arguments: fields }
  const input = JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params }) + "\n"
  return JSON.parse(run(["mcp", root, "--data", join(root, "data"), ...(short ? [] : ["--full"])], input))
}

try {
  const cli = ["feedback", root, "--json"]
  const fields = {
    category: "accessibility", observed: "Focus disappeared", expected: "Focus on title",
    reproduction: "Close the menu", workaround: "Press Tab",
  }
  const lines = [fields.observed, fields.expected, fields.reproduction, fields.workaround].join("\n")
  const draft = validateFeedback(JSON.parse(run([...cli, "--category", fields.category,
    "--workaround", "--expected", "--reproduction"], lines)))
  assert.deepEqual(draft, { ...fields, id: draft.id, build: draft.build })
  const minimal = validateFeedback(JSON.parse(run(cli, "  Try again  \n")))
  assert.deepEqual(minimal, { id: minimal.id, build: draft.build, category: "bug", observed: "Try again",
    expected: "", reproduction: "", workaround: "" })
  assert.match(run(["feedback", root], "Try again"), /nothing sent/i)
  // Unknown flags fail before Ferry reads stdin. Writing a draft can race the exit (EPIPE).
  for (const flag of ["--send", "--approve", "--to", "--observed"]) {
    const error = run([...cli, flag], undefined, false)
    assert.ok(error.includes("feedback doesn't take " + flag), error)
  }
  for (const secret of ["ferry://private-example", "reader@example.org", "/Users/private/file", "Bearer private-example"]) {
    const error = run(cli, secret, false)
    assert.ok(error.length > 0 && !error.includes(secret))
  }
  const ids = new Set([draft.id, minimal.id])
  for (const short of [true, false]) {
    const { result } = call(short, fields)
    assert.equal(result.isError, false)
    const report = validateFeedback(result.structuredContent)
    ids.add(report.id)
    assert.deepEqual(report, { ...draft, id: report.id })
    assert.deepEqual(JSON.parse(result.content[0].text), report)
    for (const extra of [{ send: true }, { approve: true }, { to: "private-example" }, { id: draft.id }, { build: "1.2.3" }]) {
      assert.equal(call(short, { ...fields, ...extra }).error.code, -32602)
    }
    for (const key of ["observed", "expected", "reproduction", "workaround"]) {
      const rejected = call(short, { ...fields, [key]: "token=private-example" })
      assert.equal(rejected.result.isError, true)
      assert.ok(!JSON.stringify(rejected).includes("private-example"))
    }
    const limit = "📖".repeat(1000)
    validateFeedback(call(short, { category: "idea", observed: limit }).result.structuredContent)
    for (const invalid of [{ category: "invalid" }, { observed: " \n " }, { observed: limit + "a" }, { observed: "\ufeff" }]) {
      assert.equal(call(short, { ...fields, ...invalid }).result.isError, true)
    }
  }
  assert.equal(ids.size, 4)
  assert.deepEqual(readdirSync(root), [])
  // Looking up the usual library would lock down its permissions, even for a draft.
  const data = join(root, process.platform === "darwin" ? "Library/Application Support" : ".local/share", "ferry")
  mkdirSync(data, { recursive: true })
  chmodSync(data, 0o750)
  validateFeedback(JSON.parse(run(["feedback", join(root, "missing"), "--json"], "Try again")))
  assert.equal(statSync(data).mode & 0o777, 0o750)
  assert.deepEqual(readdirSync(data), [])
  console.log("ok  CLI and both MCP interfaces produce private local drafts that match the receiver schema")
} finally {
  rmSync(root, { recursive: true, force: true })
}
