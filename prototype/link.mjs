// Ferry links. A magnet link names one fixed thing. A Ferry link can name a publisher, so it keeps leading to the newest release.
//   ferry:KEY                          this publisher's newest release
//   ferry:KEY/RELEASE                  exactly this release, for ever
//   ferry:KEY/RELEASE?page=PRINT       open at this page
//   ...?at=https://dock.example        places to try first. The link still works if they are gone and you know another
const KEY = /^[\w-]{43}$/, PRINT = /^[0-9a-f]{64}$/

export function link({ key, release, page, at = [] }) {
  const more = new URLSearchParams([...page ? [["page", page]] : [], ...at.map(a => ["at", a])]).toString()
  return `ferry:${key}${release ? "/" + release : ""}${more ? "?" + more : ""}`
}

/** The same link as an ordinary web address. What follows # never reaches the server that hosts the reader. */
export const webLink = (reader, it) => `${reader}#${link(it)}`

export function read(text) {
  const inner = text.startsWith("ferry:") ? text : text.slice(text.indexOf("#ferry:") + 1)
  const m = /^ferry:([^/?#]+)(?:\/([^?#]+))?(?:\?([^#]*))?$/.exec(inner)
  if (!m || text.length > 4096) throw Error("Not a Ferry link")
  const [, key, release, rest] = m, q = new URLSearchParams(rest), page = q.get("page") ?? undefined
  if (!KEY.test(key) || release && !PRINT.test(release) || page && !PRINT.test(page)) throw Error("Damaged Ferry link")
  const at = q.getAll("at").filter(a => { try { return new URL(a).protocol === "https:" } catch { return false } }).slice(0, 8)
  return { key, release, page, at }
}
