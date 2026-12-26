// Like ferry/test.mjs, give each page a PNG header and distinct incompressible bytes.
import { createHash } from "node:crypto"
import { writeFileSync } from "node:fs"
import { zip } from "../../prototype/onefile.mjs"

const header = Buffer.from("89504e470d0a1a0a0000000d4948445200000320000004b0", "hex")
const pages = Array.from({ length: 16 }, (_, i) =>
  [String(i + 1).padStart(4, "0") + ".png", Buffer.concat([header, createHash("shake256", { outputLength: 262144 - header.length }).update(`town page ${i}`).digest()])])
writeFileSync(process.argv[2], zip(pages))
