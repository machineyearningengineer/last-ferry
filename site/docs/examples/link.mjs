import { link, webLink, read } from "./prototype/link.mjs"

console.log(link({ key: "KEY" }))
console.log(webLink("https://reader.example/", { key: "KEY", at: ["https://dock.example"] }))
console.log(read("ferry:KEY?at=https://dock.example").at)
