// Checks how the first run finds comics in a folder. It reads real CBZ bytes, whole and broken.
import { readFileSync } from "node:fs"
import { deflateRawSync } from "node:zlib"
import { zip } from "../../prototype/onefile.mjs"

const FOLDER = Function(`${readFileSync(new URL("folder.js", import.meta.url), "utf8")};return FOLDER`)()
let failed = 0; const check = (name, ok) => { console.log(`${ok ? "ok" : "FAIL"} ${name}`); failed += !ok }
const file = (path, ...bytes) => Object.assign(new File(bytes, path.split("/").at(-1)), { webkitRelativePath: path }), text = async b => await b.text()
const refuses = async w => { try { await w.cover(); return false } catch { return true } }

const cbz = zip([["b/10.png", Buffer.from("ten")], ["b/2.png", Buffer.from("two")], ["ComicInfo.xml", Buffer.from("<x/>")], ["__MACOSX/1.png", Buffer.from("junk")]])
/** The same thing by hand, squeezed, because our own zips never are. */
function squeezed(name, body) {
  const raw = deflateRawSync(body), n = Buffer.from(name), head = Buffer.alloc(30), list = Buffer.alloc(46), end = Buffer.alloc(22)
  head.writeUInt32LE(0x04034b50, 0); head.writeUInt16LE(8, 8); head.writeUInt32LE(raw.length, 18); head.writeUInt32LE(body.length, 22); head.writeUInt16LE(n.length, 26)
  list.writeUInt32LE(0x02014b50, 0); list.writeUInt16LE(8, 10); list.writeUInt32LE(raw.length, 20); list.writeUInt32LE(body.length, 24); list.writeUInt16LE(n.length, 28)
  end.writeUInt32LE(0x06054b50, 0); end.writeUInt16LE(1, 8); end.writeUInt16LE(1, 10); end.writeUInt32LE(46 + n.length, 12); end.writeUInt32LE(30 + n.length + raw.length, 16)
  return Buffer.concat([head, n, raw, list, n, end])
}
const found = FOLDER.works([file("Mine/Fox/Chapter 2/02.jpg", "second"), file("Mine/Fox/Chapter 2/1.jpg", "first"), file("Mine/Fox/Chapter 10/1.jpg", "tenth"), file("Mine/Whale.cbz", cbz), file("Mine/.hidden/.DS_Store", "x"), file("Mine/notes.txt", "x"), file("Mine/Zed.zip", squeezed("1.jpg", Buffer.from("squeezed"))), file("Mine/torn.cbz", cbz.subarray(0, 40)), file("Mine/words.cbz", zip([["a.txt", Buffer.from("x")]]))])
const by = name => found.find(w => w.name === name)

check("one work for each CBZ and each folder of pictures", found.length === 6)
check("chapter 2 comes before chapter 10", found[0].name === "Fox, Chapter 2" && found[1].name === "Fox, Chapter 10")
check("the cover is page 1, not whichever came first", await text(await by("Fox, Chapter 2").cover()) === "first")
check("inside a CBZ, page 2 comes before page 10, and junk is skipped", await text(await by("Whale").cover()) === "two")
check("a squeezed page opens too", await text(await by("Zed").cover()) === "squeezed")
check("a torn CBZ is refused", await refuses(by("torn")))
check("a CBZ with no pictures is refused", await refuses(by("words")))
check("an empty folder finds nothing", FOLDER.works([]).length === 0)
process.exit(failed ? 1 : 0)
