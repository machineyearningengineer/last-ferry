// Builds the site into site/dist (or a folder you name). Each page is one file that also works offline.
//   look.html   every mark that says something at a glance
//   index.html  the launch page     how.html  every part explained     docs.html (and docs.md)  for people writing code     play.html  a demo that runs in the browser     map.html  every screen, checked against the program     first.html  the first time you open it
import { fileURLToPath } from "node:url"
import { readFileSync, readdirSync, writeFileSync, mkdirSync } from "node:fs"
import { defs } from "./art.mjs"
import { lettering } from "./lettering.mjs"
import { how, art, languages } from "./how/build.mjs"
import { docs } from "./docs/build.mjs"
import { reader } from "./try/build.mjs"
import { client } from "./client.mjs"
import { maps } from "./map/build.mjs"
import { online, where } from "./online/build.mjs"

const read = f => readFileSync(new URL(f, import.meta.url), "utf8"), plain = s => s.replace(/^export /gm, "")
const dist = process.argv[2] ?? fileURLToPath(new URL("dist", import.meta.url))
mkdirSync(dist, { recursive: true })

// Numbers on the page come from the last test run, so they can't drift from the truth.
const tests = read("../prototype/results/swarm.txt"), forty = tests.match(/fleet: 40 ferries, ([\d.]+) s, publisher sent ([\d.]+) copies/)
const turns = m => tests.match(new RegExp(`model ${m}: .*?(\\d+) turns`))[1]
if (!forty || /FAIL/.test(tests)) throw Error("Run npm test first")

const howBody = read("how/body.html"), cut = (id, re) => howBody.match(new RegExp(`<section id="${id}">[\\s\\S]*?</section>`))[0].match(re)[0]
const fleet = cut("fleet", /<div class="fleet">[\s\S]*?<\/label><\/div><\/div>/).replace(/^<div class="fleet">|<\/div>$/g, "")
  .replace("{{mparts}}", turns("parts")).replace("{{mwhole}}", turns("whole")).replace("{{malone}}", turns("alone"))
  .replace("Everyone asks the publisher", "Everyone asks the source").replace("The publisher is online", "The source is online")
