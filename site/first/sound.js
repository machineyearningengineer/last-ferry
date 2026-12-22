// Quiet sounds, made here rather than recorded. Nothing plays before you press something, and Sound turns it all off.
const SOUND = (() => {
  let air, out, on = true, over = false
  const ready = () => { over = false; if (air) { air.resume(); set(on); return } air = new AudioContext; out = air.createGain(); out.gain.value = on ? 1 : 0; out.connect(air.destination); water() }
  const swell = (node, peak, up, long) => { const g = air.createGain(), t = air.currentTime; g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(peak, t + up); g.gain.exponentialRampToValueAtTime(.0001, t + long); node.connect(g).connect(out) }
  /** Waves: soft noise that rises and falls. */
  function water() { const n = air.sampleRate * 4, b = air.createBuffer(1, n, air.sampleRate), d = b.getChannelData(0); let last = 0; for (let i = 0; i < n; i++) d[i] = last = last * .985 + (Math.random() * 2 - 1) * .015; const s = air.createBufferSource(), g = air.createGain(), sway = air.createOscillator(), depth = air.createGain(); s.buffer = b; s.loop = true; g.gain.value = .22; sway.frequency.value = .13; depth.gain.value = .12; sway.connect(depth).connect(g.gain); s.connect(g).connect(out); s.start(); sway.start() }
  /** A ferry's horn, far away. */
  function horn() { const low = air.createBiquadFilter(); low.type = "lowpass"; low.frequency.value = 420; for (const f of [87.3, 130.8, 131.6]) { const o = air.createOscillator(); o.type = "sawtooth"; o.frequency.value = f; o.connect(low); o.start(); o.stop(air.currentTime + 3) } swell(low, .055, .35, 2.8) }
  /** One soft note for each cover that arrives. They only climb through notes that sound good together. */
  function note(i) { const o = air.createOscillator(); o.type = "sine"; o.frequency.value = 294 * 2 ** ([0, 2, 4, 7, 9][i % 5] / 12 + Math.floor(i / 5) % 3); o.start(); o.stop(air.currentTime + 1.2); swell(o, .045, .008, 1.1) }
  const set = v => { on = v; if (air && !over) out.gain.setTargetAtTime(v ? 1 : 0, air.currentTime, .08) }
  /** The sea fades as you reach your shelf, and stays quiet. */
  const end = () => { if (!air) return; over = true; out.gain.setTargetAtTime(0, air.currentTime, .6); setTimeout(() => { if (over) air.suspend() }, 3500) }
  const safe = f => (...a) => { if (air) try { f(...a) } catch { } }
  return { ready, horn: safe(horn), note: safe(note), set, end, rest: () => air?.suspend(), wake: () => { if (!over) air?.resume() } }
})()
