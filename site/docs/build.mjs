// Turns docs.md into the docs page and a plain Markdown copy. Fields, requests and outputs all come from code that just ran.
import { mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { LISTS, REQUESTS } from "../../prototype/format.mjs"
import { WISH } from "../../prototype/community.mjs"
import { newKey, pack } from "../../prototype/pack.mjs"; import { client } from "../client.mjs"
import { examples } from "./run.mjs"

const read = f => readFileSync(new URL(f, import.meta.url), "utf8"), plain = s => s.replace(/^export /gm, ""), esc = s => String(s).replace(/[&<>"]/g, c => `&#${c.charCodeAt(0)};`)
const id = s => s.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "")

// What people can run into. The build stops if a message here is no longer in the code.
const ERRORS = [
  ["No copy can be reached", "Every dock was down, wrong or missing", "Add another dock, or try later"],
  ["This publisher signed two different versions. Its key may be stolen", "Two notices for the same shelf have the same key and number but name different lists", "Stop, and ask the publisher another way"],
  ["Not something this reader can show", "A file entry, size or sequence of pieces is invalid", "Ask the publisher to pack it again"],
  ["This browser only checks pages on a secure address", "The page was opened over plain HTTP", "Serve it over HTTPS"],
  ["not signed by this publisher", "The list was changed, or it’s somebody else’s", "Nothing. The next dock is tried"],
  ["made for a newer Ferry than this one", "The list is in a later version of the format", "Update"],
  ["changed page, thrown away", "A page didn’t match its fingerprint", "Nothing. The next dock is tried"],
  ["Damaged Ferry link", "Part of the link is missing", "Copy the whole link again"]
]
const source = ["ferry.js", "keys.js", "link.mjs"].map(f => read("../../prototype/" + f)).join(); for (const [m] of ERRORS) if (!source.includes(m)) throw Error(`The docs explain an error the code no longer has: ${m}`)

const TYPE = { text: "text", count: "whole number", key: "key", print: "fingerprint", web: "address", any: "any JSON value", kind: "media type" }
const plural = { text: "strings", print: "fingerprints", web: "addresses", file: "file entries", item: "shelf entries" }
function typeOf(t) {
  const list = Array.isArray(t), key = list ? t[0] : t.replace(/\?$/, "")
  const label = TYPE[key] ?? LISTS[key]?.name
  if (!label) throw Error(`Unknown format field type: ${key}`)
  return list ? `list of ${plural[key] ?? label}` : label
}
const table = (heads, rows) => `| ${heads.join(" | ")} |\n|${heads.map(() => "---").join("|")}|\n${rows.map(r => `| ${r.join(" | ")} |`).join("\n")}`
const line = read("../../prototype/results/line.txt"), slow = line.match(/a second took ([\d.]+) s/)[1], drops = line.match(/(\d+) connections, (\d+) KB sent[^,]*, ([\d.]+) s/)
function sizes() {
  const rows = read("../../research/encodings/sizes.csv").trim().split("\n")
  const [count, pieces, json, cb, pb, fb, rawC, rawP, rawF] = rows.at(-1).split(",").map(Number)
  if (rows[0] !== "facts,pieces,json,cbor_hex,proto_hex,flat_hex,cbor_raw,proto_raw,flat_raw" ||
      ![count, pieces, json, cb, pb, fb, rawC, rawP, rawF].every(n => Number.isSafeInteger(n) && n > 0)) throw Error("Check the encoding results")
  const n = x => x.toLocaleString("en-US")
  return table([`${n(count)} facts in ${n(pieces)} pieces`, "Hex IDs", "Raw IDs"], [
    ["JSON", n(json), "—"], ["CBOR", n(cb), n(rawC)], ["Protocol Buffers", n(pb), n(rawP)], ["FlatBuffers", n(fb), n(rawF)]
  ])
}
const fill = {
  architecture: () => read("../../docs/architecture.md").trim(), sizes,
  size: () => Math.round(client.length / 1024),
  results: () => `In our tests, a 200 KB page arrived in ${slow} seconds at 20 KB a second. On a line that dropped every 50 KB it took ${drops[1]} connections, and ${drops[2]} KB was sent in all.`,
  lists: () => Object.values(LISTS).map(l => `### ${l.name}\n\n${l.what}. ${l.path ? `Stored at \`${l.path}\`.` : l.post ? `Sent to \`${l.post}\`.` : `Found inside a ${LISTS[l.inside].name.toLowerCase()}.`}\n\n${table(["Field", "Type", "Meaning"], Object.entries(l.fields).map(([k, [t, what, may]]) => [`\`${k}\``, typeOf(t), what + (may || String(t).endsWith("?") ? ". Optional" : "")]))}`).join("\n\n"),
  requests: () => table(["Request", "Answered by", "What you get"], REQUESTS.map(([m, p, who, what]) => [`\`${m} ${p}\``, who, what])) + "\n\n`KEY` is a SHA-256 that stands for every key somebody will have, 43 characters of base64url. `PRINT` is a SHA-256 fingerprint, 64 lower-case hex characters.",
  states: () => table(["A request that is", "Can become"], Object.entries(WISH).map(([s, ways]) => [s, Object.values(ways).filter((v, i, a) => a.indexOf(v) === i).join(", ") || "Nothing. It’s finished"])),
  errors: () => table(["Message", "Why", "What to do"], ERRORS)
}

