// Draws the moving picture in the README. It replays a real run of prototype/fleet.mjs, so nothing in it is staged.
// The website goes offline as soon as every page is out somewhere. The ferries finish without it.
import { writeFileSync } from "node:fs"
import { fleet } from "../prototype/fleet.mjs"

const F = 8, P = 12, STEP = 0.6, REST = 4
const sim = fleet("parts", F, P), when = Array.from({ length: F }, () => Array(P).fill(0)); let gone = 0
while (!sim.done()) {
  if (!gone && Array.from({ length: P }, (_, p) => sim.has.some(h => h[p])).every(Boolean)) { sim.here = false; gone = sim.turn }
  const moves = sim.step(); if (!moves.length) throw Error("stuck")
  for (const [, f, p] of moves) when[f][p] = sim.turn
}
const total = (sim.turn + 1) * STEP + REST, at = t => (t * STEP / total * 100).toFixed(2), W = 760, H = 300
export function draw({ ink, hollow }) {
  const amber = "#ffc845", turns = Array.from({ length: sim.turn }, (_, i) => i + 1)
  const css = turns.map(t => `@keyframes t${t}{0%,${at(t)}%{fill:transparent;stroke:${hollow}}${(+at(t) + .01).toFixed(2)}%,${at(t + 1)}%{fill:${amber};stroke:${ink}}${(+at(t + 1) + .01).toFixed(2)}%,98%{fill:${ink};stroke:${ink}}100%{fill:transparent;stroke:${hollow}}}.t${t}{animation:t${t} ${total}s infinite}`).join("")
    + `@keyframes on{0%,${at(gone + 1)}%{opacity:1}${(+at(gone + 1) + 1).toFixed(2)}%,98%{opacity:0}100%{opacity:1}}@keyframes off{0%,${at(gone + 1)}%{opacity:0}${(+at(gone + 1) + 1).toFixed(2)}%,98%{opacity:1}100%{opacity:0}}.on{animation:on ${total}s infinite}.off{animation:off ${total}s infinite}`
    + `@media(prefers-reduced-motion:reduce){*{animation:none!important}.p{fill:${ink};stroke:${ink}}.on{opacity:0}.off{opacity:1}}`
  const cells = (x, y, w, h, gap, cls) => Array.from({ length: P }, (_, p) => `<rect ${cls(p)} x="${x + p % 6 * (w + gap)}" y="${y + (p > 5) * (h + gap)}" width="${w}" height="${h}" rx="1.5"/>`).join("")
  const site = (cls, fill, dash) => `<g class="${cls}"><rect x="2" y="78" width="164" height="128" rx="10" fill="none" stroke="${dash ? hollow : ink}" stroke-width="3"${dash ? ' stroke-dasharray="7 7"' : ""}/>${dash ? "" : `<path d="M2 102H166" stroke="${ink}" stroke-width="3"/>`}${dash ? "" : cells(20, 118, 17, 30, 5, () => `fill="${fill}"`)}</g>`
  const boats = when.map((row, f) => { const x = 216 + f % 4 * 138, y = 44 + (f > 3) * 128; return cells(x + 11, y, 14, 26, 4, p => `class="p t${row[p]}" fill="transparent" stroke="${hollow}" stroke-width="1.5"`) + `<path fill="${ink}" d="M${x} ${y + 64}h126l-17 20h-92Z"/>` }).join("")
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" role="img"><title>A website sends pages to eight ferries. It goes offline, and the ferries finish by sharing with each other.</title><style>${css}</style>${site("on", ink)}${site("off", ink, true)}${boats}</svg>\n`
}
if (process.argv[1]?.endsWith("crossing.mjs")) {
  const out = new URL("../brand/", import.meta.url).pathname
  writeFileSync(out + "crossing.svg", draw({ ink: "#0e1b1e", hollow: "#c5d0d2" })); writeFileSync(out + "crossing-dark.svg", draw({ ink: "#e9eeed", hollow: "#34494f" }))
  console.log(`${sim.turn} turns, website gone after turn ${gone}, it sent ${sim.sent} pages of ${F * P}`)
}
