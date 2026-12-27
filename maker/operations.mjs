export const documentBytes = 64 * 1024
export const knownErrors = new Set([
  "size", "json", "duplicate", "depth", "version", "choice", "object", "empty", "missing", "unknown",
  "list", "authority", "format", "stale", "fixture", "identity", "mismatch", "operation",
])
export const tools = [
  ["check", "Validate a preset manifest without installing it.", "manifest"],
  ["preview", "Preview a preset on the sample shelf.", "manifest"],
  ["test", "Exercise a preset against the supported fixtures.", "manifest"],
  ["diff", "Compare the previous manifest with its proposed replacement.", "manifest", "previous"],
  ["pack", "Return a package and lock as data. This does not publish it.", "manifest"],
  ["undo", "Show the original sample shelf without a preset."],
  ["verify", "Check a preset against the supplied lock.", "manifest", "lock"],
].map(([name, description, ...required]) => ({
  name, description,
  inputSchema: {
    type: "object", required, additionalProperties: false,
    properties: Object.fromEntries(required.map(key => [key, {
      type: "string", maxLength: documentBytes, description: "Inline JSON text, up to 64 KiB of UTF-8.",
    }])),
  },
  annotations: { readOnlyHint: true, destructiveHint: false, idempotentHint: true, openWorldHint: false },
}))
