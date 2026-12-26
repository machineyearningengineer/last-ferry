// Two throwaway signers for the same name. Only the tests and supporter trial need both at once.
import { createHash } from "node:crypto"
import { newKey } from "./pack.mjs"

export function replacementPair() {
  const first = newKey(), next = newKey()
  const fingerprint = bytes => createHash("sha256").update(bytes).digest()
  const full = k => Buffer.from(k.key, "base64url").subarray(0, -32)
  // newKey already computed the name of the single remaining key.
  const before = fingerprint(full(first)), after = Buffer.from(next.id, "base64url")
  const id = fingerprint(Buffer.concat([before, after])).toString("base64url")
  return [
    { ...first, id, key: Buffer.concat([full(first), after]).toString("base64url") },
    { ...next, id, key: Buffer.concat([before, Buffer.from(next.key, "base64url")]).toString("base64url") }
  ]
}
