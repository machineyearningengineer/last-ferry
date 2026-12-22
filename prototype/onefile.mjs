// A whole release in one file: chapter-3.ferry. It's an ordinary ZIP, so any unzip tool opens it, and it unpacks into a dock.
// The first entry says what it is, uncompressed, the way EPUB does. Pages are already compressed, so nothing is squeezed twice.
import { crc32 } from "node:zlib"
export const onefile = files => zip([["mimetype", Buffer.from("application/vnd.ferry+zip")], ...files])
export function zip(files) { const out = [], list = []; let at = 0
  for (const [name, data] of files) { const n = Buffer.from(name), h = Buffer.alloc(30), c = Buffer.alloc(46), crc = crc32(data)
    h.writeUInt32LE(0x04034b50); h.writeUInt16LE(20, 4); h.writeUInt16LE(0x21, 12); h.writeUInt32LE(crc, 14); h.writeUInt32LE(data.length, 18); h.writeUInt32LE(data.length, 22); h.writeUInt16LE(n.length, 26)
    c.writeUInt32LE(0x02014b50); c.writeUInt16LE(20, 4); h.copy(c, 6, 4, 30); c.writeUInt32LE(at, 42); out.push(h, n, data); list.push(c, n); at += 30 + n.length + data.length }
  const end = Buffer.alloc(22), dir = Buffer.concat(list); end.writeUInt32LE(0x06054b50); end.writeUInt16LE(files.length, 8); end.writeUInt16LE(files.length, 10); end.writeUInt32LE(dir.length, 12); end.writeUInt32LE(at, 16); return Buffer.concat([...out, dir, end]) }
