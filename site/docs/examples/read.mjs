import { open, page } from "./prototype/ferry.js"

const comic = await open("KEY", ["https://dock.example"])
console.log(comic.title, "has", comic.files.length, "pages")

const [picture, from] = await page(comic, 0) // checked before you get it
console.log(picture.type, picture.size, "bytes from", from)