const lang = cut("lang", /<div class="demo lang">[\s\S]*?<\/p><\/div><\/div>/).replace("{{blank}}", languages.blank).replace("{{langs}}", languages.buttons)
// Where the code lives. Change it here if the project moves.
const REPO = "https://github.com/machineyearningengineer/last-ferry"
const cat = `<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 0c4.42 0 8 3.58 8 8a8.013 8.013 0 0 1-5.45 7.59c-.4.08-.55-.17-.55-.38 0-.27.01-1.13.01-2.2 0-.75-.25-1.23-.54-1.48 1.78-.2 3.65-.88 3.65-3.95 0-.88-.31-1.59-.82-2.15.08-.2.36-1.02-.08-2.12 0 0-.67-.22-2.2.82-.64-.18-1.32-.27-2-.27-.68 0-1.36.09-2 .27-1.53-1.03-2.2-.82-2.2-.82-.44 1.1-.16 1.92-.08 2.12-.51.56-.82 1.28-.82 2.15 0 3.06 1.86 3.75 3.64 3.95-.23.2-.44.55-.51 1.07-.46.21-1.61.55-2.33-.66-.15-.24-.6-.83-1.23-.82-.67.01-.27.38.01.53.34.19.73.9.82 1.13.16.45.68 1.31 2.69.94 0 .67.01 1.3.01 1.49 0 .21-.15.45-.55.38A7.995 7.995 0 0 1 0 8c0-4.42 3.58-8 8-8Z"/></svg>`, code = `<a class="code-link" href="${REPO}" aria-label="The code on GitHub" title="The code on GitHub">${cat}</a>`
// The three pieces of the ferry become separate parts, so it can hop.
const parts = s => { const [boat, lamp] = [`<path fill="currentColor" d="M10 6H36L31.5 34H10ZM3 40H61L51 58H13Z"/>`, `<path fill="#ffc845"`]; if (!s.includes(boat) || !s.includes(lamp)) throw Error("The logo changed, so hop.js needs new parts"); return s.replace(boat, `<path class="crate" fill="currentColor" d="M10 6H36L31.5 34H10Z"/><path class="hull" fill="currentColor" d="M3 40H61L51 58H13Z"/>`).replace(lamp, `<path class="lamp" fill="#ffc845"`) }
const lockup = parts(read("../brand/lockup.svg").replace(/#0e1b1e/g, "currentColor").replace("<svg ", '<svg style="color:var(--ink);overflow:visible" '))
const mark = read("../brand/mark.svg").replace(/#0e1b1e/g, "currentColor").replace('role="img"', 'aria-hidden="true"').replace(/<title>.*?<\/title>/, "").replace("<svg ", '<svg style="color:var(--ink)" ')
const fill = { lockup, code, seal: read("launch/seal.html"), mark, fleet, lang, dock: art.dock, boat: art.boat, light: art.light, fleet40: forty[1], copies40: forty[2] }
const body = read("launch/page.html").replace(/\{\{(\w+)\}\}/g, (_, k) => { if (!(k in fill)) throw Error("Nothing for " + k); return fill[k] })

const icon = Buffer.from(read("../brand/favicon.svg")).toString("base64")
const base = `${lettering}${read("look.css")}${read("style.css")}`, css = `${base}${read("how/extra.css")}${read("launch/launch.css")}`
const js = `{const WORDS=${JSON.stringify(languages.WORDS)};${plain(read("../prototype/fleet.mjs"))}\n${plain(read("../prototype/words.mjs"))}\n${read("how/page2.js").replaceAll("The publisher sent", "The source sent").replaceAll("Switch the publisher back on", "Switch the source back on").replaceAll("stops with the publisher", "stops with the source").replaceAll("never left the publisher", "never left the source")}}`
// Start the demo the first time someone scrolls to it. With reduced motion on, it waits for Play.
const start = `if (!matchMedia("(prefers-reduced-motion:reduce)").matches) { const seen = new IntersectionObserver(([e]) => { if (e.isIntersecting) { seen.disconnect(); if (document.querySelector("#fleetsay").textContent.startsWith("Nobody")) document.querySelector("#play").click() } }, { threshold: .6 }); seen.observe(document.querySelector("#boats")) }`
const about = "Keep your comics on your own device and read them offline."
const head = (title, page = "") => `<!doctype html><html lang="en-GB"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="color-scheme" content="light dark"><meta name="description" content="${about}"><title>${title}</title>${where(title, about, page)}<link rel="icon" href="data:image/svg+xml;base64,${icon}">`

const page = `${head("Last Ferry: sites go dark, you stay lit")}<style>${readdirSync(new URL("launch/lit/", import.meta.url)).filter(f => f.endsWith(".woff2")).map(f => `@font-face{font-family:"lit ${f.split(".")[0]}";src:url(data:font/woff2;base64,${readFileSync(new URL("launch/lit/" + f, import.meta.url)).toString("base64")})}`).join("")}@font-face{font-family:"LF Quote";font-style:italic;src:url(data:font/woff2;base64,${readFileSync(new URL("launch/quote.woff2", import.meta.url)).toString("base64")}) format("woff2")}${css}</style></head><body>${defs}<a class="skip" href="#main">Skip to the page</a>${body}<script>${js}</script><script>${start}</script><script>${read("launch/lit.js")}</script><script>${read("launch/peek.js")}</script><script>${read("launch/afloat.js")}</script><script>${read("fog.js")}${read("launch/night.js")}</script><script>${read("launch/end.js")}</script><script>${read("launch/get.js")}</script><script>{${read("hop.js")}}</script></body></html>`
writeFileSync(`${dist}/index.html`, page)
writeFileSync(`${dist}/how.html`, how.replace("</title>", `</title>${where("How Last Ferry works", about, "how")}`).replace('<nav class="route"', '<a href="index.html" style="display:block;margin:0 0 14px">Back to the start</a><nav class="route"').replace("<style>", `<link rel="icon" href="data:image/svg+xml;base64,${icon}"><style>`))
const sample = [1, 2, 3].map(n => readFileSync(new URL(`../prototype/page${n}.webp`, import.meta.url)).toString("base64")), differ = read("../prototype/mine.mjs").match(/export function diff[\s\S]*?\n}/)[0]
writeFileSync(`${dist}/try.html`, reader(head, lockup, sample))
const playJs = `const SAMPLE=${JSON.stringify(sample)};${read("pretend.js")}\n${read("play/play.js")}\n${client}\n${plain(differ)}\n${read("play/play2.js")}`
writeFileSync(`${dist}/play.html`, `${head("Play: lose the source, keep the comic", "play")}<style>${base}${read("play/play.css")}</style></head><body><a class="skip" href="#main">Skip to the demo</a>${read("play/page.html").replace("{{lockup}}", lockup).replace("{{code}}", code)}<script type="module">${playJs}</script><script>{${read("hop.js")}}</script></body></html>`)
const firstJs = ["fog", "first/sea", "first/covers", "first/folder", "first/sound", "first/sharing", "first/first"].map(f => read(`${f}.js`)).join("\n")
writeFileSync(`${dist}/first.html`, `${head("Ferry: the first time you open it", "first")}<style>${base}${read("first/first.css")}</style></head><body>${read("first/page.html").replace("{{mark}}", mark).replace("{{lamp}}", read("first/sharing.js").match(/LAMP = '(.*?)'/)[1])}<script>${firstJs}</script></body></html>`)
const drawn = new URL("../app/assets/icons/", import.meta.url), icons = Object.fromEntries(readdirSync(drawn).map(f => [f.slice(0, -4), readFileSync(new URL(f, drawn), "utf8").trim().replaceAll("#000", "currentColor").replace("<svg ", '<svg aria-hidden="true" ')]))
const glance = { css: read("look/glance.css"), body: read("look/page.html"), js: `const THEMES=${JSON.stringify(JSON.parse(read("look/themes.json")))},LOOK=${JSON.stringify(JSON.parse(read("../brand/look.json")))},ICONS=${JSON.stringify(icons)}\n${read("first/covers.js")}\n${read("look/glance.js")}` }
writeFileSync(`${dist}/look.html`, `${head("How Ferry looks", "look")}<style>${base}${glance.css}</style></head><body><main class="glance" style="max-width:1040px;margin:auto;padding:32px 20px">${glance.body}</main><script>${glance.js}</script></body></html>`)
writeFileSync(`${dist}/map.html`, maps({ css: base, head, lockup, code }))
const d = await docs({ css: base, head, mark, code }); writeFileSync(`${dist}/docs.html`, d.page); writeFileSync(`${dist}/docs.md`, d.markdown)
online({ dist, head, mark, css: base })
console.log(`${dist}: docs.html ${Math.round(d.page.length / 1024)} KB, index.html ${Math.round(page.length / 1024)} KB, how.html ${Math.round(how.length / 1024)} KB`)
