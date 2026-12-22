import { visit, compare, copy } from "./prototype/library.mjs"

const shelf = await visit("https://dock.example", "LIBRARY_KEY")
const cost = await compare("./my-library", shelf.items)
console.log("Have", cost.have, "of", cost.pages, "pages. The rest is", Math.round(cost.bytes / 1024), "KB")

await copy("./my-library", shelf.items, 5_000_000) // refuses to pass 5 MB
console.log("Now missing", (await compare("./my-library", shelf.items)).bytes, "bytes")
