// Turns a folder of pages into a dock: plain files with a fixed layout. Any place that can serve files can hold it.
//   by/<key>.json   the newest thing this key has signed. The only file that changes. One dock can hold many keys
//   f/<print>       everything else, named by its fingerprint: a page, a release or a whole shelf
import { createHash, generateKeyPairSync, sign } from "node:crypto"; import { mkdirSync, writeFileSync as w } from "node:fs"
export const sha = b => createHash("sha256").update(b).digest("hex")
export const newKey = () => { const k = generateKeyPairSync("ed25519"); return { secret: k.privateKey, id: k.publicKey.export({ format: "jwk" }).x } }
export const seal = (key, b) => JSON.stringify({ body: b, sig: sign(null, Buffer.from(b), key.secret).toString("base64url") })
/** Signs a list, puts it in the dock under its fingerprint, and points the key's notice at it. */
export function put(dir, key, body) {
  for (const d of ["by", "f"]) mkdirSync(`${dir}/${d}`, { recursive: true })
  const list = seal(key, JSON.stringify(body)), print = sha(list); w(`${dir}/f/${print}`, list); w(`${dir}/by/${key.id}.json`, seal(key, JSON.stringify({ kind: "latest", by: key.id, number: body.number, list: print }))); return print
}
export function pack(dir, key, { title, number, pages, docks }) {
  mkdirSync(`${dir}/f`, { recursive: true })
  const list = pages.map(p => { const print = sha(p.bytes); w(`${dir}/f/${print}`, p.bytes); return { print, type: p.type, bytes: p.bytes.length, alt: p.alt } })
  return put(dir, key, { kind: "release", by: key.id, title, number, docks, pages: list })
}
