// The fleet model and the language layer, running the same code as the tests.
const at = s => document.querySelector(s), boats = at("#boats"), F = 16, P = 12; let sim, fresh = [], timer
if (boats) { boats.innerHTML = Array(F).fill(`<div class="boat">${"<i></i>".repeat(P)}</div>`).join(""); const cells = [...boats.children].map(b => [...b.children])
  const mode = () => at("[name=mode]:checked").value, stop = () => { clearInterval(timer); timer = null; at("#play").textContent = "Play" }, stuck = () => !sim.here && !sim.done() && sim.idle
  const show = () => { cells.forEach((b, f) => b.forEach((c, p) => c.className = fresh.some(m => m[1] === f && m[2] === p) ? "new" : sim.has[f][p] ? "has" : "")); const full = sim.has.filter(h => h.every(Boolean)).length, some = sim.has.filter(h => h.some(Boolean)).length
    at("#fleetsay").textContent = !sim.turn ? "Nobody has anything yet. Press Play." : sim.done() ? `Everyone has it after ${sim.turn} turns. The publisher sent ${sim.sent} pages. The ferries sent the other ${F * P - sim.sent}.` : stuck() ? `Stuck at turn ${sim.turn}. ${mode() === "alone" ? "Nobody shares, so everything stops with the publisher." : "The pages that are missing never left the publisher."} Switch the publisher back on to finish.` : `Turn ${sim.turn}. ${some} of 16 ferries have something to share, and ${full} ${full === 1 ? "has" : "have"} the whole chapter. The last turn moved ${fresh.length} ${fresh.length === 1 ? "page" : "pages"}.`
    at("#step").disabled = sim.done() }
  const turn = () => { if (sim.done()) return stop(); sim.here = at("#pubon").checked; const m = sim.step(); sim.idle = !m.length; if (sim.idle) sim.turn--; fresh = m; show(); if (sim.done() || sim.idle) stop() }
  const again = () => { stop(); sim = fleet(mode(), F, P); fresh = []; show() }
  at("#play").onclick = () => { if (timer) return stop(); if (sim.done()) again(); at("#play").textContent = "Pause"; turn(); if (!sim.done() && !sim.idle) timer = setInterval(turn, mode() === "parts" ? 550 : 200) }
  at("#step").onclick = () => { stop(); turn() }; at("#again").onclick = again; document.querySelectorAll("[name=mode]").forEach(r => r.onchange = again); at("#pubon").onchange = () => { sim.here = at("#pubon").checked; sim.idle = false; show() }; again() }
const paint = () => { const l = at("[name=lang]:checked").value, size = new TextEncoder().encode(JSON.stringify(WORDS[l])).length; draw(at("#says"), WORDS[l], l); at("#langsay").textContent = `This language is ${size} bytes.` }
document.querySelectorAll("[name=lang]").forEach(r => r.onchange = paint); paint()
