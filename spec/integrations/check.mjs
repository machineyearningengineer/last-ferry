// Reference reader for the public journey. No network, Ferry code or executable input.
import { spawnSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { isDeepStrictEqual as same } from "node:util"

const here = import.meta.dirname
const read = (dir, file) => readFileSync(join(dir, file), "utf8")
const atom = "application/atom+xml"
const pse = "http://vaemendis.net/opds-pse/stream"
const acquisition = "http://opds-spec.org/acquisition"
const get = (effect, path, type) => ({ effect, method: "GET", path, status: 200, type })
function need(yes, code) { if (!yes) throw new Error(code) }
const numeric = n => typeof n === "string" && /^\d+$/.test(n) && Number(n) <= 4294967295
function one(links, rel) {
  const matches = links.filter(l => l.rel === rel)
  need(matches.length === 1, "relation")
  return matches[0]
}

// Offline interoperability example only. This profile grants no runtime adapter permissions.
function neutral({ connection, page, requests }, catalogue, series) {
  const base = new URL(connection)
  const root = base.pathname
  need(base.origin === "https://shelf.invalid" && connection === base.origin + root &&
    /^\/(?:[a-zA-Z0-9_-]+\/)+$/.test(root), "connection")
  function local(path) {
    need(path.startsWith(root) && /^\/[a-zA-Z0-9_./-]+$/.test(path.split("?")[0]) &&
      new URL(path, base).pathname === path.split("?")[0], "origin")
    return path
  }
  for (const feed of [catalogue, series]) {
    need(feed?.title?.trim() && feed.entries.length === 1 && feed.entries[0].title?.trim(), "feed")
  }
  const folder = one(catalogue.entries[0].links, "subsection")
  need(folder.type?.split(";")[0] === atom && !folder.href.includes("?"), "media")
  const expected = [get("catalogue.read", root, atom), get("catalogue.read", local(folder.href), atom)]
  const image = one(series.entries[0].links, pse)
  need(["image/png", "image/jpeg"].includes(image.type), "media")
  need(numeric(image.pages) && +image.pages >= 1 && +image.pages <= 5000, "count")
  need(requests.length === 2 || requests.length === 3, "exchange")
  need(Number.isInteger(page) && page > 0 && page <= +image.pages, "page")
  const parts = image.href.split("{pageNumber}")
  need(parts.length === 2 && !parts[1] && /(?:\/|\?page=)$/.test(parts[0]) &&
    !parts[0].replace(/\?page=$/, "").includes("?"), "image")
  const path = local(parts[0] + (page - 1))
  if (requests.length === 3) expected.push(get("page.read", path, image.type))
  need(same(requests, expected), "exchange")
}

function trace(input, catalogue, series) {
  if (input.profile === "opds:atom-pse:0") return neutral(input, catalogue, series)
  const { profile, connection, page, requests } = input
  need(profile === "opds:kavita-atom:0", "profile")
  const base = new URL(connection)
  const match = /^((?:\/[a-zA-Z0-9_-]+)*)\/api\/opds\/(EXAMPLE_KEY)$/.exec(base.pathname)
  need(match && base.origin === "https://shelf.invalid" && connection === base.origin + base.pathname, "connection")
  const [, prefix, key] = match
  const root = base.pathname
  function path(link) {
    const href = link.href
    need(typeof href === "string" && href.startsWith("/") && !href.startsWith("//") &&
      !/[\\#\s]/.test(href) && new URL(href, base).origin === base.origin, "origin")
    need(href.startsWith(root + "/") || href.startsWith(root + "?"), "connection")
    return href
  }
  function navigation(link) {
    need(link.type?.split(";")[0] === atom, "media")
    return path(link)
  }
  for (const feed of [catalogue, series]) {
    need(feed && feed.author === "Kavita" && feed.entries.length === 1, "feed")
    for (const { title, links } of [feed, ...feed.entries]) {
      need(title?.trim() && !title.includes(key) && !decodeURIComponent(title.replace(/%(?![0-9a-f]{2})/gi, "%25")).includes(key), "title")
      for (const { rel = "", type = "" } of links) {
        const media = type.split(";")[0]
        if (["subsection", "next"].includes(rel)) need(media === atom, "media")
        if (rel === pse) need(["image/jpeg", "image/png"].includes(media), "media")
        if (/\/acquisition(?:\/open-access)?$/.test(rel)) {
          need([acquisition, acquisition + "/open-access"].includes(rel), "relation")
          need(["application/x-cbz", "application/zip"].includes(media), "media")
        }
      }
    }
  }
  const next = navigation(one(catalogue.links, "next"))
  need(/^\?(page|pageNumber)=\d+$/.test(next.slice(root.length)) && numeric(next.split("=")[1]), "pagination")
  const folder = navigation(one(catalogue.entries[0].links, "subsection"))
  const route = folder.slice(root.length)
  need(/^\/series\/\d+$/.test(route) && numeric(route.slice(8)), "folder")
  const links = series.entries[0].links
  const files = links.filter(l => [acquisition, acquisition + "/open-access"].includes(l.rel))
  need(files.length === 1, "relation")
  const [file] = files
  const [download, options] = path(file).split(/\?(.*)/)
  const archive = /^\/series\/(\d+)\/volume\/(\d+)\/chapter\/(\d+)\/download\/([^/]+)$/.exec(download.slice(root.length))
  need(archive && archive.slice(1, 4).every(numeric) && archive[1] === route.slice(8), "archive")
  const filename = decodeURIComponent(archive[4])
  need(!/[\\/%?#]/.test(filename) && /\.cbz$/i.test(filename) && !filename.includes(key), "archive")
  if (options) for (const name of new URLSearchParams(options).keys()) need(name.toLowerCase() === "markasread", "archive")
  const image = one(links, pse)
  need(numeric(image.pages) && +image.pages >= 1 && +image.pages <= 5000, "count")
  need(Number.isInteger(page) && page >= 1 && page <= +image.pages, "page")
  const stream = path(image)
  need(stream.startsWith(root + "/image?"), "image")
  const ids = {}
  const fields = []
  for (const field of stream.split(/\?(.*)/)[1].split("&")) {
    const [name, value] = field.split(/=(.*)/)
    if (decodeURIComponent(name).toLowerCase() === "saveprogress") continue
    need(!Object.hasOwn(ids, name), "image")
    if (name === "pageNumber") need(value === "{pageNumber}", "image")
    else need(["libraryId", "seriesId", "volumeId", "chapterId"].includes(name) && numeric(value), "image")
    ids[name] = +value
    fields.push(name + "=" + (name === "pageNumber" ? page - 1 : value))
  }
  need(Object.keys(ids).length === 5, "image")
  delete ids.pageNumber
  need(ids.seriesId === +archive[1] && ids.volumeId === +archive[2] && ids.chapterId === +archive[3], "identity")
  const expected = [root, next, folder].map(target => get("catalogue.read", target, atom))
  expected.push(get("page.read", root + "/image?" + fields.join("&") + "&saveProgress=false", image.type.split(";")[0]))
  expected.push(get("library.keep", download + "?markAsRead=false", file.type.split(";")[0]))
  need(Array.isArray(requests) && [3, 4, 5, 6, 7].includes(requests.length), "length")
  if (requests.length >= 6) {
    const n = requests[5]?.result?.pageNum
    need(Number.isInteger(n) && n >= 0 && n <= +image.pages, "position")
    const headers = { "x-api-key": key }
    expected.push({ ...get("progress.read", prefix + "/api/Reader/get-progress?chapterId=" + ids.chapterId,
      "application/json"), headers, result: { ...ids, pageNum: n } })
    if (requests.length === 7) {
      need(page > 1, "ambiguous")
      expected.push({ effect: "progress.write", method: "POST", path: prefix + "/api/Reader/progress",
        headers: { ...headers, "content-type": "application/json" },
        body: { ...ids, pageNum: input.finished === true ? +image.pages : page - 1 },
        status: 200, type: "application/json", result: true })
    }
  }
  for (const [i, request] of requests.entries()) {
    need(request.effect === expected[i].effect, "effect")
    need(same(request, expected[i]), "exchange")
  }
}

function run(dir, cases) {
  const original = JSON.parse(read(dir, "journey.json"))
  const casesToRun = [{ name: "provided" }, ...cases]
  const texts = casesToRun.flatMap(c => ["catalogue", "series"].map(key => {
    let xml = read(dir, key + ".xml")
    if (c[key]) {
      const [find, replace] = c[key]
      need(xml.includes(find), "fixture")
      xml = xml.replace(find, replace)
    }
    return xml
  }))
  const result = spawnSync("python3", ["-I", "-S", join(here, "atom.py")], {
    input: JSON.stringify(texts), encoding: "utf8", maxBuffer: 8 * 1024 * 1024
  })
  need(result.status === 0, "python3")
  const feeds = JSON.parse(result.stdout)
  for (const [i, c] of casesToRun.entries()) {
    const input = structuredClone(original)
    Object.assign(input, c.set)
    for (const [index, changes] of Object.entries(c.change ?? {})) Object.assign(input.requests[index], changes)
    if (c.length) input.requests.length = c.length
    let reason
    try { trace(input, feeds[i * 2], feeds[i * 2 + 1]) } catch (e) { reason = e.message }
    if (reason !== c.refuse) {
      console.error("Case", i + 1, c.name, "expected", c.refuse ?? "accept", "got", reason ?? "accept")
      process.exitCode = 1
    }
  }
  if (!process.exitCode) console.log("ok ", original.profile, casesToRun.length, "offline journeys")
}

try {
  need(process.argv.length <= 3, "arguments")
  if (process.argv[2]) run(process.argv[2], [])
  else for (const dir of [here, join(here, "neutral")]) run(dir, JSON.parse(read(dir, "cases.json")))
} catch {
  console.error("Check the fixture directory, JSON files and Python 3 installation.")
  process.exitCode = 1
}
