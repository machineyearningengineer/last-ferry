// "dark" fails like an old bulb and goes out. Then "lit" slips through a dozen other versions of itself, then settles. Each one is a kind of thing a library keeps.
// It plays as the page opens and when you point at it. After that, now and then, one letter slips for a moment.
{
  const word = document.querySelector(".lit"), dark = document.querySelector(".dark"), calm = matchMedia("(prefers-reduced-motion:reduce)"), quiet = () => document.hidden || document.querySelector("#hold")?.dataset.on === "false"
  const KINDS = ["comic", "scribe", "typed", "game", "cinema", "news", "hand", "neon", "sleeve", "stencil", "western", "code"], WAYS = ["", "", "line", "block", "pale", "split"], pick = (from, not) => { let x; do x = from[Math.floor(Math.random() * from.length)]; while (x === not); return x }
  const letters = [...word.textContent].map(t => { const e = document.createElement("span"); e.textContent = t; return e }); word.replaceChildren(...letters); let run = 0
  const slip = e => { e.kind = pick(KINDS, e.kind); e.className = `${e.kind} ${pick(WAYS)}` }, still = e => e.removeAttribute("class")
  /** Fast at first, then slower. The letters land one at a time, and each lands for good. */
  const play = async first => { if (calm.matches || quiet()) return; const mine = ++run, land = [11, 14, 18]
    dark.classList.remove("out"); void dark.offsetWidth; dark.classList.add("out"); if (first === true) await new Promise(r => setTimeout(r, 750)); if (mine !== run) return
    for (let n = 0; n <= 18; n++) { if (mine !== run) return; if (quiet()) break; const same = n % 5 === 2 && pick(KINDS); letters.forEach((e, i) => { if (n >= land[i]) still(e); else { slip(e); if (same) e.className = same } }); await new Promise(r => setTimeout(r, 70 + n * n * .55)) } letters.forEach(still) }
  const later = () => setTimeout(async () => { if (!calm.matches && !quiet()) { const mine = run, e = pick(letters); slip(e); await new Promise(r => setTimeout(r, 130)); if (mine === run) slip(e); await new Promise(r => setTimeout(r, 150)); if (mine === run) still(e) } later() }, 7000 + Math.random() * 9000)
  word.parentElement.addEventListener("pointerenter", play); Promise.race([Promise.all(KINDS.map(k => document.fonts.load(`40px "lit ${k}"`, "lit"))), new Promise(r => setTimeout(r, 800))]).then(() => { play(true); later() })
}
