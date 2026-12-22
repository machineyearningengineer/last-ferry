// The end of the page. A library burns on the shore, its smoke goes up the page, and ferries carry the copies away.
// Everything is a dash. Tap the water for ripples, or a ferry to push it.
{
  const end = document.querySelector("#end"), canvas = end.querySelector("canvas"), hold = end.querySelector(".hold-end"), c = canvas.getContext("2d")
  const INK = "#0b1619", DEEP = "#2b4a51", PALE = "#eef2f2", AMBER = "#ffc845", calm = matchMedia("(prefers-reduced-motion:reduce)").matches
  const path = d => new Path2D(d), hash = (a, b) => { const n = Math.sin(a * 127.1 + b * 311.7) * 43758.5453; return n - Math.floor(n) }
  // Smooth noise. It wanders, where a sine wave only goes back and forth.
  const wander = (t, id) => { const i = Math.floor(t), f = t - i, s = f * f * (3 - 2 * f); return hash(i, id) * (1 - s) + hash(i + 1, id) * s }
  const HULL = path("M3 40H61L51 58H13Z"), CARGO = [["M10 6H36L31.5 34H10Z", "M42 6H54V34H37.5Z"], ["M9 9h8v25H9zM19 15h6v19h-6zM43 34L49.5 10L56.5 12L50 34Z", "M27 5h11v29H27z"], ["M7 8h33v26H7zM18.5 13.5V28.5L31 21Z", "M43.5 34V20L55 13V34Z"], ["M38 19a15 15 0 1 1-30 0a15 15 0 1 1 30 0M29.5 19a6.5 6.5 0 1 0-13 0a6.5 6.5 0 1 0 13 0", "M42 14h12v20H42zM19.5 19a3.5 3.5 0 1 1 7 0a3.5 3.5 0 1 1-7 0"], ["M7 10h36v24H7zM7 13L25 26.5L43 13V10L25 23.5L7 10Z", "M48 2h2.5L61 5V10L50.5 13V34H48Z"]].map(p => p.map(path))
  const WALLS = path("M0 -158L122 -116V-104H-122V-116ZM-110 -24H110V-12H-110ZM-126 -12H126V0H-126Z"), COLUMNS = path([0, 1, 2, 3, 4].map(n => `M${-92 + n * 41} -104h20v80h-20z`).join(""))
  let W, H, D, shore, size, fire, ferries, sparks = [], flames = [], smoke = [], rings = [], clock = 0, last = 0, seen = false, on = !calm, due = [0, 0, 0]
  const dash = (x, y, len, thick, turn, colour, alpha = 1) => { if (len <= 0 || alpha <= .01) return; const a = Math.cos(turn) * len / 2, b = Math.sin(turn) * len / 2; c.globalAlpha = alpha; c.strokeStyle = colour; c.lineWidth = thick; c.beginPath(); c.moveTo(x - a, y - b); c.lineTo(x + a, y + b); c.stroke() }
  const mix = (a, b, t) => { const p = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16)), A = p(a), B = p(b); return `rgb(${A.map((v, i) => Math.round(v + (B[i] - v) * t))})` }
  // A flame cools as it climbs: pale, amber, red, then gone.
  const HEAT = Array.from({ length: 24 }, (_, i) => { const t = i / 23; return t < .14 ? mix("#fff3cf", AMBER, t / .14) : t < .55 ? AMBER : t < .8 ? mix(AMBER, "#e0643c", (t - .55) / .25) : mix("#e0643c", "#5a3a36", (t - .8) / .2) })
  const SOOT = Array.from({ length: 10 }, (_, i) => mix("#7a5244", "#3b5961", Math.min(1, i / 6))) // lit from below, then cold
  const fit = () => { const b = end.getBoundingClientRect(); W = b.width; H = b.height; D = Math.min(devicePixelRatio || 1, 2); canvas.width = W * D; canvas.height = H * D; const tall = W < 1000
    size = tall ? Math.min(.95, W / 460) : 1.2; shore = H - (tall ? 96 : 122); fire = tall ? W * .66 : Math.min(W * .79, W / 2 + 440); const crew = W < 700 ? 3 : 5; if (ferries?.length !== crew) ferries = Array.from({ length: crew }, (_, i) => ({ way: (i + .55) / crew, ...float() })); draw() }
  const roof = x => -158 + Math.abs(x) * .34, rand = (a, b) => a + Math.random() * (b - a), gust = () => .72 + wander(clock * .9, 1) * .5, wind = () => .25 + wander(clock * .3, 2) * .9
  const burn = dt => { const g = gust(), blow = wind()
    for (due[0] += dt * 150 * g; due[0] > 1; due[0]--) { const x = (Math.random() + Math.random() - 1) * 108, tongue = .45 + wander(clock * 1.1 + x * .035, 7) * .95, heat = (1 - Math.abs(x) / 135) * tongue; flames.push({ x, home: x * .62 + Math.sin(x * .09) * 9, y: roof(x) + 6, vx: 0, vy: -rand(26, 50) - heat * 62 * g, age: 0, life: rand(.35, .7) + heat * .95 * g, len: rand(9, 15) + heat * 13, id: Math.random() * 99 }) }
    for (due[1] += dt * 30; due[1] > 1; due[1]--) smoke.push({ x: rand(-44, 44), y: -215 - rand(0, 70) * g, vx: 0, vy: -rand(38, 58), age: 0, life: rand(5, 10), len: rand(8, 20), id: Math.random() * 99 })
    for (due[2] += dt * 5 * g; due[2] > 1; due[2]--) sparks.push({ x: rand(-70, 70), y: -180, vx: rand(-20, 30), vy: -rand(70, 150), age: 0, life: rand(1.4, 3.4), id: Math.random() * 99 })
    for (const f of flames) { const t = f.age / f.life; f.vx += (((f.home - f.x) * 1.7 + (wander(clock * 2.4 + f.y * .018 + f.home * .02, 3) - .5) * 190 * t + blow * 40 * t) - f.vx) * Math.min(1, dt * 6); f.vy -= 60 * dt; f.x += f.vx * dt; f.y += f.vy * dt; f.age += dt } // pulled in at the foot, loose at the tip
    for (const s of smoke) { const t = s.age / s.life; s.vx += ((blow * 34 + (wander(clock * .35 + s.y * .011, 8 + (s.id & 3)) - .5) * 150 * (.35 + t)) - s.vx) * Math.min(1, dt * 1.6); s.vy *= 1 - dt * .05; s.x += s.vx * dt; s.y += s.vy * dt; s.age += dt }
    for (const s of sparks) { s.vx += ((wander(clock * 2 + s.id, 5) - .5) * 260 + blow * 30) * dt; s.vy *= 1 - dt * .55; s.x += s.vx * dt; s.y += s.vy * dt; s.age += dt }
    const alive = p => p.age < p.life; flames = flames.filter(alive); smoke = smoke.filter(alive); sparks = sparks.filter(alive) }
  // Where a ferry is. It starts small behind the steps and grows as it comes towards you.
  const spot = f => { const t = f.way, big = (.6 + t * 1.5) * size; return { x: fire - 60 * size + (-90 - fire + 60 * size) * t + f.x, y: shore + 5 + t * (H - shore) * .5 + f.y, s: big } }
  const sail = dt => { for (const r of rings) r[2] += dt; rings = rings.filter(r => r[2] < 2.6); for (const f of ferries) { f.way += dt / Math.max(42, W / 17); if (f.way > 1) Object.assign(f, float(), { way: 0 }); const p = spot(f); for (const r of rings) reach(r, f, p.x, p.y, p.s, dt); settle(f, dt) } }
  const water = () => { const lamps = ferries.map(spot), g = gust(); let y = shore + 3, s = 1; for (let row = 0; y < H + 6; row++, s *= 1.13, y += 7.5 * s) { const step = 34 * s, drift = clock * s * (hash(row, 5) - .3) * 5, from = Math.floor(-drift / step) - 1
      for (let k = from; k * step + drift < W + step; k++) { const h = hash(k, row), x = (k + .5 + (hash(k, row + 40) - .5) * .4) * step + drift; let lift = 0, light = 0, amber = 0
        for (const r of rings) { const d = Math.hypot(x - r[0], (y - r[1]) * 2.6) - r[2] * 73 * r[3] - 14, e = Math.exp(-d * d / 1400 - r[2] * 1.1) * r[3]; lift += Math.sin(d * .12) * 4 * e; light += Math.max(0, Math.sin(d * .12)) * e * .7 }
        const far = (x - fire) / ((118 + row * 5) * size); amber = Math.exp(-far * far * 1.6) * (1 - row * .035) * g * (.35 + wander(clock * 2.2 + h * 50, row) * .95)
        for (const l of lamps) if (y > l.y) { const a = (x - l.x) / (30 * l.s), b = (y - l.y) / (34 * l.s); light += Math.exp(-a * a * 1.7 - b * b * 1.5) * .95 }
        const hot = amber > .42 || light > .62, len = step * (.16 + h * .26 + Math.min(1, light + Math.max(0, amber)) * .3); dash(x, y + lift, len, 1.3 + s * .55, 0, hot ? AMBER : light > .3 ? PALE : DEEP, hot && light < .62 ? Math.min(1, .45 + amber * .6) : 1) } } }
  const hoops = () => { c.strokeStyle = PALE; c.lineWidth = 1.3; for (const [x, y, age, power] of rings) for (let j = 0; j < 3; j++) { const t = age / 2.6 - j * .16; if (t <= 0) continue; const r = (14 + t * 190) * power; c.globalAlpha = (1 - t) * .6; c.setLineDash([r * .2, r * .11]); c.beginPath(); c.ellipse(x, y, r, r / 2.6, 0, 0, 7); c.stroke() } c.setLineDash([]) }
  const boat = (f, i) => { const { x, y, s } = spot(f), bob = Math.sin(clock * 1.5 + i * 2); c.save(); c.globalAlpha = 1; c.translate(x, y + bob * 1.2 * s - Math.sin(f.hop * Math.PI) * 15 * s); c.rotate(bob * .035 + f.tilt); c.scale(s, s); c.translate(-32, -54); c.lineWidth = 13; c.strokeStyle = INK; for (const p of [...CARGO[i], HULL]) c.stroke(p)
    c.fillStyle = PALE; c.fill(CARGO[i][0], "evenodd"); c.fill(HULL); c.fillStyle = AMBER; c.fill(CARGO[i][1]); c.restore() }
  const draw = () => { c.setTransform(D, 0, 0, D, 0, 0); c.clearRect(0, 0, W, H); c.lineCap = "round"; c.lineJoin = "round"; water(); hoops(); [...ferries.keys()].sort((a, b) => ferries[a].way - ferries[b].way).forEach(i => boat(ferries[i], i))
    c.save(); c.translate(fire, shore); c.scale(size, size)
    for (const s of smoke) { const t = s.age / s.life; dash(s.x, s.y, s.len * (1 + t * .8) * (1 - t * .4), 5 + Math.sin(Math.PI * Math.min(1, t * 1.6)) * 9 * (1 - t), Math.atan2(s.vy, s.vx) + (wander(clock * .4, s.id) - .5) * 2.4, SOOT[Math.min(9, t * 22 | 0)], Math.min(1, t * 7) * (1 - t) ** 1.2 * .62) }
    for (const f of flames) { const t = f.age / f.life; dash(f.x, f.y, f.len * (1 - t) ** .8, 5.6 * (1 - t) + 1, Math.atan2(f.vy, f.vx), HEAT[t * 23 | 0], Math.min(1, t * 9)) }
    for (const s of sparks) { const t = s.age / s.life; dash(s.x, s.y, 4 * (1 - t) + 1, 2.2, Math.atan2(s.vy, s.vx), AMBER, (1 - t) * (.5 + wander(clock * 9, s.id) * .5)) }
    c.globalAlpha = 1; c.fillStyle = INK; c.fillRect(-92, -104, 184, 80); [0, 1, 2, 3].forEach(n => { c.globalAlpha = .45 + wander(clock * 3, n + 10) * .55; c.fillStyle = AMBER; const h = 58 + wander(clock * 4, n + 20) * 18; c.fillRect(-69 + n * 41, -24 - h, 15, h) }); c.globalAlpha = 1; c.fillStyle = "#3a5a61"; c.fill(COLUMNS); c.fillStyle = DEEP; c.fill(WALLS); c.restore() }
  const step = now => { if (!on || !seen || document.hidden) return; requestAnimationFrame(step); if (now - last < 30) return; const dt = Math.min((now - last) / 1000, .1); last = now; clock += dt; burn(dt); sail(dt); draw() }
  const go = () => { hold.dataset.on = on; hold.ariaLabel = hold.title = on ? "Pause the fire" : "Play the fire"; last = performance.now(); requestAnimationFrame(step) }
  for (let i = 0; i < 240; i++) { clock += .04; burn(.04) } // already burning when you arrive
  hold.hidden = false; hold.onclick = () => { on = !on; go() }
  end.addEventListener("pointerdown", e => { if (!on || e.target.closest("a, button")) return; const b = end.getBoundingClientRect(), x = e.clientX - b.left, y = e.clientY - b.top, hit = ferries.find(f => { const p = spot(f); return Math.abs(x - p.x) < 34 * p.s && y - p.y < 8 && p.y - y < 56 * p.s })
    if (hit) { const p = spot(hit); hit.hop ||= 1; shove(hit, p.x - x || .1, 0, 110); rings.push([p.x, p.y, .01, .8]) } else if (y > shore) rings.push([x, y, .01, 1.2]); if (rings.length > 6) rings.shift() }, { passive: true })
  new ResizeObserver(fit).observe(end); new IntersectionObserver(([e]) => { const was = seen; seen = e.isIntersecting; if (seen && !was) go() }).observe(end); document.addEventListener("visibilitychange", () => { if (!document.hidden) go() })
}
