// A language layer: words that sit on top of someone else's art. Signed by the translator, pointing at pages by fingerprint.
// It holds plain text and positions. There's no HTML, no links and no fonts to load.
const LANG = /^[a-z]{2,3}(-[A-Za-z0-9]{2,8}){0,3}$/, pct = n => typeof n === "number" && n >= 0 && n <= 100
export const layer = (by, release, lang, name, pages) => JSON.stringify({ kind: "words", by, release, lang, name, pages })
/** Check a layer that has already passed its signature check. Returns it, or throws. */
export function check(it, release) { if (it?.kind !== "words" || it.release !== release.print || !LANG.test(it.lang) || typeof it.pages !== "object") throw Error("These words are for another release")
  const known = new Set(release.pages.map(p => p.print)); for (const [print, lines] of Object.entries(it.pages)) { if (!known.has(print)) throw Error("These words are for a page we don't have"); if (!Array.isArray(lines) || lines.length > 200) throw Error("Too many lines")
    for (const l of lines) if (![l.x, l.y, l.w, l.h].every(pct) || typeof l.say !== "string" || l.say.length > 2000) throw Error("Bad line") } return it }
/** Draw one page's words over its picture. textContent only, so nothing in a layer can run. */
export function draw(box, lines, lang) { box.replaceChildren(...lines.map(l => { const d = document.createElement("div"); d.className = l.kind ?? "speech"; d.lang = lang; d.dir = "auto"; d.style.cssText = `left:${+l.x}%;top:${+l.y}%;width:${+l.w}%;height:${+l.h}%`; const s = document.createElement("span"); s.textContent = l.say; d.append(s); return d })) }
