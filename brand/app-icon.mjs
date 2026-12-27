// Draws the phone's icons from the mark. Run: node brand/app-icon.mjs PLAYWRIGHT_FOLDER   (it needs Chrome)
import { fileURLToPath } from "node:url"
import { createRequire } from "node:module"
import { mkdirSync, readFileSync } from "node:fs"
const { chromium } = createRequire(import.meta.url)(process.argv[2]), here = fileURLToPath(new URL(".", import.meta.url)), out = `${here}../app/assets/app`
const boat = readFileSync(`${here}mark.svg`, "utf8").match(/<path.*\/>/)[0]
// On night, with the lamp's own light. The middle 80% is all a round icon shows.
const icon = (ink, amber, back, glow) => `<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024"><defs><radialGradient id="g"><stop offset="0" stop-color="#ffc845" stop-opacity=".42"/><stop offset=".45" stop-color="#ffc845" stop-opacity=".13"/><stop offset="1" stop-color="#ffc845" stop-opacity="0"/></radialGradient></defs>${back ? `<rect width="1024" height="1024" fill="${back}"/>` : ""}${glow ? `<circle cx="650" cy="418" r="430" fill="url(#g)"/>` : ""}<g transform="translate(224 224) scale(9)">${boat.replace("#0e1b1e", ink).replace("#ffc845", amber)}</g></svg>`
const b = await chromium.launch({ channel: "chrome" }), p = await b.newPage({ viewport: { width: 1024, height: 1024 } }); mkdirSync(out, { recursive: true })
for (const [name, svg] of [["icon", icon("#eef2f2", "#ffc845", "#13262b", true)], ["icon-dark", icon("#eef2f2", "#ffc845", "#0b1619", true)], ["icon-mono", icon("#ffffff", "#ffffff", "", false)]]) { await p.setContent(`<style>body{margin:0;background:transparent}svg{display:block}</style>${svg}`); await p.screenshot({ path: `${out}/${name}.png`, omitBackground: name === "icon-mono" }) }
await b.close()
