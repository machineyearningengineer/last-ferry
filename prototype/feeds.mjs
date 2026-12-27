// One shelf in, a whole site out. A shelf is a signed list. These turn it into things other software already reads.
const esc = s => String(s ?? "").replace(/[<>&"']/g, c => `&#${c.charCodeAt(0)};`)
const title = i => i.series && i.label ? `${i.series}, ${i.label}` : i.series || i.title
const when = d => { const t = new Date(d ?? 0); return isNaN(t) ? new Date(0) : t }

/** Group a shelf into series. Chapter order is the order on the list, so "10.5", "Extra" and "Season 2, 1" need no rules. */
export function catalogue(shelf) {
  const series = new Map
  for (const i of shelf.items) {
    const id = `${i.from}/${i.series ?? i.title}`
    if (!series.has(id)) series.set(id, { id, title: i.series ?? i.title, by: i.from, chapters: [] })
    series.get(id).chapters.push({ label: i.label ?? "1", title: i.title, release: i.release, from: i.from, date: i.date, docks: i.docks })
  }
  return [...series.values()]
}

/** What changed since the shelf I last saw? */
export function added(before, after) { const old = new Set(before?.items.map(i => i.release)); return after.items.filter(i => !old.has(i.release)) }

/** RSS, for feed readers and bots. `page(item)` is the web address people should land on. */
export const rss = (shelf, home, page) => `<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0"><channel><title>${esc(shelf.name)}</title><link>${esc(home)}</link><description>New releases from ${esc(shelf.name)}</description>
${[...shelf.items].sort((a, b) => when(b.date) - when(a.date)).slice(0, 100).map(i => `<item><title>${esc(title(i))}</title><link>${esc(page(i))}</link><guid isPermaLink="false">${esc(i.release)}</guid>${i.date ? `<pubDate>${when(i.date).toUTCString()}</pubDate>` : ""}</item>`).join("\n")}
</channel></rss>\n`

/** OPDS 1.2, which KOReader, Panels and other comic apps already open. A ferry serves the CBZ. A plain dock can't make one. */
export const opds = (shelf, home) => `<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom"><id>urn:ferry:${esc(shelf.by)}</id><title>${esc(shelf.name)}</title><updated>${when(shelf.items.map(i => i.date).filter(Boolean).sort().at(-1)).toISOString()}</updated>
<link rel="self" type="application/atom+xml;profile=opds-catalog;kind=acquisition" href="${esc(home)}/opds"/>
${shelf.items.map(i => `<entry><id>urn:sha256:${esc(i.release)}</id><title>${esc(title(i))}</title><updated>${when(i.date).toISOString()}</updated><link rel="http://opds-spec.org/acquisition" type="application/vnd.comicbook+zip" href="${esc(home)}/cbz/${esc(i.release)}.cbz"/></entry>`).join("\n")}
</feed>\n`
