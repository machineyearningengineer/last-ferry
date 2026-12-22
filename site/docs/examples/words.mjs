import { layer, check } from "./prototype/words.mjs"

const page = "a".repeat(64), release = { print: "b".repeat(64), pages: [{ print: page }] }
const words = JSON.parse(layer("KEY", release.print, "ja", "A translator", {
  [page]: [{ x: 8, y: 60, w: 38, h: 12, say: "まだ動いているの？" }] // percentages of the picture
}))
console.log(check(words, release).lang, "fits this release")
