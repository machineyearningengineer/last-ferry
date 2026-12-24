// Turns a folder of pages into a dock: plain files with a fixed layout. Any place that can serve files can hold it.
//   by/<key>.json   the newest thing this key has signed. The only file that changes. One dock can hold many keys
//   f/<print>       everything else, named by its fingerprint: a page, a release or a whole shelf
import { createHash, generateKeyPairSync, sign } from "node:crypto"; import { mkdirSync, writeFileSync as w } from "node:fs"
export const sha = b => createHash("sha256").update(b).digest("hex")
// Node has ML-DSA built in, from OpenSSL. So everything signed here is checked by a program that shares no code with it.
const label = Buffer.from("COMPSIG-MLDSA65-Ed25519-SHA512"), raw = k => Buffer.from(k.export({ format: "jwk" })[k.asymmetricKeyType === "ed25519" ? "x" : "pub"], "base64url")
export const newKey = () => { const [first, second] = ["ml-dsa-65", "ed25519"].map(t => generateKeyPairSync(t)), full = Buffer.concat([raw(first.publicKey), raw(second.publicKey)]), none = Buffer.alloc(32), h = b => createHash("sha256").update(b).digest(); return { id: h(Buffer.concat([h(full), none])).toString("base64url"), key: Buffer.concat([full, none]).toString("base64url"), first: first.privateKey, second: second.privateKey } }
export const seal = (k, it) => { const body = JSON.stringify({ v: 1, ...it }), text = Buffer.concat([Buffer.from("CompositeAlgorithmSignatures2025"), label, Buffer.alloc(1), createHash("sha512").update(body).digest()]); return JSON.stringify({ body, key: k.key, sig: Buffer.concat([sign(null, text, { key: k.first, context: label }), sign(null, text, k.second)]).toString("base64url") }) }
/** Signs a list, puts it in the dock under its fingerprint, and points the key's notice at it. */
export function put(dir, key, body) {
  for (const d of ["by", "f"]) mkdirSync(`${dir}/${d}`, { recursive: true })
  const list = seal(key, body), print = sha(list); w(`${dir}/f/${print}`, list); w(`${dir}/by/${key.id}.json`, seal(key, { kind: "latest", by: key.id, number: body.number, list: print })); return print
}
export function pack(dir, key, { title, number, pages, docks }) {
  mkdirSync(`${dir}/f`, { recursive: true })
  const list = pages.map(p => { const print = sha(p.bytes); w(`${dir}/f/${print}`, p.bytes); return { print, type: p.type, bytes: p.bytes.length, alt: p.alt } })
  return put(dir, key, { kind: "release", by: key.id, title, number, docks, files: list })
}
