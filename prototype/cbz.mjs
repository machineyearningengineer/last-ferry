// A normal CBZ that also carries the publisher's seal. Komga, Kavita, Panels and any comic app see an ordinary comic.
// Ferry sees `ferry/release.json` inside it and can prove every page. Nothing is re-saved, so the round trip is exact.
import { inflateRawSync } from "node:zlib"
import { zip } from "./onefile.mjs"
import { sha, signed, sound } from "./ferry.js"

const SEAL = "ferry/release.json", MB = 1 << 20
const LIMITS = { files: 6000, page: 64 * MB, total: 2048 * MB }
const ending = { "image/webp": "webp", "image/avif": "avif", "image/png": "png", "image/jpeg": "jpg", "image/jxl": "jxl" }
const xml = s => String(s).replace(/[<>&"]/g, c => `&#${c.charCodeAt(0)};`)
const inOrder = (a, b) => a.localeCompare(b, "en", { numeric: true })

/** `sealed` is the signed release exactly as published. `bytes(print)` returns one page. */
export function toCbz(sealed, bytes) {
  const release = JSON.parse(JSON.parse(sealed).body)
  const pages = release.files.map((p, i) => [`${String(i + 1).padStart(4, "0")}.${ending[p.type] ?? "bin"}`, bytes(p.print)])
  const info = `<?xml version="1.0" encoding="utf-8"?>\n<ComicInfo><Title>${xml(release.title)}</Title><Number>${xml(release.label ?? release.number)}</Number><PageCount>${pages.length}</PageCount></ComicInfo>`
  return zip([...pages, ["ComicInfo.xml", Buffer.from(info)], [SEAL, Buffer.from(sealed)]])
}

/** Read any CBZ. Names inside are used only for order. The opener in research/metal is the hardened version. */
export function unzip(b) {
  const end = b.lastIndexOf("PK\x05\x06", undefined, "latin1")
  if (end < 0) throw Error("Not a CBZ")
  const count = b.readUInt16LE(end + 10), files = []
  if (count > LIMITS.files) throw Error("Too many files")
  let at = b.readUInt32LE(end + 16), total = 0
  for (let i = 0; i < count; i++) {
    if (b.readUInt32LE(at) !== 0x02014b50) throw Error("Damaged CBZ")
    const how = b.readUInt16LE(at + 10), small = b.readUInt32LE(at + 20), full = b.readUInt32LE(at + 24)
    const nameSize = b.readUInt16LE(at + 28), extra = b.readUInt16LE(at + 30), note = b.readUInt16LE(at + 32), start = b.readUInt32LE(at + 42)
    const name = b.subarray(at + 46, at + 46 + nameSize).toString()
    if (full > LIMITS.page || (total += full) > LIMITS.total) throw Error("Too big")
    const body = start + 30 + b.readUInt16LE(start + 26) + b.readUInt16LE(start + 28), raw = b.subarray(body, body + small)
    if (how !== 0 && how !== 8) throw Error("Packed in a way we don't read")
    if (!name.endsWith("/")) files.push([name, how ? inflateRawSync(raw, { maxOutputLength: Math.max(full, 1) }) : raw])
    at += 46 + nameSize + extra + note
  }
  return files
}

/** Returns the pages in order. If a seal is inside and holds, `release` says who published it. */
export async function fromCbz(b) {
  const files = unzip(b), pictures = files.filter(([n]) => /\.(webp|avif|png|jpe?g|jxl)$/i.test(n)).sort((x, y) => inOrder(x[0], y[0]))
  const pages = await Promise.all(pictures.map(async ([name, bytes]) => ({ name, bytes, print: await sha(bytes) })))
  const sealed = files.find(([n]) => n === SEAL)?.[1]
  if (!sealed) return { pages, release: null }
  const release = await signed(sealed, JSON.parse(JSON.parse(sealed).body).by)
  if (!sound(release.files)) throw Error("Bad release inside")
  // A listed file counts whatever it is, and whatever it's called in here.
  const here = new Set(await Promise.all(files.map(([, bytes]) => sha(bytes))))
  return { pages, sealed, release: { ...release, print: await sha(sealed) }, missing: release.files.filter(p => !here.has(p.print)).length }
}
