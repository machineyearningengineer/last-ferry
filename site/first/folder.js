// Finds the comics in a folder and reads one cover from each. Files are read in place, and nothing leaves this page.
const FOLDER = (() => {
  const PICTURE = /\.(jpe?g|png|webp|avif|gif)$/i, order = new Intl.Collator(undefined, { numeric: true }).compare, MOST = 64 << 20
  const parts = f => (f.webkitRelativePath || f.name).split("/")
  /** One entry per CBZ, and one per folder of loose pictures. Only names are looked at here. */
  function works(files) {
    const loose = new Map, found = []
    for (const f of files) {
      const path = parts(f), last = path.at(-1); if (last.startsWith(".")) continue
      if (/\.(cbz|zip)$/i.test(last)) found.push({ name: last.replace(/\.\w+$/, ""), cover: () => fromCbz(f) })
      else if (PICTURE.test(last)) { const at = path.slice(0, -1).join("/"), had = loose.get(at); if (!had || order(last, had.name) < 0) loose.set(at, f) }
    }
    for (const [at, f] of loose) found.push({ name: at.split("/").slice(-2).join(", ") || "Pictures", cover: async () => f })
    return found.sort((a, b) => order(a.name, b.name))
  }
  /** The first picture in a CBZ. It reads the list at the end of the file, then that one picture. */
  async function fromCbz(f) {
    const view = async (a, b) => new DataView(await f.slice(a, b).arrayBuffer()), tail = await view(Math.max(0, f.size - 65557), f.size)
    let end = tail.byteLength - 22; while (end >= 0 && tail.getUint32(end, true) !== 0x06054b50) end--; if (end < 0) throw Error("not a CBZ")
    const size = tail.getUint32(end + 12, true), from = tail.getUint32(end + 16, true); if (size > MOST) throw Error("its list is too long")
    const list = await view(from, from + size); let first = null
    for (let at = 0; at + 46 <= list.byteLength && list.getUint32(at, true) === 0x02014b50;) {
      const n = list.getUint16(at + 28, true), name = new TextDecoder().decode(new Uint8Array(list.buffer, at + 46, Math.min(n, list.byteLength - at - 46)))
      if (PICTURE.test(name) && !/(^|\/)(\.|__MACOSX)/.test(name) && (!first || order(name, first.name) < 0)) first = { name, way: list.getUint16(at + 10, true), size: list.getUint32(at + 20, true), at: list.getUint32(at + 42, true) }
      at += 46 + n + list.getUint16(at + 30, true) + list.getUint16(at + 32, true)
    }
    if (!first || first.size > MOST || ![0, 8].includes(first.way)) throw Error("no picture we can read")
    const head = await view(first.at, first.at + 30), start = first.at + 30 + head.getUint16(26, true) + head.getUint16(28, true), raw = f.slice(start, start + first.size)
    return first.way ? new Response(raw.stream().pipeThrough(new DecompressionStream("deflate-raw"))).blob() : raw
  }
  /** Reads up to `most` covers, a few at a time. They arrive as they're ready, so `at` says where each belongs. One bad file never stops the rest. */
  async function covers(found, most, arrived) {
    const queue = [...found.slice(0, most).entries()]; await Promise.all(Array.from({ length: 4 }, async () => { for (let next; (next = queue.shift());) { const [at, w] = next; try { const p = await createImageBitmap(await w.cover()); arrived({ ...COVERS.fit(w.name, p), at }); p.close() } catch { } } }))
  }
  return { works, covers }
})()
