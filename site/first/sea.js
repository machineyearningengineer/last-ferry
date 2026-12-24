// Draws one picture of the sea from plain numbers. It keeps nothing between pictures, so the same numbers always look the same.
const SEA = (() => {
  const INK = "#0b1619", DEEP = "#1b2f34", MID = "#4a6e74", PALE = "#eef2f2", AMBER = "#ffc845", WOOD = "#203539", TAU = Math.PI * 2
  const mix = (a, b, t) => { const n = s => [1, 3, 5].map(i => parseInt(s.slice(i, i + 2), 16)), [x, y] = [n(a), n(b)]; return `rgb(${x.map((v, i) => Math.round(v + (y[i] - v) * t)).join()})` }
  const rnd = (a, b = 0) => { const x = Math.sin(a * 127.1 + b * 311.7) * 43758.5453; return x - Math.floor(x) }
  const ease = (a, b, x) => { const t = Math.max(0, Math.min(1, (x - a) / (b - a))); return t * t * (3 - 2 * t) }
  const poly = (c, colour, points) => { c.fillStyle = colour; c.beginPath(); for (let i = 0; i < points.length; i += 2) c.lineTo(points[i], points[i + 1]); c.fill() }
  const CRATE = [10, 6, 36, 6, 31.5, 34, 10, 34], HULL = [3, 40, 61, 40, 51, 58, 13, 58], LAMP = [42, 6, 54, 6, 54, 34, 37.5, 34], SAIL = [14, -17, 36, 54], EDGE = .6

  /** A cover with a clear edge round it. Safari leaves steps on a tilted picture that goes right to its own edge. */
  const hoist = art => { const k = art.width / SAIL[2], out = Object.assign(document.createElement("canvas"), { width: art.width + 2 * EDGE * k, height: art.height + 2 * EDGE * k }); out.getContext("2d").drawImage(art, EDGE * k, EDGE * k); return out }
  /** Where a boat's cover is on the screen, so it can lift off from there. */
  const sail = b => { const k = b.size / 64; return { x: b.x + (SAIL[0] - 32) * k, y: b.y + (SAIL[1] - 54) * k, w: SAIL[2] * k, h: SAIL[3] * k } }
  /** How the water lifts, tips and pushes a boat. Three waves of different lengths, so it never quite repeats. `way` is how fast it's going, from 0 to 1. */
  const ride = (b, t) => {
    const own = b.own ?? 0, way = b.way ?? 0, a = t * .95 + own * 2.1 + (b.gone ?? 0), big = (.75 + way * .55) * (b.dry ? .25 : 1)
    return { lift: (Math.sin(a) * 1.5 + Math.sin(a * 1.73 + 1.1) * .7 + Math.sin(a * .41 + 2) * .8) * big, tip: (Math.cos(a - .35) * .021 + Math.cos(a * 1.73 + .7) * .011 + Math.sin(a * .37 + own) * .009) * big - way * .05 + (b.tilt ?? 0) }
  }
  /** The parts of a boat, in the logo's own numbers. */
  function parts(c, b, glow) {
    const body = mix(b.night ?? WOOD, b.day ?? PALE, b.body), lit = (top, x0, y0, r) => { if (!glow || b.dry) return top; const g = c.createRadialGradient(46, 24, 4, x0, y0, r); g.addColorStop(0, mix2(b, .62 * b.lamp)); g.addColorStop(.45, body); g.addColorStop(1, shade(b)); return g }
    if (b.art) { if (!b.bare) c.drawImage(b.art, SAIL[0] - EDGE, SAIL[1] - EDGE, SAIL[2] + 2 * EDGE, SAIL[3] + 2 * EDGE) } else { if (b.body > .01 || !b.lampOnly) poly(c, lit(body, 40, 26, 52), CRATE); if (glow) { c.shadowColor = AMBER; c.shadowBlur = glow * b.lamp } poly(c, mix(b.night ?? WOOD, AMBER, b.lamp), LAMP); c.shadowBlur = 0 }
    if (b.body > .01 || !b.lampOnly) poly(c, lit(body, 40, 34, 56), HULL)
  }
  const tone = (a, b, t) => { const m = mix(a, b, t).match(/\d+/g); return "#" + m.map(v => (+v).toString(16).padStart(2, "0")).join("") }
  const mix2 = (b, t) => mix(tone(b.night ?? WOOD, b.day ?? PALE, b.body), "#ffe2a0", t), shade = b => mix(tone(b.night ?? WOOD, b.day ?? PALE, b.body), "#33535a", .34)
  /** The logo as a boat. With a picture it carries that instead of its cargo. x and y are where it meets the water, which covers the bottom of the hull. */
  function boat(c, b, t) {
    const k = b.size / 64, { lift, tip } = ride(b, t), hop = (b.hop ?? 0) * 22 * k; c.save(); c.globalAlpha = b.alpha ?? 1
    if (hop < 3 * k && !b.dry) { c.beginPath(); c.moveTo(b.x - 70 * k, b.y - 130 * k); c.lineTo(b.x + 70 * k, b.y - 130 * k); for (let x = 70; x >= -70; x -= 5) c.lineTo(b.x + x * k, b.y + (1.8 + Math.sin(x * .31 + t * 1.9 + (b.own ?? 0)) * .42 + Math.sin(x * .13 - t * 1.2) * .38) * k); c.closePath(); c.clip() }
    c.translate(b.x, b.y + lift * k - hop); c.rotate(tip); c.scale(k * (b.turn ?? 1), k); c.translate(-32, -54); parts(c, b, 26 * k); c.restore()
  }
  /** The same boat upside down in the water, broken into strips that drift apart as they come towards you. */
  function mirror(c, b, t, much = .3) {
    const k = b.size / 64, { lift, tip } = ride(b, t); if (b.size < 12 || (b.alpha ?? 1) < .05) return; const n = b.size > 60 ? 30 : 9, deep = 62 * k
    for (let i = 0; i < n; i++) {
      const u = i / n, y = b.y + (u ** 1.25) * deep + 1.5 * k, next = b.y + (((i + 1) / n) ** 1.25) * deep + 1.5 * k, a = much * (b.alpha ?? 1) * (1 - u) ** 1.5 * (.75 + .25 * Math.sin(t * 2.1 + i * 1.9)); if (a < .012) continue
      const push = (Math.sin(t * 1.6 - i * .55 + (b.own ?? 0)) * .55 + Math.sin(t * 2.7 - i * 1.31) * .25 + (rnd(i, b.own ?? 0) - .5) * .9) * (1.2 + u * 11) * k
      c.save(); c.globalAlpha = a; c.beginPath(); c.rect(b.x - 80 * k, y, 160 * k, (next - y) * (.62 - u * .3)); c.clip(); c.translate(b.x + push, b.y - lift * k * .6 + 2 * k); c.rotate(-tip); c.scale(k * (b.turn ?? 1), -k * .86); c.translate(-32, -56); parts(c, b, 0); c.restore()
    }
  }
  /** The sea is grains of light in rows that spread out as they come closer. How bright a place is decides how many grains show there, like the dots in a printed picture. Swell runs through the rows, and a boat under way leaves a wake. */
  function water(c, s) {
    const a = 80, q = 36, rows = q * Math.log(1 + (s.H - s.horizon) / a), part = s.trip % 1, base = Math.floor(s.trip), far = Math.hypot(s.W, s.H) * s.spread, e = s.quiet, soft = ease(.5, 1, s.spread) // how much of the sea can be seen, and not only what the lamp touches
    const lamps = [[lampOf(s.ours).x, s.ours.y, s.ours.size, s.warm * 1.1], ...s.crew.filter(b => !b.bare).map(b => [b.x + b.size * .1, b.y, b.size, (b.alpha ?? 1) * .5])]
    // Where the wake is, for every few pixels across.
    const COL = 6, trail = []; if (s.wake) for (let i = 1; i < s.wake.length; i++) { const n = s.wake[i - 1], o = s.wake[i]; if (n.x - o.x < .01) continue; for (let x = Math.ceil(o.x / COL); x * COL <= n.x; x++) if (x >= 0) { const f = (n.x - x * COL) / (n.x - o.x); trail[x] = { y: n.y + (o.y - n.y) * f, size: n.size + (o.size - n.size) * f, age: n.age + (o.age - n.age) * f, way: n.way + (o.way - n.way) * f } } }
    for (let n = 0; n < rows + 1; n++) {
      const z = a * (Math.exp((n + part) / q) - 1), y = s.horizon + z; if (y > s.H + 4) break
      const id = n - base, gap = (z + a) / q, w = gap * 2.7, drift = (rnd(id, 4) + s.t * .012 * (rnd(id, 5) - .3)) * 8, lines = Array.from({ length: 20 }, () => []), mist = ease(-2 - 4 * soft, 26 - 19 * soft, z), long = .006 * 40 / (gap + 1.5)
      // Each lamp lays a narrow path of light that widens towards you.
      const paths = []; for (const [x, top, size, power] of lamps) { const v = (y - top) / size; if (v > -.35) paths.push([x + Math.sin(s.t * .9 + id * .55) * gap * .5, size * (.2 + .17 * Math.max(v, 0)), power * Math.exp(-v * v * .34) * ease(-.35, .05, v)]) }
      for (let k = Math.floor(-s.ours.x / w - drift) - 1; ; k++) {
        const x = s.ours.x + (k + .5 + drift) * w; if (x - w > s.W) break
        const away = Math.hypot(x - s.ours.x, (y - s.ours.y) * 1.7) / far, near = soft + (1 - soft) * Math.exp(-away * away * 4.2); if (near * mist < .03) continue
        const swell = Math.sin(x * long + id * .32 - s.t * .8) + .55 * Math.sin(x * long * 2.3 - id * .5 + s.t * 1.15)
        let l = Math.max(0, swell - .7) * .09 * near; for (const [px, wide, power] of paths) { const u = (x - px) / wide; if (u * u < 16) l += power * (.8 * Math.exp(-u * u) + .24 * Math.exp(-u * u * .22)) }
        const h = rnd(k, id); let foam = 0; const at = trail[Math.round(x / COL)]; if (at) { const d = Math.abs(y - at.y) / at.size * 3.4, arm = .1 + at.age * .3; foam = 1.5 * at.way * Math.exp(-at.age * .5) * (.85 * Math.exp(-(((d - arm) / (.09 + at.age * .05)) ** 2)) + .5 * Math.exp(-((d / arm) ** 2) * 2) * (h > .35)) }
        const clear = e ? ease(4, 70, Math.hypot(Math.max(e.left - x, x - e.right, 0), Math.max(e.top - y, y - e.bottom, 0))) : 1, show = ease(0, .3, (.3 + l * .75 + foam * .9 + swell * .05 + s.rush * .1) * clear - h * .92 - Math.sin(s.t * 1.3 + h * 40) * .05); if (show < .04) continue
        const half = w * (.44 * show + .22 * s.rush), warm = l + (rnd(k, id + .5) - .5) * .34 * Math.min(1, l * 4), hue = foam > .12 && foam > l * .7 ? 2 : warm < .07 ? 0 : warm < .24 ? 1 : warm < .46 ? 2 : 3, clarity = Math.min(4, Math.floor(near * mist * 5))
        lines[hue * 5 + clarity].push(x - half, x + half, y + swell * gap * .24)
      }
      c.lineWidth = Math.max(gap * .17, .9); c.lineCap = "round"; const was = c.globalAlpha
      lines.forEach((xs, i) => { if (!xs.length) return; c.globalAlpha = was * (i % 5 + .6) / 4.6; c.strokeStyle = [DEEP, MID, PALE, AMBER][Math.floor(i / 5)]; c.beginPath(); for (let j = 0; j < xs.length; j += 3) { c.moveTo(xs[j], xs[j + 2]); c.lineTo(xs[j + 1], xs[j + 2]) } c.stroke() }); c.globalAlpha = was
    }
  }
  /** Fog, curling round the lamp and lit by it. It's thickest where the sea meets the sky, and thins out behind the words. Far boats sit in it and near ones stand in front. */
  function haze(c, s, lamp) {
    const { W, H, horizon, quiet: e } = s, low = (H - horizon) * .5, band = c.createLinearGradient(0, horizon - low, 0, horizon + low); band.addColorStop(0, "rgba(74,110,116,0)"); band.addColorStop(.5, `rgba(74,110,116,${.2 * s.spread})`); band.addColorStop(1, "rgba(74,110,116,0)"); c.fillStyle = band; c.fillRect(0, horizon - low, W, low * 2)
    const fog = FOG.round(s.t, W, H, lamp, m => {
      const down = m.createLinearGradient(0, 0, 0, H); down.addColorStop(0, "#ccc"); down.addColorStop(horizon / H, "#fff"); down.addColorStop(1, "#333"); m.fillStyle = down; m.fillRect(0, 0, W, H)
      const R = s.ours.size * (2.6 + s.rush * 3), warm = m.createRadialGradient(lamp.x, lamp.y, 0, lamp.x, lamp.y, R); warm.addColorStop(0, `rgba(255,190,80,${s.warm})`); warm.addColorStop(1, "rgba(255,190,80,0)"); m.fillStyle = warm; m.fillRect(0, 0, W, H)
      if (e) { const x = (e.left + e.right) / 2, y = (e.top + e.bottom) / 2, wide = (e.right - e.left) * .8, tall = (e.bottom - e.top) * .8; m.translate(x, y); m.scale(wide, tall); const dim = m.createRadialGradient(0, 0, .4, 0, 0, 1); dim.addColorStop(0, "rgba(0,0,0,.6)"); dim.addColorStop(1, "rgba(0,0,0,0)"); m.fillStyle = dim; m.fillRect(-1, -1, 2, 2) }
    })
    if (fog) { c.save(); c.globalAlpha = s.spread; c.globalCompositeOperation = "screen"; c.imageSmoothingQuality = "high"; c.drawImage(fog, 0, 0, W, H); c.restore() }
  }
  /** The lamp's own light, in the air and lying on the water. It swells as you set off. */
  function shine(c, s, lamp) {
    const z = s.ours.size, live = s.warm * (1 + Math.sin(s.t * 7.3) * .018 + Math.sin(s.t * 3.1) * .025)
    const pool = (x, y, wide, tall, much, hard) => { c.save(); c.globalCompositeOperation = "screen"; c.translate(x, y); c.scale(wide, tall); const g = c.createRadialGradient(0, 0, 0, 0, 0, 1); for (let i = 0; i <= 12; i++) { const r = i / 12; g.addColorStop(r, `rgba(255,${Math.round(178 - r * 50)},${Math.round(64 - r * 34)},${much * (1 - r * r) ** 2 / (1 + r * r * hard)})`) } c.fillStyle = g; c.fillRect(-1, -1, 2, 2); c.restore() }
    const R = z * (3.6 + s.rush * 1.6); pool(lamp.x, lamp.y, R, R, .3 * live, 14); pool(lamp.x, lamp.y, z * 1.1, z * 1.1, .26 * live, 5); pool(lamp.x, s.ours.y + z * .7, z * 1.5, z * 1.1, .1 * live, 3)
  }
  /** Fine grain, so soft light doesn't show steps. */
  let grain
  function film(c, s) { if (!grain) { const n = 160, tile = Object.assign(document.createElement("canvas"), { width: n, height: n }), g = tile.getContext("2d"), d = g.createImageData(n, n); for (let i = 0; i < n * n; i++) { const v = rnd(i, 11); d.data.set([v > .5 ? 255 : 0, v > .5 ? 255 : 0, v > .5 ? 255 : 0, Math.abs(v - .5) * 19], i * 4) } g.putImageData(d, 0, 0); grain = c.createPattern(tile, "repeat") }
    const n = Math.floor(s.t * 12), x = Math.floor(rnd(n, 1) * 160), y = Math.floor(rnd(n, 2) * 160); c.save(); c.globalAlpha = s.spread; c.setTransform(1, 0, 0, 1, -x, -y); c.fillStyle = grain; c.fillRect(0, 0, s.W * s.D + 160, s.H * s.D + 160); c.restore() }
  function air(c, s) {
    for (const [fx, fy, r, rgb, sway] of [[.2, .1, .75, "33,87,95", .11], [.8, .3, .8, "74,80,120", .08], [.5, .65, .6, "33,87,95", .13]]) { const x = s.W * (fx + Math.sin(s.t * sway + r * 9) * .12), y = s.horizon * fy, R = Math.max(s.W, s.H) * r, g = c.createRadialGradient(x, y, 0, x, y, R); g.addColorStop(0, `rgba(${rgb},${.2 * s.spread})`); g.addColorStop(1, `rgba(${rgb},0)`); c.fillStyle = g; c.fillRect(0, 0, s.W, s.H) }
    c.fillStyle = MID; for (let i = 0; i < 46; i++) { const x = rnd(i, 1) * s.W, y = rnd(i, 2) * (s.horizon - 40), e = s.quiet; if (rnd(i, 3) > s.spread || e && x > e.left - 20 && x < e.right + 20 && y > e.top - 20 && y < e.bottom + 20) continue; c.beginPath(); c.arc(x, y, .7 + rnd(i, 4) * .9, 0, TAU); c.fill() }
  }
  /** Streams of light, rushing out of the lamp as you set off. */
  function streams(c, s, lamp) {
    if (s.rush <= 0) return; const far = Math.hypot(s.W, s.H); c.lineCap = "round"
    for (let i = 0; i < 170; i++) { const h = rnd(i, 7), way = i / 170 * TAU + h * .04, at = (rnd(i, 8) + s.flow * (.45 + h * .5)) % 1, d = 26 * Math.exp(at * Math.log(far / 26)), long = d * .5 * s.rush, e = s.quiet, x = lamp.x + Math.cos(way) * d, y = lamp.y + Math.sin(way) * d; if (e && x > e.left - 30 && x < e.right + 30 && y > e.top - 30 && y < e.bottom + 30) continue
      c.globalAlpha = s.rush * .8 * ease(24, 170, d) * ease(1, .8, at) * (.3 + .7 * ease(s.horizon + 90, s.horizon - 40, y)); c.strokeStyle = h < .3 ? AMBER : h < .62 ? PALE : MID; c.lineWidth = .7 + d * .0028; c.beginPath(); c.moveTo(x, y); c.lineTo(x + Math.cos(way) * long, y + Math.sin(way) * long); c.stroke() } c.globalAlpha = 1
  }
  /** Other people's ferries, far away. While you share, light goes back and forth. */
  function neighbours(c, s) {
    s.others.forEach((o, i) => { if (o.there <= .01) return; const b = { x: o.x, y: s.horizon + 5, size: o.size, body: .25 + o.lit * .6, lamp: o.lit, alpha: o.there, own: i * 1.7 }; boat(c, b, s.t)
      if (o.lit > .02) { const lamp = lampOf(s.ours), top = Math.min(lamp.y, b.y) - 40 - Math.abs(b.x - lamp.x) * .18; c.save(); c.globalAlpha = o.lit * o.there * .9; c.strokeStyle = AMBER; c.lineWidth = 2.2; c.lineCap = "round"; c.setLineDash([7, 34]); c.lineDashOffset = s.t * (i % 3 ? -46 : 46); c.beginPath(); c.moveTo(lamp.x, lamp.y); c.quadraticCurveTo((lamp.x + b.x) / 2, top, b.x + b.size * .22, b.y - b.size * .5); c.stroke(); c.restore() } })
  }
  const lampOf = b => ({ x: b.x + 15 / 64 * b.size, y: b.y - 34 / 64 * b.size })
  /** The whole picture. `dawn` hides the sea behind the shelf's own colour, and the covers fly over it. */
  function draw(c, s) {
    c.setTransform(s.D, 0, 0, s.D, 0, 0); c.clearRect(0, 0, s.W, s.H)
    if (s.dawn < 1) {
      c.fillStyle = mix("#060d0f", INK, s.spread); c.fillRect(0, 0, s.W, s.H)
      if (s.spread > 0) { air(c, s); water(c, s) }
      const lamp = lampOf(s.ours); for (const b of [...s.crew.map(b => ({ ...b, body: .92, lamp: 1 })), { ...s.ours, body: s.body, lamp: s.warm }]) mirror(c, b, s.t, .3 * s.spread); neighbours(c, s); if (s.spread > 0) haze(c, s, lamp); shine(c, s, lamp); streams(c, s, lamp); if (s.spread > 0) film(c, s)
      if (s.dawn > 0) { c.globalAlpha = s.dawn; c.fillStyle = s.shelf; c.fillRect(0, 0, s.W, s.H); c.globalAlpha = 1 }
    }
    const fade = 1 - s.dawn; [...s.crew.map(b => ({ ...b, body: .92, lamp: 1, alpha: (b.alpha ?? 1) * fade })), { ...s.ours, dry: !s.spread, body: s.body, lamp: s.warm, alpha: s.ours.keep ? 1 : fade }].sort((a, b) => a.y - b.y).forEach(b => b.alpha > .01 && boat(c, b, s.t))
    for (const f of s.flying) { c.save(); c.beginPath(); c.roundRect(f.x, f.y, f.w, f.h, 6 * f.w / 180 + 1); c.clip(); c.drawImage(f.art, f.x, f.y, f.w, f.h); c.restore() }
  }
  return { draw, sail, hoist }
})()
