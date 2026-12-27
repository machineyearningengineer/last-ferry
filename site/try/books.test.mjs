import { readFileSync } from "node:fs"
import { test } from "node:test"
import assert from "node:assert/strict"

const read = path => readFileSync(new URL(path,import.meta.url))
const code = read("books.js").toString(), png = read("../../app/assets/app/icon.png"), jpg = read("../../ferry/page.jpg")
const samples = [1,2,3].map(n => read("../../prototype/page" + n + ".webp").toString("base64"))
const file = (bytes, name = "personal.png") => new File([bytes],name,{type:"text/plain"})
class Reader {
  async readAsDataURL(blob) {
    this.result = "data:" + blob.type + ";base64," + Buffer.from(await blob.arrayBuffer()).toString("base64")
    this.onload()
    this.onloadend()
  }
}
const load = (decode, reader = Reader) => Function("SAMPLE","createImageBitmap","FileReader",
  code + "\nreturn {makeBooks,importBook,imageSize}")(samples,decode,reader)

test("four independent samples have covers, sequential panels and reading alternatives", () => {
  const {makeBooks} = load(), books = makeBooks()
  assert.deepEqual(books.map(b => b.id), ["crossing","fox","tide","garden"])
  const pages = books.flatMap(b => b.pages)
  assert.equal(new Set(pages.map(p => p.src)).size,12)
  for (const page of pages) assert.ok(page.alt.length > 50)
  assert.deepEqual(books[0].pages.map(p => p.src),samples.map(s => "data:image/webp;base64," + s))
  for (const url of books.map(b => b.cover).concat(pages.slice(3).map(p => p.src))) {
    const markup = decodeURIComponent(url.split(",")[1])
    assert.match(markup,/^<svg .*viewBox="0 0 600 880".*<\/svg>$/)
    assert.doesNotMatch(markup,/undefined|NaN|href=|<script|<image/)
  }
  books[0].pages.pop()
  assert.equal(makeBooks()[0].pages.length,3)
})

test("selected files stay in numeric order, are decoded serially and retain no filename", async () => {
  let count = 0, closed = 0
  const {importBook} = load(async blob => {
    assert.equal(closed,count++)
    const side = blob.type === "image/jpeg" ? 900 : 1024
    return {width:side,height:side,close:() => closed++}
  })
  const book = await importBook([file(png,"private10.png"),file(jpg,"private2.jpg")])
  assert.equal(book.cover,book.pages[0].src)
  assert.equal(book.cover,"data:image/jpeg;base64,"+jpg.toString("base64"))
  assert.equal(book.pages[1].src,"data:image/png;base64,"+png.toString("base64"))
  assert.equal(closed,2)
  assert.ok(!JSON.stringify(book).includes("private"))
})

test("import budgets and format checks apply before decoding", async () => {
  const {importBook} = load(async () => assert.fail("Unexpected decoder call"))
  await assert.rejects(importBook([]),/1 to 12/)
  await assert.rejects(importBook(Array(13).fill(file(jpg))),/1 to 12/)
  await assert.rejects(importBook([{size:16*1024*1024+1}]),/16 MiB/)
  await assert.rejects(importBook([file(png.subarray(0,90))]),/complete/)
  await assert.rejects(importBook([file(jpg.subarray(0,20))]),/complete/)
  await assert.rejects(importBook([file("<svg></svg>")]),/complete/)
  const animated = Buffer.from(png)
  animated.write("acTL",37)
  await assert.rejects(importBook([file(animated)]),/animation/)
  const huge = Buffer.from(png)
  huge.writeUInt32BE(8000,16)
  await assert.rejects(importBook([file(huge)]),/8 megapixels/)
})

test("a combined pixel limit stops even small compressed files", async () => {
  const large = Buffer.from(png)
  large.writeUInt32BE(3000,16)
  large.writeUInt32BE(2001,20)
  let closed = 0
  const {importBook} = load(async () => ({width:3000,height:2001,close:() => closed++}))
  await assert.rejects(importBook(Array(4).fill(file(large))),/24 megapixels/)
  assert.equal(closed,3)
})

test("decoder refusal or reset drops the pending import and closes every open bitmap", async () => {
  const controller = new AbortController()
  let closed = 0
  const {importBook} = load(async () => {
    controller.abort()
    return {width:900,height:900,close:() => closed++}
  })
  await assert.rejects(importBook([file(jpg)],controller.signal), {name:"AbortError"})
  assert.equal(closed,1)
  await assert.rejects(load(async () => { throw Error("bad") }).importBook([file(jpg)]),/could not be read/)
})
