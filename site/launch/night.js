// The night at the top of the page. One WebGL shader, no library. The sea, the beam and the fog are all made of dashes.
// You steer the beacon. Four ferries are lost. Hold the light on one and it stays lit, even when you come back tomorrow.
// The light also sweeps by itself, but then they only glimmer. Finding them is up to you.
{
  const top = document.querySelector("#night"), canvas = top.querySelector("canvas"), note = top.querySelector("#found"), hold = top.querySelector("#hold"), words = top.querySelector(".words")
  const still = matchMedia("(prefers-reduced-motion:reduce)"), gl = canvas.getContext("webgl2", { antialias: false, alpha: false, powerPreference: "low-power" })
  const NAMES = ["Last Ferry", "Paperback", "B-Side", "Matinée", "Long Letter"]
  // One night lasts a week. A new night opens with the streams of light, and the ferries are lost again. Add ?streams to the address to see it now.
  let night; try { night = JSON.parse(localStorage.getItem("ferry-night")) } catch {}
  const fresh = !night || !(Date.now() - night.at < 6048e5) || !Array.isArray(night.found) || /[?&]streams/.test(location.search); if (fresh) night = { at: Date.now(), found: [0] }
  const keep = () => { try { localStorage.setItem("ferry-night", JSON.stringify(night)) } catch {} }; keep(); if (fresh) document.documentElement.dataset.first = "yes"
  // Where each ferry is: across, down from the horizon to the bottom, and size. The first is always lit.
  const WIDE = [[.6, .3, 1.5], [.1, .22, .8], [.36, .1, .5], [.24, .62, 1.9], [.9, .62, 1.7]], TALL = [[.52, .3, 1.15], [.13, .2, .7], [.33, .08, .45], [.22, .66, 1.4], [.83, .62, 1.3]]
  const code = `#version 300 es
precision highp float; uniform vec2 R, L, A; uniform float T, H, D, U, F; uniform sampler2D M; uniform vec2 J; uniform vec4 P[6], B[5], W; uniform vec2 K[5]; out vec4 o;
const vec3 INK = vec3(.043, .086, .098), DEEP = vec3(.105, .184, .204), MID = vec3(.29, .43, .455), PALE = vec3(.933, .949, .949), AMBER = vec3(1., .784, .271), WOOD = vec3(.125, .208, .231);
float room = 1.; // clear space round every ferry, so no line runs through or against one
float rnd(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
vec3 mist(vec2 p) { vec2 m = texture(M, vec2(p.x / R.x, 1. - p.y / R.y)).rg; float l = m.r * F; return mix(vec3(.13, .34, .37), vec3(.33, .36, .52), m.g) * l * l * 1.5; }
float side(vec2 p, vec2 a, vec2 b) { vec2 e = b - a; return ((p.x - a.x) * e.y - (p.y - a.y) * e.x) / length(e); }
float quad(vec2 p, vec2 a, vec2 b, vec2 c, vec2 d) { return max(max(side(p, a, b), side(p, b, c)), max(side(p, c, d), side(p, d, a))); } // below 0 is inside
float ink(float d) { return clamp(.5 - d * D, 0., 1.); }
float beam(vec2 p) { vec2 v = p - L; float d = length(v); return smoothstep(.965, .996, dot(v / max(d, 1.), A)) * exp(-d / (R.x * 1.1 + 300.)) * smoothstep(6., 40., d); }
float glow(vec2 p) { float l = 0.; for (int i = 0; i < 5; i++) { vec2 v = (p - B[i].xy) / (U * B[i].z); v.x *= .75; if (v.y > -.1) l += B[i].w * .95 * exp(-dot(v * vec2(2.1, .75), v * vec2(2.1, .75))); } return l; }
// Rings on the water. xy is where, z is how old, w is how strong. x lifts the water, y catches the light.
vec2 rings(vec2 p) { vec2 a = vec2(0.); for (int i = 0; i < 6; i++) { if (P[i].z <= 0.) continue; float d = length((p - P[i].xy) * vec2(1., 2.6)) - P[i].z * 150., e = exp(-d * d / 1400. - P[i].z * 1.1) * P[i].w * smoothstep(0., .15, P[i].z), k = sin(d * .12); a += vec2(k * 5., max(k, 0.)) * e; } return a; }
// The rings themselves: three thin ones, each a little behind the last, drawn in dashes.
void hoops(inout vec3 c, vec2 p) { for (int i = 0; i < 6; i++) { if (P[i].z <= 0.) continue; vec2 v = p - P[i].xy, q = v * vec2(1., 2.6); float d = max(length(q), 1.), g = length(q * vec2(1., 2.6)) / d, a = atan(q.y, q.x) / 6.28318; for (float j = 0.; j < 3.; j++) { float t = P[i].z / 2.6 - j * .16; if (t <= 0. || t >= 1.) continue; float R = (14. + t * 190.) * P[i].w, n = 14. + j * 4.; if (abs(fract(a * n + j * .3) - .5) > .33) continue; c = mix(c, PALE, ink(abs(d - R) / g - .7) * (1. - t) * .75 * room); } } }
// Streams of light rushing out of the beacon. They're the same dashes, stretched by speed. J.x is how fast, J.y is how far.
void stream(inout vec3 c, vec2 p) {
  vec2 v = p - L, e = max(max(W.xy - p, p - W.zw), 0.); float d = length(v), turn = atan(v.y, v.x) / 6.28318 + .5;
  for (float j = 0.; j < 2.; j++) {
    float n = 70. + j * 50., a = turn * n, k = floor(a), h = rnd(vec2(k, j + 3.)), u = log(max(d, 1.)) * 1.5 - J.y * (.7 + h * .8) + h * 9., q = floor(u), g = rnd(vec2(k, q + j * 31.)); if (g > .2 + J.x * .5) continue;
    float wide = d * 6.28318 / n, thick = min(.5 + d * .0022, wide * .3), across = abs(fract(a) - .5) * wide, along = (abs(fract(u) - .5) - .46 * J.x) * d / 1.5;
    c = mix(c, g < .16 ? AMBER : g < .4 ? PALE : MID, ink(length(max(vec2(along, across - thick * .4), 0.)) - thick * .6) * smoothstep(0., .25, J.x) * smoothstep(14., 90., d) * smoothstep(0., 90., length(e)) * smoothstep(70., 170., p.y) * room);
  }
}
vec3 tone(float l) { return l < .1 ? DEEP : l < .3 ? MID : l < .62 ? PALE : AMBER; }
// A point in one ferry's own space, 64 wide. It bobs, and hops as it lights up.
vec2 aboard(int i, vec2 p) { float s = U * B[i].z / 58., t = T * .8 + float(i) * 2., r = sin(t * .7) * .035 + K[i].x; vec2 v = p - B[i].xy; v.y += sin(t) * 1.3 * s + K[i].y * 15. * s; return mat2(cos(r), sin(r), -sin(r), cos(r)) * v / s + vec2(32., 54.); }
float hull(vec2 v) { return quad(v, vec2(13, 58), vec2(3, 40), vec2(61, 40), vec2(51, 58)); }
float box(vec2 v, float l, float t, float r, float b) { return max(max(l - v.x, v.x - r), max(t - v.y, v.y - b)); }
// Every ferry has its own cargo. x is the pale part, y is the amber part.
vec2 cargo(int i, vec2 v) {
  if (i == 1) return vec2(min(min(box(v, 9., 9., 17., 34.), box(v, 19., 15., 25., 34.)), quad(v, vec2(43, 34), vec2(49.5, 10), vec2(56.5, 12), vec2(50, 34))), box(v, 27., 5., 38., 34.)); // books
  if (i == 2) { float d = length(v - vec2(23., 19.)); return vec2(max(d - 15., 6.5 - d), min(d - 3.5, box(v, 42., 14., 54., 34.))); } // a record
  if (i == 3) return vec2(max(box(v, 7., 8., 40., 34.), -quad(v, vec2(18.5, 28.5), vec2(18.5, 13.5), vec2(31, 20.5), vec2(31, 21.5))), quad(v, vec2(43.5, 34), vec2(43.5, 20), vec2(55, 13), vec2(55, 34))); // a film
  if (i == 4) return vec2(max(box(v, 7., 10., 43., 34.), 1.4 - abs(v.y - 25. + abs(v.x - 25.) * .75)), min(box(v, 48., 2., 50.5, 34.), quad(v, vec2(50, 13), vec2(50, 2), vec2(61, 5), vec2(61, 10)))); // a letter
  return vec2(quad(v, vec2(10, 34), vec2(10, 6), vec2(36, 6), vec2(31.5, 34)), quad(v, vec2(37.5, 34), vec2(42, 6), vec2(54, 6), vec2(54, 34))); // the logo
}
void dash(inout vec3 c, vec2 p, vec2 mid, float len, float thick, vec3 k) { vec2 q = abs(p - mid) - vec2(max(len - thick, 0.), 0.); c = mix(c, k, ink(length(max(q, 0.)) - thick) * room); }
void main() {
  vec2 p = vec2(gl_FragCoord.x, R.y * D - gl_FragCoord.y) / D; vec3 c = INK;
  for (int i = 0; i < 5; i++) { float s = U * B[i].z / 58.; vec2 v = p - B[i].xy; if (abs(v.x) > 48. * s || v.y > 20. * s || v.y < -86. * s) continue; v = aboard(i, p); vec2 g = cargo(i, v); room = min(room, 1. - ink((min(hull(v), min(g.x, g.y)) - 7.) * s)); }
  if (F > 0.) { vec2 q = p.y < H ? p : vec2(p.x + (rnd(vec2(floor((p.y - H) / 5.), 7.)) - .5) * 14., H - (p.y - H) * 1.5); float keep = mix(.45, 1., smoothstep(0., 160., length(max(max(W.xy - p, p - W.zw), 0.)))); c += mist(q) * keep * (p.y < H ? 1. : .55); if (p.y < H) c += vec3(.5, .4, .17) * beam(p) * keep * (.35 + .9 * texture(M, vec2(p.x / R.x, 1. - p.y / R.y)).r) * F; }
  if (p.y < H) { // the air. Nothing but a few stars, until the beam crosses it
    vec2 g = floor(p / 74.), s = (g + .15 + .7 * vec2(rnd(g), rnd(g + 9.))) * 74.; float r = rnd(g + 3.); if (r > .45 && s.y < H - 30.) c = mix(c, MID, ink(length(p - s) - .5 - r * .7));
    float n = floor(p.y / 13.), w = 62., x = p.x + rnd(vec2(n, 1.)) * 900. + T * (4. + 8. * rnd(vec2(n, 2.))), k = floor(x / w); vec2 m = vec2((k + .5) * w - (x - p.x), (n + .5) * 13.);
    float l = beam(m); vec2 e = max(max(W.xy - m, m - W.zw), 0.); l *= mix(.0, 1., smoothstep(0., 70., length(e))); if (l > .07) dash(c, p, m, w * (.08 + .34 * min(l * 1.5, 1.) * (.6 + .4 * rnd(vec2(k, n)))), 1.1, l > .5 ? AMBER : l > .2 ? PALE * .8 : MID);
  } else { // the sea. Rows spread out as they come closer, and each dash is one flat colour
    float a = 90., q = 17., y = p.y - H; y += rings(p).x; y += sin(p.x * .011 + T * .5 + y * .03) * (y + a) / q * .22; float row = q * log(1. + max(y, 0.) / a), n = floor(row), z = a * (exp((n + .5) / q) - 1.), s = (z + a) / q;
    float w = s * 6.5, x = p.x + rnd(vec2(n, 4.)) * 900. + T * s * (rnd(vec2(n, 5.)) - .3), k = floor(x / w), h = rnd(vec2(k, n)); vec2 m = vec2((k + .5) * w - (x - p.x), z), at = vec2(m.x, z + H);
    float l = beam(at) * 1.25 + glow(at); l *= .75 + .5 * h; l += rings(at).y * .7; dash(c, vec2(p.x, y), m, w * (.07 + .13 * h + .27 * min(l, 1.) + .3 * J.x), max(s * (.075 + .05 * min(l, 1.)), .6), tone(l)); hoops(c, p);
  }
  if (J.x > 0.) stream(c, p);
  { vec2 q = (p - vec2(L.x, H)) / U; // the beacon
    c = mix(c, WOOD, ink(quad(q, vec2(-1.5, .02), vec2(-.75, -.28), vec2(.75, -.28), vec2(1.6, .02)) * U)); c = mix(c, WOOD * 1.25, ink(quad(q, vec2(-.38, -.25), vec2(-.24, -2.), vec2(.24, -2.), vec2(.38, -.25)) * U));
    c = mix(c, PALE * .62, ink(quad(q, vec2(-.335, -.8), vec2(-.295, -1.3), vec2(.295, -1.3), vec2(.335, -.8)) * U)); c = mix(c, WOOD, ink(quad(q, vec2(-.36, -2.), vec2(-.36, -2.1), vec2(.36, -2.1), vec2(.36, -2.)) * U));
    c = mix(c, AMBER, ink(quad(q, vec2(-.2, -2.1), vec2(-.2, -2.48), vec2(.2, -2.48), vec2(.2, -2.1)) * U)); c = mix(c, WOOD * 1.25, ink(quad(q, vec2(-.32, -2.48), vec2(-.05, -2.78), vec2(.05, -2.78), vec2(.32, -2.48)) * U)); }
  for (int i = 0; i < 5; i++) { float s = U * B[i].z / 58.; vec2 v = p - B[i].xy; if (abs(v.x) > 40. * s || v.y > 12. * s || v.y < -78. * s) continue; // each ferry is the logo
    v = aboard(i, p); vec3 body = mix(WOOD * .92, PALE, B[i].w), lamp = mix(WOOD * 1.2, AMBER, B[i].w);
    vec2 g = cargo(i, v); c = mix(c, body, ink(g.x * s)); c = mix(c, lamp, ink(g.y * s)); c = mix(c, body, ink(hull(v) * s)); }
  if (F > 0.) c += (rnd(floor(gl_FragCoord.xy) + floor(T * 12.) * 3.7) - .5) * .035 * F; // film grain
  o = vec4(c, 1.);
}`
  // The fog. Adapted from a field made on openshaders.com, in our colours. It's soft, so a small picture stretched up looks the same and costs far less.
  const fog = `#version 300 es
precision highp float; uniform vec2 S; uniform float T; out vec4 o;
void main() {
  vec2 pos = -(gl_FragCoord.xy - .5 * S) / S.y; float t = T * .3 + 59.417, b = (-sin(T * .5) + sin(T * .33 + 1.)) * .25 + .5, a = -2.473, h = 2.1434;
  vec2 u = mat2(cos(a), sin(a), -sin(a), cos(a)) * (pos - vec2(-0.50878, -0.44907)) * (0.99229 - b * 0.10571); mat2 fold = mat2(cos(h), sin(h), -0.9712, cos(h)); float l = 0., k = 0.;
  for (float i = 1.; i <= 78.; i++) {
    u.x -= sin(u.y * 0.49568 + t + i * .007) * 0.1142; u.y -= sin(u.x * 2.418 - t + i * .02) * 0.027536; u = fold * u * 0.95715;
    vec2 q = u - vec2(0.38422 + b * .1, -0.022352), s = q * vec2(2.5237, 0.20888), e = vec2((q.x - -0.12702) * 2.5237, s.y); float r = length(u);
    float g = 0.0022977 * (1. / (dot(s, s) + 0.0021389) + 0.68117 / (dot(e, e) + 0.0021389)) * (.25 + b * .4) * exp2(-r * 0.31006); l += g; k += g * (sin(i * 0.17998 + t * 1.2 + r * 1.8334) * .5 + .5);
  }
  o = vec4(l / (l + 2.6), k / max(l, .001), 0, 1);
}`
  const build = code => { const g = gl.createProgram(); for (const [t, s] of [[gl.VERTEX_SHADER, "#version 300 es\nvoid main(){gl_Position=vec4(vec2(gl_VertexID%2,gl_VertexID/2)*4.-1.,0,1);}"], [gl.FRAGMENT_SHADER, code]]) { const x = gl.createShader(t); gl.shaderSource(x, s); gl.compileShader(x); if (!gl.getShaderParameter(x, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(x)); gl.attachShader(g, x) } gl.linkProgram(g); gl.useProgram(g); const seen = {}; return Object.assign(n => seen[n] ??= gl.getUniformLocation(g, n), { on: () => gl.useProgram(g) }) }
  // The small picture the fog is drawn into.
  const pool = () => { const t = gl.createTexture(), f = gl.createFramebuffer(); gl.bindTexture(gl.TEXTURE_2D, t); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 256, 160, 0, gl.RGBA, gl.UNSIGNED_BYTE, null); for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v); gl.bindFramebuffer(gl.FRAMEBUFFER, f); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t, 0); gl.bindFramebuffer(gl.FRAMEBUFFER, null); return f }
  if (gl) try {
    let at = build(code), soft = build(fog), small, tex, rings = [], rush = fresh && !still.matches ? 1 : 0, trip = 0, hint = 4, home, W, H, D, horizon, unit, lamp, boats, seen = false, paused = still.matches, clock = 0, last = 0, angle = 2.6, hand = null, handAt = -1e9; const found = new Set([0, ...night.found]), lit = [0, 1, 2, 3, 4].map(i => +found.has(i)), held = [0, 0, 0, 0, 0]
    const afloat = lit.map(() => ({ x: 0, y: 0, vx: 0, vy: 0, tilt: 0, tv: 0, hop: 0 })) // how far each has drifted, how fast, and how much it's rocking
    const place = () => { boats = home.map(([x, y, s], i) => [x + afloat[i].x, y + afloat[i].y, s]) }
    const size = () => { const b = top.getBoundingClientRect(), t = words.getBoundingClientRect(); W = b.width; H = b.height; D = Math.min(devicePixelRatio || 1, W * H > 9e5 ? 1.5 : 2); canvas.width = W * D; canvas.height = H * D; at.on()
      const tall = W < 700; horizon = Math.max(t.bottom - b.top + (tall ? 142 : 40), H * .62); unit = tall ? 44 : Math.min(66, W / 20); lamp = [W * (tall ? .84 : .83), horizon - unit * 2.28]; home = (tall ? TALL : WIDE).map(([x, y, s]) => [x * W, horizon + y * (H - horizon) + 8, s]); place()
      gl.uniform2f(at("R"), W, H); gl.uniform1f(at("H"), horizon); gl.uniform1f(at("D"), D); gl.uniform1f(at("U"), unit); gl.uniform2f(at("L"), ...lamp); gl.uniform4f(at("W"), t.left - b.left - 10, t.top - b.top - 10, t.right - b.left, t.bottom - b.top + 6); draw() }
    const draw = () => { const a = [Math.cos(angle), Math.sin(angle)]; small ??= pool(); { soft.on(); gl.bindFramebuffer(gl.FRAMEBUFFER, small); gl.viewport(0, 0, 256, 160); gl.uniform2f(soft("S"), 256, 160); gl.uniform1f(soft("T"), clock); gl.drawArrays(gl.TRIANGLES, 0, 3); gl.bindFramebuffer(gl.FRAMEBUFFER, null) } at.on(); gl.viewport(0, 0, canvas.width, canvas.height); gl.uniform1f(at("F"), 1); gl.uniform4fv(at("P"), Array.from({ length: 6 }, (_, i) => rings[i] ?? [0, 0, 0, 0]).flat()); gl.uniform2f(at("J"), rush * rush * (3 - 2 * rush), trip); gl.uniform1f(at("T"), clock); gl.uniform2f(at("A"), ...a); gl.uniform4fv(at("B"), boats.flatMap(([x, y, s], i) => [x, y, s, lit[i]])); gl.uniform2fv(at("K"), afloat.flatMap(a => [a.tilt, Math.sin(a.hop * Math.PI)])); gl.drawArrays(gl.TRIANGLES, 0, 3) }
    const tell = i => { const n = 5 - found.size, left = ["", "One ferry is", "Two ferries are", "Three ferries are", "Four ferries are"][n]; note.textContent = !n ? "All five found. Nobody’s lost." : i ? `You found the ${NAMES[i]}. ${n} to go.` : `Move the light. ${left} lost.` }
    // Push a ferry. It slides, rocks and comes back.
    const push = (i, dx, dy, power) => { const a = afloat[i], d = Math.hypot(dx, dy) || 1; a.vx += dx / d * power; a.vy += dy / d * power * .4; a.tv += dx / d * power * .022 }
    const sail = dt => { afloat.forEach((a, i) => { const s = home[i][2]; for (const r of rings) { const dx = boats[i][0] - r[0], dy = boats[i][1] - r[1], d = Math.hypot(dx, dy * 2.6), edge = z => (14 + z / 2.6 * 190) * r[3]; if (r[2] < 2.6 && d > 20 && d > edge(r[2] - dt) && d <= edge(r[2])) push(i, dx, dy, 70 * r[3] * (1 - r[2] / 2.6) / Math.sqrt(s)) } // a ring just reached it
        a.vx += ((Math.sin(clock * .11 + i * 2.1) * W * .04 - a.x) * .3 - a.vx * .8) * dt; a.vy += ((Math.sin(clock * .07 + i * 1.3) * 7 - a.y) * .5 - a.vy * .9) * dt; a.x += a.vx * dt; a.y += a.vy * dt
        a.tv += (-a.tilt * 34 - a.tv * 2.4) * dt; a.tilt = Math.max(-.32, Math.min(.32, a.tilt + a.tv * dt)); a.hop = Math.max(0, a.hop - dt * 1.7) }); place() }
    const splash = (x, y, size) => { rings.push([x, y, .01, size]); if (rings.length > 6) rings.shift() }
    const step = now => { if (paused || !seen || document.hidden) return; requestAnimationFrame(step); if (now - last < (rush ? 12 : 30)) return; const dt = Math.min((now - last) / 1000, .1); last = now; clock += dt; for (const r of rings) r[2] += dt; rings = rings.filter(r => r[2] < 5); trip += dt * rush * 4; rush = Math.max(0, rush - dt / 2.2) // about 30 pictures a second is plenty for a slow sea
      sail(dt); const steering = hand && now - handAt < 6000, want = steering ? Math.atan2(hand[1] - lamp[1], hand[0] - lamp[0]) : Math.PI * .84 + Math.sin(clock * .28) * .42, turn = Math.atan2(Math.sin(want - angle), Math.cos(want - angle)); angle += turn * Math.min(1, dt * (hand ? 5 : 1.5))
      boats.forEach(([x, y, s], i) => { const d = [x - lamp[0], y - unit * s * .4 - lamp[1]], on = (d[0] * Math.cos(angle) + d[1] * Math.sin(angle)) / Math.hypot(...d) > .992
        const near = hand && Math.hypot(hand[0] - x, hand[1] - y + unit * s * .4) < 60 + unit * s * .6; held[i] = on && steering && near ? held[i] + dt : 0; if (held[i] > .3 && !found.has(i)) { found.add(i); night.found = [...found]; keep(); tell(i); afloat[i].hop = 1; splash(x, y, 1); if (found.size === 5) rush = 1 }
        const goal = found.has(i) ? 1 : on ? .3 : 0; lit[i] += Math.max(-dt * .7, Math.min(dt * 1.6, goal - lit[i])) })
      if (clock > hint) { hint = clock + 3 + Math.random() * 4; const lost = boats.filter((_, i) => !found.has(i)), b = (lost.length ? lost : boats)[Math.random() * (lost.length || 5) | 0]; splash(b[0], b[1], .7) } // a lost ferry makes rings, so you can find it
      draw() }
    const go = () => { hold.ariaLabel = hold.title = paused ? "Play the sea" : "Pause the sea"; hold.dataset.on = !paused; last = performance.now(); requestAnimationFrame(step) }
    hold.hidden = false; hold.onclick = () => { paused = !paused; go() }
    top.addEventListener("pointermove", e => { const b = top.getBoundingClientRect(); hand = [e.clientX - b.left, e.clientY - b.top]; handAt = performance.now() }, { passive: true })
    top.addEventListener("pointerdown", e => { const b = top.getBoundingClientRect(), y = e.clientY - b.top; if (y > horizon && !e.target.closest("a, button")) { const x = e.clientX - b.left; let near = -1; boats.forEach(([bx, by, s], i) => { if (Math.abs(x - bx) < 34 * unit * s / 58 && y - by < 8 && by - y < 56 * unit * s / 58) near = i }); if (near >= 0) { const [bx, by, s] = boats[near]; afloat[near].hop ||= 1; push(near, bx - x || .1, 0, 90 + 60 * Math.random()); splash(bx, by, .8) } else splash(x, y, 1.2) } }, { passive: true }) // tap a ferry to push it
    if (still.matches) { lit.fill(1); note.textContent = "" } else tell()
    canvas.addEventListener("webglcontextlost", e => { e.preventDefault(); paused = true; canvas.style.opacity = 0 }); canvas.addEventListener("webglcontextrestored", () => { at = build(code); soft = build(fog); small = null; canvas.style.opacity = ""; size() })
    new ResizeObserver(size).observe(top); new IntersectionObserver(([e]) => { const was = seen; seen = e.isIntersecting; if (seen && !was) go() }).observe(top); document.addEventListener("visibilitychange", () => { if (!document.hidden) go() }); document.fonts?.ready.then(size)
  } catch (e) { console.error(e); top.classList.add("nosea") } else top.classList.add("nosea") // no 3D here, so just the words
}