const NAMES = { read: "Read a comic", publish: "Publish", follow: "Follow a shelf", keep: "Keep a copy", cbz: "Make and open a CBZ", link: "Make and read a link", trace: "Trace and compare", words: "Build and check a translation", comments: "One conversation, any website", vouch: "On your own server", wish: "Ask for a series", news: "Listen", weak: "Carry on after a drop", http: "With curl" }
/** Colours for code: c is a comment, s is text, k is a word of the language, n is a number, f is something that's called, p is a name in data. */
const INKS = {
  html: { c: /<!--[\s\S]*?-->/, s: /"[^"]*"/, k: /<\/?[\w-]+|\/?>/, p: /[\w-]+(?==)/ },
  sh: { c: /^#.*$/, s: /"[^"]*"/, p: /https?:\/\/[^\s"]+/, k: /(?<=\s)-{1,2}[\w-]+|[|;]/, f: /(?<=^|\| |; )\w+/, n: /\b\d+\b/ },
  js: { c: /\/\/.*$/, s: /"(?:[^"\\\n]|\\.)*"|`(?:[^`\\]|\\.)*`/, k: /\b(?:import|from|const|let|await|async|for|of|new|if|return|true|false|null)\b|=>/, f: /\b\w+(?=\()/, p: /\b\w+(?=:)/, n: /\b\d[\d_]*\b/ },
  out: { p: /"\w+"(?=:)/, s: /"(?:[^"\\\n]|\\.)*(?:"|$)/, n: /\b\d[\d,.]*\b/ }
}
const paint = (code, lang) => { const kinds = Object.entries(INKS[lang]), re = new RegExp(kinds.map(([k, r]) => `(?<${k}>${r.source})`).join("|"), "gm")
  let out = "", at = 0; for (const m of code.matchAll(re)) { out += esc(code.slice(at, m.index)) + `<span class="${kinds.find(([k]) => m.groups[k] !== undefined)[0]}">${esc(m[0])}</span>`; at = m.index + m[0].length } return out + esc(code.slice(at)) }
