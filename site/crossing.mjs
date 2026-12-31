// Draws the moving picture in the README: the home page's night, replaying a real run of prototype/fleet.mjs, so nothing in it is staged.
// The website goes dark as soon as every page is out somewhere. The ferries finish without it, and each one lights up when it has every page.
import { writeFileSync } from "node:fs"
import { fleet } from "../prototype/fleet.mjs"

const F = 8, P = 12, STEP = 0.8, REST = 5, W = 760, H = 380, SKY = 118
const sim = fleet("parts", F, P), when = Array.from({ length: F }, () => Array(P).fill(0)), from = when.map(r => r.slice()); let gone = 0
while (!sim.done()) {
  if (!gone && Array.from({ length: P }, (_, p) => sim.has.some(h => h[p])).every(Boolean)) { sim.here = false; gone = sim.turn }
  const moves = sim.step(); if (!moves.length) throw Error("stuck")
  for (const [a, f, p] of moves) { when[f][p] = sim.turn; from[f][p] = a }
}
const total = (sim.turn + 1) * STEP + REST, pc = s => +(s / total * 100).toFixed(2), at = t => pc(t * STEP), n1 = v => +v.toFixed(1)
const night = "#0e1b1e", dim = "#2c444a", ink = "#eef2f2", amber = "#ffc845"
// The same boats, further away: the back row is smaller and nearer the horizon.
const place = f => f < 4 ? { x: 226 + f * 128, y: 158, s: .8 } : { x: 196 + (f - 4) * 141, y: 272, s: 1 }
const cell = (f, p) => { const { x, y, s } = place(f); return [x + (14 + p % 6 * 16.5) * s, y + (p > 5) * 25 * s, s] }
const dash = (x, y, w, c, more = "") => `<path ${more}stroke="${c}" stroke-width="${n1(1 + (y - SKY) / 130)}" d="M${n1(x)} ${n1(y)}h${n1(w)}"/>`
let seed = 9; const rnd = () => (seed = seed * 48271 % 2147483647) / 2147483647
const shine = (x, y, w, s) => [0, 1, 2, 3].map(i => dash(x + w * (.19 + .07 * i + (rnd() - .5) * .12), y + (7 + i * 8) * s, w * (.62 - .14 * i), amber)).join("")

// From `a` to `b` something changes, and it changes back just before the loop starts again.
const change = (name, t, before, after) => `@keyframes ${name}{0%,${at(t)}%{${before}}${n1(at(t) + 2)}%,98%{${after}}100%{${before}}}.${name}{animation:${name} ${total}s infinite}`
const turns = Array.from({ length: sim.turn }, (_, i) => i + 1), fly = at(1), full = when.map(r => Math.max(...r))
const css = turns.map(t => `@keyframes t${t}{0%,${at(t)}%{fill:${night};stroke:${dim}}${at(t) + .01}%,${at(t + 1)}%{fill:${amber};stroke:${amber}}${n1(at(t + 1) + 1)}%,98%{fill:${ink};stroke:${ink}}100%{fill:${night};stroke:${dim}}}.t${t}{animation:t${t} ${total}s infinite}`).join("")
  + change("off", gone + .3, "opacity:1", "opacity:0") + [...new Set(full)].map(t => change("lit" + t, t, "opacity:0", "opacity:1") + change("hull" + t, t, "fill:#8fa3a7", `fill:${ink}`)).join("")
  + `@keyframes go{0%{transform:translate(var(--x),var(--y));opacity:0}${n1(fly * .12)}%{opacity:1}${fly}%{transform:none;opacity:1}${fly + .01}%,100%{transform:none;opacity:0}}@keyframes up{0%{transform:none;animation-timing-function:cubic-bezier(0.2, 0.7, 0.1, 1)}${pc(STEP / 2)}%{transform:translateY(var(--h));animation-timing-function:cubic-bezier(0.5, 0, 0.9, 0.55)}${fly}%,100%{transform:none}}`
  + `.go{opacity:0;animation:go ${total}s linear infinite}.go>*{animation:up ${total}s infinite;animation-delay:inherit}`
  + `@keyframes bob{from{transform:translateY(-1.5px) rotate(-.7deg)}to{transform:translateY(1.5px) rotate(.7deg)}}.bob{animation:bob 2.6s cubic-bezier(0.45, 0, 0.1, 1) infinite alternate;transform-box:fill-box;transform-origin:50% 90%}@keyframes sea{from{transform:translateX(-7px)}to{transform:translateX(7px)}}.sea{animation:sea 5s cubic-bezier(0.45, 0, 0.1, 1) infinite alternate}`
  + `@media(prefers-reduced-motion:reduce){*{animation:none!important}.p{fill:${ink};stroke:${ink}}.off{opacity:0}}`

