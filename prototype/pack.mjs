// Turns a folder of pages into a dock: plain files with a fixed layout. Any place that can serve files can hold it.
//   by/<key>.json   one publisher's signed note naming its newest release. One dock can hold many publishers
//   r/<print>       one signed release: the manifest, listing every page
//   f/<print>       one page, named by its fingerprint
import { createHash, generateKeyPairSync, sign } from "node:crypto"; import { mkdirSync, writeFileSync as w } from "node:fs"
export const sha = b => createHash("sha256").update(b).digest("hex")
export const newKey = () => { const k = generateKeyPairSync("ed25519"); return { secret: k.privateKey, id: k.publicKey.export({ format: "jwk" }).x } }
export const seal = (key, b) => JSON.stringify({ body: b, sig: sign(null, Buffer.from(b), key.secret).toString("base64url") })
export function pack(dir, key, { title, number, pages, docks }) {
  for (const d of ["by", "r", "f"]) mkdirSync(`${dir}/${d}`, { recursive: true })
  const list = pages.map(p => { const print = sha(p.bytes); w(`${dir}/f/${print}`, p.bytes); return { print, type: p.type, bytes: p.bytes.length, alt: p.alt } })
  const body = JSON.stringify({ kind: "release", by: key.id, title, number, docks, pages: list })
  const release = seal(key, body), print = sha(release); w(`${dir}/r/${print}`, release); w(`${dir}/by/${key.id}.json`, seal(key, JSON.stringify({ kind: "latest", by: key.id, number, release: print }))); return print
}
