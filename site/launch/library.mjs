// The picture at the end of the launch page. A library burns, and the copies keep sailing out of it.
// It moves with CSS alone (see launch.css). Paused, it's still a whole picture, because every part starts partway through.
let seed = 7; const rnd = () => (seed = seed * 16807 % 2147483647) / 2147483647, f = n => +n.toFixed(1)
const INK = "#0b1619", PALE = "#eef2f2", AMBER = "#ffc845", RED = "#d9694a"
const later = (time, wait = rnd()) => `style="animation-duration:${f(time)}s;animation-delay:${f(-time * wait)}s"`
const dash = (x, y, w, c, t, more = "") => `<path d="M${f(x)} ${f(y)}h${f(w)}" stroke="${c}" stroke-width="${f(t)}"${more}/>`
// Each row of water slides back and forth at its own pace. The fire's light on it flickers.
const sea = Array.from({ length: 9 }, (_, r) => { let row = "", x = -900 - rnd() * 60; const y = 262 + r * r * 1.15 + r * 5
  while (x < 2000) { const w = 10 + r * 3 + rnd() * 22, lit = Math.abs(x + w / 2 - 170) < 120 - r * 7 && rnd() < .75; row += dash(x, y, w, lit ? AMBER : "#2b4a51", 1.6 + r * .22, lit ? ` class="glint" ${later(1.2 + rnd() * 1.6)}` : ""); x += w + 12 + r * 2 + rnd() * 20 }
  return `<g class="tide" ${later(7 + r * .8)}>${row}</g>` }).join("")
// Flames are upright dashes, tallest in the middle. Sparks are short ones that get away.
const roof = x => 106 + Math.abs(x - 170) * .34, up = (x, y, h, c, t, kind, time) => `<path class="${kind}" d="M${f(x)} ${f(y)}v${f(-h)}" stroke="${c}" stroke-width="${f(t)}" ${later(time)}/>`
const fire = Array.from({ length: 110 }, () => { const x = 58 + rnd() * 224, tall = 1 - Math.abs(x - 170) / 122, high = rnd() ** 1.5; return up(x, roof(x) - high * 84 * (.25 + tall * .75), 9 + rnd() * 17 * (1 - high * .6), rnd() < .74 ? AMBER : rnd() < .4 ? PALE : RED, 5 - high * 2.4, "flame", .7 + rnd() * .9) }).join("")
  + Array.from({ length: 16 }, () => { const x = 90 + rnd() * 160; return up(x, roof(x) - 30, 4, rnd() < .8 ? AMBER : RED, 2.4, "spark", 3 + rnd() * 3) }).join("")
const columns = [0, 1, 2, 3, 4].map(n => `<path d="M${78 + n * 41} 158h20v80h-20z" fill="#3a5a61"/>`).join("") + [0, 1, 2, 3].map(n => `<path class="glint" ${later(1.4 + n * .3)} d="M${102 + n * 41} 168h13v70h-13z" fill="${AMBER}"/>`).join("")
// The same five cargoes as the ferries at the top of the page.
const CARGO = [
  `<path fill="${PALE}" d="M10 6H36L31.5 34H10Z"/><path fill="${AMBER}" d="M42 6H54V34H37.5Z"/>`,
  `<path fill="${PALE}" d="M9 9h8v25H9zM19 15h6v19h-6zM43 34L49.5 10L56.5 12L50 34Z"/><path fill="${AMBER}" d="M27 5h11v29H27z"/>`,
  `<path fill="${PALE}" d="M7 8h33v26H7z"/><path fill="${INK}" d="M18.5 13.5L31 21L18.5 28.5Z"/><path fill="${AMBER}" d="M43.5 34V20L55 13V34Z"/>`,
  `<circle cx="23" cy="19" r="15" fill="${PALE}"/><circle cx="23" cy="19" r="6.5" fill="${INK}"/><path fill="${AMBER}" d="M42 14h12v20H42zM19.5 19a3.5 3.5 0 1 1 7 0a3.5 3.5 0 1 1-7 0"/>`,
  `<path fill="${PALE}" d="M7 10h36v24H7z"/><path fill="none" stroke="${INK}" stroke-width="2.6" d="M7 11.5L25 25L43 11.5"/><path fill="${AMBER}" d="M48 2h2.5L61 5V10L50.5 13V34H48Z"/>`]
const wake = `<g stroke-linecap="round">${dash(8, 66, 22, PALE, 2.4)}${dash(36, 66, 20, AMBER, 2.4)}${dash(18, 74, 30, AMBER, 2.6)}${dash(26, 82, 14, PALE, 2.4)}</g>`
const LEG = 78, fleet = CARGO.map((c, i) => `<g class="leave" ${later(LEG, .08 + i / CARGO.length)}><g class="bob" ${later(3.2 + i * .3)}><path fill="${INK}" d="M-3 0H67V62H-3Z" opacity=".55"/>${c}<path fill="${PALE}" d="M3 40H61L51 58H13Z"/></g>${wake}</g>`).reverse().join("")
export const library = `<svg viewBox="0 0 1096 380" preserveAspectRatio="xMinYMax slice" role="img" aria-label="A library on fire at the water’s edge. Ferries keep sailing out of it, each carrying something: comics, books, a film, a record, a letter"><g stroke-linecap="round" fill="none">${sea}</g>${fleet}<g stroke-linecap="round" fill="none">${fire}</g><path fill="#2b4a51" d="M170 104L292 146V158H48V146ZM60 238H280V250H60ZM44 250H296V262H44Z"/>${columns}</svg>`