let sea = ["", ""], row = 0
for (let y = SKY + 4; y < H; y += 6 + (y - SKY) / 22, row++) for (let x = rnd() * 30 - 20; x < W; x += 26 + rnd() * 34 + (y - SKY) / 8) sea[row % 2] += dash(x, y, 9 + (y - SKY) / 11, rnd() < .12 ? "#3f5d63" : "#20363b")
const stars = Array.from({ length: 46 }, () => `<circle cx="${n1(rnd() * W)}" cy="${n1(rnd() * (SKY - 14))}" r="${n1(.5 + rnd() * .6)}" fill="#6f878c"/>`).join("")
// The website stands on posts at the left, with its pages in the window.
const S = { x: 34, y: 76, w: 116, h: 92 }, panes = c => Array.from({ length: P }, (_, p) => `<rect x="${S.x + 13 + p % 6 * 15.6}" y="${S.y + 30 + (p > 5) * 26}" width="11.5" height="20" rx="1.5" ${c}/>`).join("")
const site = `<path stroke="${dim}" stroke-width="5" d="M${S.x + 20} ${S.y + S.h}v52M${S.x + S.w - 20} ${S.y + S.h}v52"/><rect x="${S.x}" y="${S.y}" width="${S.w}" height="${S.h}" rx="8" fill="#13262a" stroke="${dim}" stroke-width="3"/><path stroke="${dim}" stroke-width="3" d="M${S.x} ${S.y + 19}h${S.w}"/>${panes(`fill="none" stroke="${dim}"`)}`
  + `<g class="off"><rect x="${S.x}" y="${S.y}" width="${S.w}" height="${S.h}" rx="8" fill="#1a3035" stroke="${ink}" stroke-width="3"/><path stroke="${ink}" stroke-width="3" d="M${S.x} ${S.y + 19}h${S.w}"/>${[0, 1, 2].map(i => `<circle cx="${S.x + 12 + i * 9}" cy="${S.y + 10}" r="2.4" fill="${amber}"/>`).join("")}${panes(`fill="${ink}"`)}${shine(S.x - 4, S.y + S.h + 52, S.w + 8, 1)}</g>`
const boats = when.map((r, f) => { const { x, y, s } = place(f), w = 126 * s, d = y + 53 * s
  return `<g class="lit${full[f]}">${shine(x, d + 20 * s, w, s)}</g><g class="bob" style="animation-delay:-${n1(f * 1.7 % 5.2)}s"><path fill="${night}" d="M${x} ${d}h${w}l${-17 * s} ${22 * s}h${-92 * s}Z"/>${r.map((t, p) => { const [cx, cy] = cell(f, p); return `<rect class="p t${t}" x="${n1(cx)}" y="${n1(cy)}" width="${n1(13 * s)}" height="${n1(21.5 * s)}" rx="1.5" fill="${night}" stroke="${dim}" stroke-width="1.5"/>` }).join("")}<path class="hull${full[f]}" fill="${ink}" d="M${x} ${d}h${w}l${n1(-17 * s)} ${n1(22 * s)}h${n1(-92 * s)}Z"/></g>` }).join("")
const pages = when.map((r, f) => r.map((t, p) => { const [x, y, s] = cell(f, p), a = from[f][p], [ax, ay] = a < 0 ? [S.x + 13 + p % 6 * 15.6, S.y + 30 + (p > 5) * 26] : cell(a, p), far = Math.hypot(ax - x, ay - y)
  return `<g class="go" style="--x:${n1(ax - x)}px;--y:${n1(ay - y)}px;--h:-${n1(14 + far * .13)}px;animation-delay:${n1((t - 1) * STEP - total)}s"><rect x="${n1(x)}" y="${n1(y)}" width="${n1(13 * s)}" height="${n1(21.5 * s)}" rx="1.5" fill="${amber}"/></g>` }).join("")).join("")
const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" role="img"><title>A website sends pages to eight ferries. It goes dark, and the ferries finish by sharing with each other.</title><style>${css}</style><clipPath id="c"><rect width="${W}" height="${H}" rx="14"/></clipPath><g clip-path="url(#c)" fill="none"><rect width="${W}" height="${H}" fill="${night}"/>${stars}<g class="sea">${sea[0]}</g><g class="sea" style="animation-delay:-2.5s">${sea[1]}</g>${site}${boats}${pages}</g></svg>\n`
writeFileSync(new URL("../brand/crossing.svg", import.meta.url), svg)
console.log(`${sim.turn} turns, website gone after turn ${gone}, it sent ${sim.sent} pages of ${F * P}, ${Math.round(svg.length / 1024)} KB`)
