import { readFileSync } from "node:fs"
import { toCbz, fromCbz } from "./prototype/cbz.mjs"

const file = toCbz(readFileSync("./dock/r/RELEASE"), print => readFileSync("./dock/f/" + print))
const comic = await fromCbz(file) // any CBZ works. This one has a seal inside
console.log(comic.pages.length, "pages, sealed by", comic.release.by.slice(0, 8) + "…,", comic.missing, "missing")