const block = (name, code, lang, out) => `<div class="code"><header><span>${name}</span><button class="copy" type="button" aria-label="Copy the code: ${esc(name)}">Copy</button></header><pre><code>${paint(code, lang)}</code></pre>${out ? `<div class="said"><b>It prints</b><pre><samp>${paint(out, "out")}</samp></pre></div>` : ""}</div>`
const inline = s => s.split(/(`[^`]+`)/).map(x => x.startsWith("`") ? `<code>${esc(x.slice(1, -1))}</code>` : esc(x).replace(/\*\*(.+?)\*\*/g, "<b>$1</b>").replace(/\[(.+?)\]\((.+?)\)/g, '<a href="$2">$1</a>')).join("")
/** Just enough Markdown for docs.md. Code goes to the right-hand column, everything else stays on the left. */
function render(md, side) {
  return md.trim().split(/\n{2,}(?![^`]*\n```(?:\n|$)(?!\w))/).flatMap(b => {
    const f = /^```(\w+)\n([\s\S]*?)\n```$/.exec(b); if (f) { side.push(block(f[1] === "sh" ? "In your terminal" : "On your website", f[2], f[1])); return [] }
    if (b.startsWith("### ")) return `<h3 id="${id(b.slice(4))}">${inline(b.slice(4))}</h3>`
    if (b.startsWith("> ")) return `<blockquote><p>${inline(b.replace(/^> ?/gm, ""))}</p></blockquote>`
    if (b.startsWith("|")) { const [h, , ...r] = b.split("\n").map(l => l.slice(2, -2).split(" | ")); return `<table><thead><tr>${h.map(x => `<th scope="col">${inline(x)}</th>`).join("")}</tr></thead><tbody>${r.map(c => `<tr>${c.map((x, i) => `<td data-l="${esc(h[i])}"${i === 1 && h[1] === "Type" ? ' class="t"' : ""}>${inline(x)}</td>`).join("")}</tr>`).join("")}</tbody></table>` }
    if (/^1\. /.test(b)) return `<ol>${b.split("\n").map(l => `<li>${inline(l.replace(/^\d+\. /, ""))}</li>`).join("")}</ol>`
    if (b.startsWith("<")) return b
    return `<p>${inline(b.replace(/\n/g, " "))}</p>`
  }).join("\n")
}

export async function docs({ css, head, mark, code }) {
  const ran = await examples(), tmp = mkdtempSync(tmpdir() + "/ferry-live-"), key = newKey(), files = {}
  pack(tmp, key, { title: "The Last Ferry", number: 1, docks: [], pages: [1, 2, 3].map(n => ({ bytes: readFileSync(new URL(`../../prototype/page${n}.webp`, import.meta.url)), type: "image/webp", alt: `Page ${n} of The Last Ferry` })) })
  for (const d of ["by", "f"]) for (const f of readdirSync(`${tmp}/${d}`)) files[`${d}/${f}`] = readFileSync(`${tmp}/${d}/${f}`).toString("base64"); rmSync(tmp, { recursive: true })
  const live = `<div class="live"><div id="seat"></div><div><fieldset><legend>dock.example</legend><label><input type="checkbox" data-dock="dock" checked>Switched on</label><label><input type="checkbox" data-dock="dock" data-does="bend">Damage its pages</label></fieldset><fieldset><legend>spare.example</legend><label><input type="checkbox" data-dock="spare" checked>Switched on</label><label><input type="checkbox" data-dock="spare" data-does="bend">Damage its pages</label></fieldset><p id="livesay" role="status">Opening the comic.</p></div></div>`

  const talk = `<div class="talk"><div class="sites"><div class="one"><b>big-comics.example</b><div id="talk1"></div></div><div class="two"><b>small-fan-site.example</b><div id="talk2"></div></div></div><div class="mod place"><b>The moderator’s list</b><div id="waiting"></div></div></div>`
  const used = new Set, md = read("docs.md").replace(/\{\{(\w+)\}\}/g, (all, k) => fill[k]?.() ?? all).replace(/\{\{results line\}\}/g, fill.results), nav = [], out = [], copy = []
  for (const part of md.split(/^# /m).slice(1)) {
    const [title, ...rest] = part.split("\n"); nav.push(`<b>${title}</b>`); out.push(`<h1 class="part${out.length ? " water" : ""}">${title === "Start" ? "Using Last Ferry" : title}</h1>`); copy.push(`# ${title}`)
    for (const s of rest.join("\n").split(/^## /m).slice(1)) {
      const [name, ...text] = s.split("\n"), side = [], here = id(name); nav.push(`<a href="#${here}">${name}</a>`)
      let raw = text.join("\n").trim(); copy.push(`## ${name}\n\n${raw.replace(/\{\{(live|talk)\}\}/, `[Try the live example](https://lastferry.page/docs.html#${here})`).replace(/\{\{example (\w+)\}\}/g, (_, e) => `\`\`\`${ran[e].lang}\n${ran[e].code}\n\`\`\`\n\nIt prints:\n\n\`\`\`\n${ran[e].out}\n\`\`\``)}`)
      raw = raw.replace(/\{\{example (\w+)\}\}/g, (_, e) => { if (!ran[e]) throw Error("No example called " + e); used.add(e); side.push(block(NAMES[e], ran[e].code, ran[e].lang, ran[e].out)); return "" })
      const html = render(raw.replace(/\n{3,}/g, "\n\n").replace("{{live}}", live).replace("{{talk}}", talk), side); if (/\{\{/.test(html)) throw Error("Something in docs.md wasn't filled in: " + html.match(/\{\{.*?\}\}/)[0])
      out.push(`<section id="${here}"${side.length ? "" : ' class="wide"'}><div><h2><a href="#${here}">${name}</a></h2>${html}</div>${side.length ? `<div class="side">${side.join("")}</div>` : ""}</section>`)
    }
  }
  const idle = Object.keys(ran).filter(e => !used.has(e)); if (idle.length) throw Error("Examples nobody shows: " + idle)
  const local = f => plain(read("../../prototype/" + f)).replace(/^import .*$/gm, ""), mono = readFileSync(new URL("../mono.woff2", import.meta.url)).toString("base64")
  const js = `${read("docs.js")}\n{const FILES=${JSON.stringify(files)},FROM=${JSON.stringify(key.id)};${read("../pretend.js")}\n${read("live.js")}\n${client}\n${local("community-rules.mjs")}\n${local("community.mjs")}\n${local("comments.js")}\n${read("live2.js")}\n${read("talk.js")}}`
  const page = `${head("Last Ferry docs", "docs")}<style>${css}${read("docs.css").replace("MONO", mono)}</style></head><body><a class="skip" href="#main">Skip to the docs</a><header class="bar"><div><a class="brand" href="index.html" aria-label="Last Ferry, home">${mark}<b><span>Last Ferry</span></b></a><div class="search" role="search"><input id="find" type="search" placeholder="Search the docs" aria-label="Search the docs" autocomplete="off"><kbd aria-hidden="true">/</kbd><ul id="found" hidden></ul></div><nav aria-label="Main"><a href="play.html">Play</a><a href="how.html">How it works</a>${code}</nav></div></header><div class="docs"><aside><details id="menu" open><summary>Contents</summary><nav class="route" aria-label="Contents">${nav.join("")}</nav></details></aside><main id="main" tabindex="-1">${out.join("\n")}</main></div><script type="module">${js.replaceAll("</script", "<\\/script")}</script></body></html>`
  return { page, markdown: copy.join("\n\n") + "\n" }
}
