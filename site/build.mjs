// Builds the site into site/dist (or a folder you name). Each page is one file that also works offline.
//   index.html  the launch page     how.html  every part explained     docs.html (and docs.md)  for people writing code     play.html  a demo that runs in the browser
import { readFileSync, writeFileSync, mkdirSync } from "node:fs"
import { defs } from "./art.mjs"
import { how, art, languages } from "./how/build.mjs"
import { docs } from "./docs/build.mjs"

const read = f => readFileSync(new URL(f, import.meta.url), "utf8"), plain = s => s.replace(/^export /gm, "")
const dist = process.argv[2] ?? new URL("dist", import.meta.url).pathname
mkdirSync(dist, { recursive: true })

// Numbers on the page come from the last test run, so they can't drift from the truth.
const tests = read("../prototype/results/swarm.txt"), forty = tests.match(/fleet: 40 ferries, ([\d.]+) s, publisher sent ([\d.]+) copies/)
const turns = m => tests.match(new RegExp(`model ${m}: .*?(\\d+) turns`))[1]
if (!forty || /FAIL/.test(tests)) throw Error("Run npm test first")

const howBody = read("how/body.html"), cut = (id, re) => howBody.match(new RegExp(`<section id="${id}">[\\s\\S]*?</section>`))[0].match(re)[0]
const fleet = cut("fleet", /<div class="fleet">[\s\S]*?<\/label><\/div><\/div>/).replace(/^<div class="fleet">|<\/div>$/g, "")
  .replace("{{mparts}}", turns("parts")).replace("{{mwhole}}", turns("whole")).replace("{{malone}}", turns("alone"))
  .replace("Everyone asks the publisher", "Everyone asks the website").replace("The publisher is online", "The website is online")
const lang = cut("lang", /<div class="demo lang">[\s\S]*?<\/p><\/div><\/div>/).replace("{{blank}}", languages.blank).replace("{{langs}}", languages.buttons)
const lockup = read("../brand/lockup.svg").replace(/#0e1b1e/g, "currentColor").replace("<svg ", '<svg style="color:var(--ink)" ')
const mark = read("../brand/mark.svg").replace(/#0e1b1e/g, "currentColor").replace('role="img"', 'aria-hidden="true"').replace(/<title>.*?<\/title>/, "").replace("<svg ", '<svg style="color:var(--ink)" ')
const fill = { lockup, mark, fleet, lang, dock: art.dock, boat: art.boat, light: art.light, fleet40: forty[1], copies40: forty[2] }
const body = read("launch/page.html").replace(/\{\{(\w+)\}\}/g, (_, k) => { if (!(k in fill)) throw Error("Nothing for " + k); return fill[k] })

const font = readFileSync(new URL("font.woff2", import.meta.url)).toString("base64"), icon = Buffer.from(read("../brand/favicon.svg")).toString("base64")
const base = `/* Atkinson Hyperlegible Next, Braille Institute, SIL Open Font License 1.1 */@font-face{font-family:"Atkinson Hyperlegible Next";font-weight:400 700;src:url(data:font/woff2;base64,${font}) format("woff2")}${read("style.css")}`, css = `${base}${read("how/extra.css")}${read("launch/launch.css")}`
const js = `{const WORDS=${JSON.stringify(languages.WORDS)};${plain(read("../prototype/fleet.mjs"))}\n${plain(read("../prototype/words.mjs"))}\n${read("how/page2.js").replaceAll("The publisher sent", "The website sent").replaceAll("Switch the publisher back on", "Switch the website back on").replaceAll("stops with the publisher", "stops with the website").replaceAll("never left the publisher", "never left the website")}}`
// Start the demo the first time someone scrolls to it. With reduced motion on, it waits for Play.
const start = `if (!matchMedia("(prefers-reduced-motion:reduce)").matches) { const seen = new IntersectionObserver(([e]) => { if (e.isIntersecting) { seen.disconnect(); if (document.querySelector("#fleetsay").textContent.startsWith("Nobody")) document.querySelector("#play").click() } }, { threshold: .6 }); seen.observe(document.querySelector("#boats")) }`
const about = "Last Ferry lets readers keep comics going after a website shuts down, and proves nobody has changed a page."
const head = title => `<!doctype html><html lang="en-GB"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="color-scheme" content="light dark"><meta name="description" content="${about}"><title>${title}</title><link rel="icon" href="data:image/svg+xml;base64,${icon}">`

const page = `${head("Last Ferry: comics that outlive the website")}<style>${css}</style></head><body>${defs}<a class="skip" href="#main">Skip to the page</a>${body}<script>${js}</script><script>${start}</script></body></html>`
writeFileSync(`${dist}/index.html`, page)
writeFileSync(`${dist}/how.html`, how.replace('<nav class="route"', '<a href="index.html" style="display:block;margin:0 0 14px">Back to the start</a><nav class="route"').replace("<style>", `<link rel="icon" href="data:image/svg+xml;base64,${icon}"><style>`))
const sample = [1, 2, 3].map(n => readFileSync(new URL(`../prototype/page${n}.webp`, import.meta.url)).toString("base64")), differ = read("../prototype/mine.mjs").match(/export function diff[\s\S]*?\n}/)[0]
const playJs = `const SAMPLE=${JSON.stringify(sample)};${read("pretend.js")}\n${read("play/play.js")}\n${plain(read("../prototype/ferry.js"))}\n${plain(differ)}\n${read("play/play2.js")}`
writeFileSync(`${dist}/play.html`, `${head("Play: lose a website, keep the comic")}<style>${base}${read("play/play.css")}</style></head><body><a class="skip" href="#main">Skip to the demo</a>${read("play/page.html").replace("{{lockup}}", lockup)}<script type="module">${playJs}</script></body></html>`)
const d = await docs({ css: base, head, mark }); writeFileSync(`${dist}/docs.html`, d.page); writeFileSync(`${dist}/docs.md`, d.markdown)
console.log(`${dist}: docs.html ${Math.round(d.page.length / 1024)} KB, index.html ${Math.round(page.length / 1024)} KB, how.html ${Math.round(how.length / 1024)} KB`)
