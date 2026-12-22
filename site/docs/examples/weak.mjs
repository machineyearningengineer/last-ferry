import { pull } from "./prototype/ferry.js"

// Two docks. If the first drops at byte 9,000, the second carries on from there.
const docks = ["https://gone.example", "https://dock.example"], why = []
const bytes = await pull(docks, "PAGE", PAGE_BYTES, { why })
console.log(bytes.length, "bytes, checked")
console.log("Went on after", why[0])
