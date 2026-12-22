// Shows what's shared and what's being sent right now. A lamp outline means shared. A lit lamp with moving water means it's on its way to somebody.
// Anything private has no mark at all. Here the sending is pretend, but a real app shows exactly this from what the engine tells it.
const SHARING = (() => {
  const $ = s => document.querySelector(s), LAMP = '<svg class="lamp" viewBox="35 3 22 34" aria-hidden="true"><path d="M42 6H54V34H37.5Z"/></svg>', people = n => `${n} ${n === 1 ? "person" : "people"}`, calm = matchMedia("(prefers-reduced-motion:reduce)").matches
  let shared = [], going = new Map, paused = false, clock = 0, turn = 0
  /** Draws every mark again from what's true now. */
  function draw() {
    const on = !paused && shared.length > 0, all = [...going.values()].reduce((a, b) => a + b, 0); $("#sharing").hidden = !shared.length; $("#sharing").classList.toggle("sending", on && all > 0)
    $("#sharing span").textContent = paused ? "Sharing paused" : all ? `Sending to ${people(all)}` : `${shared.length} shared`; $("#pause").textContent = paused ? "Resume" : "Pause"; $("#pause").ariaLabel = paused ? "Resume sharing" : "Pause sharing"
    for (const li of shared) { const n = on ? going.get(li) ?? 0 : 0; li.classList.toggle("shared", on); li.classList.toggle("sending", n > 0); li.querySelector(".says").textContent = n ? `, sending to ${people(n)}` : on ? ", shared" : "" }
  }
  function step() { going.clear(); if (turn++ % 3 !== 2 || calm) going.set(shared[turn * 2 % shared.length], 1 + turn % 2); if (turn % 4 === 1) going.set(shared[(turn * 2 + 1) % shared.length], 1); draw() }
  function stop() { clearInterval(clock); shared = []; going.clear(); paused = false; turn = 0 }
  /** Starts showing the marks on these covers. With none, there's nothing to say. */
  function show(covers) { stop(); shared = covers; draw(); if (!covers.length) return; if (calm) step(); else { clock = setInterval(() => paused || document.hidden || step(), 4500); setTimeout(() => shared === covers && !paused && step(), 1500) } }
  $("#pause").onclick = () => { paused = !paused; going.clear(); draw() }
  return { LAMP, show, stop }
})()
