// "What is this pile of pages, and where did it come from?"
// Nothing about the past is stored. A page's name is its fingerprint, so its origins can be worked out again at any time.
import { sha } from "./ferry.js"

/** `mine` is a list of fingerprints in reading order. `known` is every signed release we have the page list for. */
export function trace(mine, known) {
  const listed = known.map(r => ({ release: r, at: new Map(r.pages.map((p, i) => [p.print, i])) }))
  const pages = mine.map(print => ({ print, from: listed.filter(k => k.at.has(print)).map(k => ({ release: k.release.print, by: k.release.by, page: k.at.get(print) + 1 })) }))
  const have = new Set(mine)
  const releases = listed.map(({ release: r, at }) => ({ release: r.print, title: r.title, by: r.by, have: r.pages.filter(p => have.has(p.print)).length, of: r.pages.length, missing: r.pages.flatMap((p, i) => have.has(p.print) ? [] : [i + 1]) }))
    .filter(r => r.have).sort((a, b) => b.have / b.of - a.have / a.of)
  return { pages, releases, only: pages.filter(p => !p.from.length).map(p => p.print), guesses: guess(pages, releases[0], known) }
}

/** A re-saved page has a new fingerprint. If the pages either side match and the gap is the same size, say which page it probably is. */
function guess(pages, best, known) {
  if (!best) return []
  const release = known.find(r => r.print === best.release), found = pages.map(p => p.from.find(f => f.release === best.release)?.page ?? 0), out = []
  for (let i = 0; i < found.length; i++) {
    if (found[i]) continue
    let end = i; while (end < found.length && !found[end]) end++
    const before = i ? found[i - 1] : 0, after = end < found.length ? found[end] : release.pages.length + 1
    if (after - before - 1 === end - i) for (let k = i; k < end; k++) if (!pages[k].from.length) out.push({ mine: k + 1, probably: before + 1 + k - i })
    i = end
  }
  return out
}

/** Finish an incomplete copy. `fetchPage(page)` gets one page from anywhere. The result is checked, so "anywhere" is safe. */
export async function finish(mine, release, fetchPage) {
  const have = new Set(mine), added = []
  for (const p of release.pages) if (!have.has(p.print)) {
    const bytes = await fetchPage(p)
    if (await sha(bytes) !== p.print) throw Error("That page has been changed")
    added.push({ ...p, bytes })
  }
  return added
}

/** What changed between two releases? The fingerprints already know, so no pages are read. */
export function diff(before, after) {
  const was = before.pages.map(p => p.print), now = after.pages.map(p => p.print), old = new Map(was.map((p, i) => [p, i])), fresh = new Set(now), out = { same: 0, moved: [], redrawn: [], added: [], removed: [] }
  now.forEach((p, i) => { if (!old.has(p)) (i < was.length && !fresh.has(was[i]) ? out.redrawn : out.added).push(i + 1); else if (old.get(p) === i) out.same++; else out.moved.push({ from: old.get(p) + 1, to: i + 1 }) })
  was.forEach((p, i) => { if (!fresh.has(p) && !out.redrawn.includes(i + 1)) out.removed.push(i + 1) })
  out.bytes = after.pages.filter(p => !old.has(p.print)).reduce((n, p) => n + p.bytes, 0); return out
}
