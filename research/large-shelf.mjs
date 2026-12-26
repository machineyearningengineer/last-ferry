// Tiny, distinct two-page archives exercise the scanner and index, not image decoding.
import { mkdirSync, writeFileSync } from "node:fs"
import { zip } from "../prototype/onefile.mjs"
import { deflateSync, crc32 } from "node:zlib"
import { join } from "node:path"

const root = process.argv[2], count = Number(process.argv[3] ?? 1000)
if (!root || !Number.isSafeInteger(count) || count < 1 || count > 10000) throw Error("Give a new directory and 1 to 10000 series")
mkdirSync(root)
const word = n => { const b = Buffer.alloc(4); b.writeUInt32BE(n); return b }
function chunk(kind, data) {
  const bytes = Buffer.concat([Buffer.from(kind), data])
  return Buffer.concat([word(data.length), bytes, word(crc32(bytes))])
}
const header = Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"), chunk("IHDR", Buffer.from("00000001000000010802000000", "hex"))])
const end = chunk("IEND", Buffer.alloc(0))
const page = n => Buffer.concat([header, chunk("IDAT", deflateSync(word(n))), end])
for (let i = 0; i < count; i++) {
  const folder = join(root, "Volume " + String(i).padStart(5, "0"))
  mkdirSync(folder)
  for (let j = 1; j <= 100; j++) {
    const n = (100 * i + j) * 2
    writeFileSync(join(folder, "Chapter " + j + ".cbz"), zip([["1.png", page(n)], ["2.png", page(n + 1)]]))
  }
}
