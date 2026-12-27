// "What is this pile of pages, and where did it come from?"
// Nothing about the past is stored. A page's name is its fingerprint, so its origins can be worked out again at any time.
import { sha } from "./ferry.js"

/** `mine` is a list of fingerprints in reading order. `known` is every signed release we have the page list for. */
export function trace(mine, known) {
  const listed = known.map(r => ({ release: r, at: new Map(r.files.map((p, i) => [p.print, i])) }))
  const pages = mine.map(print => ({ print, from: listed.filter(k => k.at.has(print)).map(k => ({ release: k.release.print, by: k.release.by, page: k.at.get(print) + 1 })) }))
  const have = new Set(mine)
  const releases = listed.map(({ release: r, at }) => ({ release: r.print, title: r.title, by: r.by, have: r.files.filter(p => have.has(p.print)).length, of: r.files.length, missing: r.files.flatMap((p, i) => have.has(p.print) ? [] : [i + 1]) }))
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
    const before = i ? found[i - 1] : 0, after = end < found.length ? found[end] : release.files.length + 1
    if (after - before - 1 === end - i) for (let k = i; k < end; k++) if (!pages[k].from.length) out.push({ mine: k + 1, probably: before + 1 + k - i })
    i = end
  }
  return out
}

/** Finish an incomplete copy. `fetchPage(page)` gets one page from anywhere. The result is checked, so "anywhere" is safe. */
export async function finish(mine, release, fetchPage) {
  const have = new Set(mine), added = []
  for (const p of release.files) if (!have.has(p.print)) {
    const bytes = await fetchPage(p)
    if (await sha(bytes) !== p.print) throw Error("That page has been changed")
    added.push({ ...p, bytes })
  }
  return added
}

/** What changed between two releases? The fingerprints already know, so no pages are read. */
export function diff(before, after) {
  const was = before.files.map(p => p.print), now = after.files.map(p => p.print)
  const out = { same: 0, moved: [], redrawn: [], added: [], removed: [], bytes: 0 }
  const positions = new Map, used = new Set, unmatched = [], have = new Set(was)
  // Reserve matches in place before moving anything. Reverse order lets pop take
  // the earliest remaining position even when the same page occurs many times.
  for (let i = was.length - 1; i >= 0; i--) {
    if (was[i] === now[i]) { used.add(i); out.same++; continue }
    if (!positions.has(was[i])) positions.set(was[i], [])
    positions.get(was[i]).push(i)
  }
  now.forEach((print, i) => {
    if (print === was[i]) return
    const old = positions.get(print)?.pop()
    if (old === undefined) unmatched.push(i)
    else { used.add(old); out.moved.push({ from: old + 1, to: i + 1 }) }
    if (!have.has(print)) { have.add(print); out.bytes += after.files[i].bytes }
  })
  for (const i of unmatched) {
    if (i < was.length && !used.has(i)) { used.add(i); out.redrawn.push(i + 1) }
    else out.added.push(i + 1)
  }
  was.forEach((_, i) => { if (!used.has(i)) out.removed.push(i + 1) })
  return out
}
