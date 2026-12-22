import { visit } from "./prototype/library.mjs"
import { catalogue, added } from "./prototype/feeds.mjs"

const shelf = await visit("https://dock.example", "LIBRARY_KEY")
for (const s of catalogue(shelf)) console.log(s.title, "→", s.chapters.map(c => c.label).join(", "))

const seen = { items: shelf.items.slice(0, 2) } // what you saved last time
console.log("New since then:", added(seen, shelf).map(i => i.label).join(", "))
