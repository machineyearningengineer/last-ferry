// The fog, shared by the launch page and the first start. It's soft, so a small picture stretched up looks the same and costs far less.
const FOG = (() => {
  // Adapted from a field made on openshaders.com. x is how thick it is, y is how far it leans from teal to violet.
  const FIELD = `#version 300 es
precision highp float; uniform vec2 S; uniform float T; out vec4 o;
const vec2 EYE = vec2(-.50878, -.44907); // what it curls round
vec2 fog(vec2 pos) {
  float t = T * .3 + 59.417, b = (-sin(T * .5) + sin(T * .33 + 1.)) * .25 + .5, a = -2.473, h = 2.1434;
  vec2 u = mat2(cos(a), sin(a), -sin(a), cos(a)) * (pos - EYE) * (0.99229 - b * 0.10571); mat2 fold = mat2(cos(h), sin(h), -0.9712, cos(h)); float l = 0., k = 0.;
  for (float i = 1.; i <= 78.; i++) {
    u.x -= sin(u.y * 0.49568 + t + i * .007) * 0.1142; u.y -= sin(u.x * 2.418 - t + i * .02) * 0.027536; u = fold * u * 0.95715;
    vec2 q = u - vec2(0.38422 + b * .1, -0.022352), s = q * vec2(2.5237, 0.20888), e = vec2((q.x - -0.12702) * 2.5237, s.y); float r = length(u);
    float g = 0.0022977 * (1. / (dot(s, s) + 0.0021389) + 0.68117 / (dot(e, e) + 0.0021389)) * (.25 + b * .4) * exp2(-r * 0.31006); l += g; k += g * (sin(i * 0.17998 + t * 1.2 + r * 1.8334) * .5 + .5);
  }
  return vec2(l / (l + 2.6), k / max(l, .001));
}`
  const RAW = `${FIELD} void main() { o = vec4(fog(-(gl_FragCoord.xy - .5 * S) / S.y), 0, 1); }`, W = 256, H = 160
  // The same fog, curling round a place you choose. C is that place, from 0 to 1, and S is the shape of the screen.
  const ROUND = `${FIELD} uniform vec2 C; void main() { vec2 m = fog(EYE - (gl_FragCoord.xy / vec2(${W}, ${H}) - C) * S / max(S.x, S.y) * 1.5); o = vec4(mix(vec3(.13, .34, .37), vec3(.33, .36, .52), m.y) * m.x * m.x * 2., 1); }`
  /** Makes a shader that fills the whole picture, and finds its inputs by name. */
  const build = (gl, code) => { const g = gl.createProgram(); for (const [t, s] of [[gl.VERTEX_SHADER, "#version 300 es\nvoid main(){gl_Position=vec4(vec2(gl_VertexID%2,gl_VertexID/2)*4.-1.,0,1);}"], [gl.FRAGMENT_SHADER, code]]) { const x = gl.createShader(t); gl.shaderSource(x, s); gl.compileShader(x); if (!gl.getShaderParameter(x, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(x)); gl.attachShader(g, x) } gl.linkProgram(g); gl.useProgram(g); const seen = {}; return Object.assign(n => seen[n] ??= gl.getUniformLocation(g, n), { on: () => gl.useProgram(g) }) }
  let gl, look; const plain = () => Object.assign(document.createElement("canvas"), { width: W, height: H }), glass = plain(), part = plain()
  const start = () => { try { gl = glass.getContext("webgl2", { antialias: false, alpha: false, powerPreference: "low-power" }); if (gl) look = build(gl, ROUND) } catch (e) { console.error(e); gl = null } }
  /** Fog on black, curling round a lamp and coloured by whatever `light` paints first. Add it to a picture. Nothing if this device can't draw it. */
  function round(t, wide, tall, lamp, light) {
    if (gl === undefined) start(); if (!gl || gl.isContextLost()) return null
    gl.uniform1f(look("T"), t); gl.uniform2f(look("S"), wide, tall); gl.uniform2f(look("C"), lamp.x / wide, 1 - lamp.y / tall); gl.drawArrays(gl.TRIANGLES, 0, 3)
    const c = part.getContext("2d"); c.setTransform(1, 0, 0, 1, 0, 0); c.globalCompositeOperation = "source-over"; c.save(); c.scale(W / wide, H / tall); light(c); c.restore(); c.globalCompositeOperation = "multiply"; c.drawImage(glass, 0, 0); return part
  }
  return { RAW, build, round }
})()
