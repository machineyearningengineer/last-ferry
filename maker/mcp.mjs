// Optional maker transport. Only inline documents cross this boundary.
import { once } from "node:events"
import { run } from "./preset.mjs"

import { knownErrors, tools, documentBytes } from "./operations.mjs"

const object = value => value !== null && typeof value === "object" && !Array.isArray(value)
const only = (params, fields) => object(params) && Object.keys(params).every(key => fields.includes(key))
const validMeta = params => object(params) && (!Object.hasOwn(params, "_meta") || object(params._meta))
const error = (id, code, message) => ({ jsonrpc: "2.0", id, error: { code, message } })
const success = (id, result) => ({ jsonrpc: "2.0", id, result })
const invalid = id => error(id, -32602, "Check the tool name and input fields against tools/list.")

function call(id, params) {
  if (!only(params, ["name", "arguments", "_meta"])) return invalid(id)
  const tool = tools.find(t => t.name === params.name)
  const args = Object.hasOwn(params, "arguments") ? params.arguments : {}
  if (!tool || !only(args, tool.inputSchema.required)) return invalid(id)
  for (const field of tool.inputSchema.required) {
    if (typeof args[field] !== "string" || Buffer.byteLength(args[field]) > documentBytes) return invalid(id)
  }
  let data, isError = false
  try {
    data = run(tool.name, args)
  } catch (e) {
    // Parser messages and unknown field names may contain private user input.
    const code = knownErrors.has(e?.code) ? e.code : "invalid_input"
    data = code === "invalid_input" ? { code, message: "Check the supplied JSON against the preset schema and try again." }
      : { api: 1, code, field: e.field, message: e.message }
    isError = true
  }
  return success(id, { isError, structuredContent: data, content: [{ type: "text", text: JSON.stringify(data) }] })
}

let phase = "new"
function answer(request) {
  if (!object(request) || request.jsonrpc !== "2.0" || typeof request.method !== "string")
    return error(null, -32600, "Expected a JSON-RPC request.")
  const { id, method, params = {} } = request
  if (id === undefined) {
    if (method === "notifications/initialized" && phase === "starting" &&
        only(request, ["jsonrpc", "method", "params"]) &&
        validMeta(params) && only(params, ["_meta"])) phase = "ready"
    return
  }
  if (!Number.isSafeInteger(id) && typeof id !== "string") return error(null, -32600, "Invalid request ID.")
  if (!only(request, ["jsonrpc", "id", "method", "params"])) return error(id, -32600, "Unexpected request fields.")
  if (!validMeta(params)) return invalid(id)
  if (method === "ping") return only(params, ["_meta"]) ? success(id, {}) : invalid(id)
  if (method === "initialize") {
    if (phase !== "new" || !only(params, ["protocolVersion", "capabilities", "clientInfo", "_meta"]) ||
        typeof params.protocolVersion !== "string" ||
        !object(params.capabilities) || !object(params.clientInfo) ||
        typeof params.clientInfo.name !== "string" || typeof params.clientInfo.version !== "string") return invalid(id)
    phase = "starting"
    return success(id, {
      protocolVersion: "2025-06-18", capabilities: { tools: {} },
      serverInfo: { name: "ferry-maker", version: "0.1.0" },
    })
  }
  if (phase !== "ready") return error(id, -32002, "Complete MCP initialization first.")
  if (method === "tools/list") return only(params, ["_meta"]) ? success(id, { tools }) : invalid(id)
  if (method === "tools/call") return call(id, params)
  return error(id, -32601, "Method not found.")
}

// Bound the input before allocating strings. Discard one oversized line, then resume.
const decoder = new TextDecoder("utf-8", { fatal: true })
const line = Buffer.alloc(1024 * 1024)
let used = 0, over = false
async function receive() {
  let reply
  if (over) reply = error(null, -32600, "Request exceeds 1 MiB.")
  else {
    try { reply = answer(JSON.parse(decoder.decode(line.subarray(0, used)))) }
    catch { reply = error(null, -32700, "Invalid UTF-8 JSON.") }
  }
  used = 0
  over = false
  if (reply && !process.stdout.write(JSON.stringify(reply) + "\n")) await once(process.stdout, "drain")
}
for await (const chunk of process.stdin) {
  let start = 0
  while (start < chunk.length) {
    const newline = chunk.indexOf(10, start)
    const end = newline === -1 ? chunk.length : newline
    if (used + end - start > line.length) over = true
    if (!over) used += chunk.copy(line, used, start, end)
    if (newline !== -1) await receive()
    start = end + 1
  }
}
if (used || over) await receive()
