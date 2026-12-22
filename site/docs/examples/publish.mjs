import { readFileSync } from "node:fs"
import { newKey, pack } from "./prototype/pack.mjs"

const key = newKey() // keep this safe. It proves the comic is yours
const release = pack("./my-dock", key, {
  title: "The Last Ferry", number: 1, docks: [],
  pages: [1, 2, 3].map(n => ({ bytes: readFileSync(`./prototype/page${n}.webp`), type: "image/webp", alt: "" }))
})
console.log("Published", release.slice(0, 12) + "…")
