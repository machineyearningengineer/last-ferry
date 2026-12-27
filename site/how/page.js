// Real arithmetic, small enough to read. The product uses the browser's own SHA-256.
const K = [], H0 = []; for (let n = 2; K.length < 64; n++) { let p = true; for (let i = 2; i * i <= n; i++) if (n % i === 0) p = false; if (p) { const fr = x => (x - Math.floor(x)) * 2 ** 32 | 0; if (H0.length < 8) H0.push(fr(Math.sqrt(n))); K.push(fr(Math.cbrt(n))) } }
function sha(b) { const L = b.length, m = new Uint8Array((L + 72 >> 6) << 6), v = new DataView(m.buffer), h = [...H0], w = new Int32Array(64), r = (x, n) => x >>> n | x << 32 - n; m.set(b); m[L] = 128; v.setUint32(m.length - 4, L * 8); v.setUint32(m.length - 8, L / 2 ** 29)
  for (let o = 0; o < m.length; o += 64) { for (let i = 0; i < 64; i++) w[i] = i < 16 ? v.getInt32(o + i * 4) : (r(w[i - 2], 17) ^ r(w[i - 2], 19) ^ w[i - 2] >>> 10) + w[i - 7] + (r(w[i - 15], 7) ^ r(w[i - 15], 18) ^ w[i - 15] >>> 3) + w[i - 16] | 0
    let [a, b, c, d, e, f, g, k] = h; for (let i = 0; i < 64; i++) { const t = k + (r(e, 6) ^ r(e, 11) ^ r(e, 25)) + (e & f ^ ~e & g) + K[i] + w[i] | 0, u = (r(a, 2) ^ r(a, 13) ^ r(a, 22)) + (a & b ^ a & c ^ b & c) | 0; k = g; g = f; f = e; e = d + t | 0; d = c; c = b; b = a; a = t + u | 0 }
    [a, b, c, d, e, f, g, k].forEach((x, i) => h[i] = h[i] + x | 0) }
  return h.map(x => (x >>> 0).toString(16).padStart(8, "0")).join("") }
const $ = s => document.querySelector(s), hex = $("#hex"), enc = new TextEncoder()
if (hex) { const good = [...document.querySelectorAll("[data-page]")].map(c => c.dataset.page), bytes = enc.encode(PAGES[1]); let bad = false
  $("#flip").onclick = () => { bad = !bad; const b = bytes.slice(); if (bad) b[900] ^= 1; const h = sha(b), c = document.querySelectorAll("[data-page]")[1], ok = h === good[1]; c.classList.toggle("bad", !ok); hex.textContent = h.slice(0, 12); c.querySelector(".say").textContent = ok ? "Matches. Shown." : "Doesn’t match. Thrown away."; $("#flip").textContent = bad ? "Put the byte back" : "Change one byte of page 2"
    $("#treesay").textContent = ok ? "Every page matches the signed list." : "One byte out of " + b.length.toLocaleString("en-GB") + " changed, and the whole fingerprint is different. The app asks another holder." } }
const file = enc.encode(PAGES[2]), want = sha(file), pieces = split(file, 4, 12), btn = [...document.querySelectorAll(".co button")], on = Array(12).fill(true)
function draw() {
  const live = on.flatMap((v, i) => v ? [i] : []), use = live.slice(0, 4), out = join(new Map(use.map(i => [i, pieces[i]])), 4, file.length), ok = out && sha(out) === want
  btn.forEach((b, i) => { b.setAttribute("aria-pressed", on[i]); b.className = ok && use.includes(i) ? "used" : ""; b.setAttribute("aria-label", `Piece ${i + 1}, ${on[i] ? ok && use.includes(i) ? "in use" : "held" : "gone"}`) })
  $("#got").innerHTML = ""; if (ok) { const i = new Image(); i.width = 300; i.height = 440; i.alt = "One full page. Four lit ferries cross a dark sea."; i.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(new TextDecoder().decode(out)); $("#got").append(i) } else $("#got").innerHTML = '<div class="none">Page lost. Four pieces are needed.</div>'
  const whole = [0, 1, 2].every(c => !on[c * 2] && !on[c * 2 + 1]) ? " Three whole copies at companies 1, 2 and 3 would all be gone." : ""
  $("#say").textContent = ok ? `${live.length} of 12 pieces left. Rebuilt from ${use.map(i => i + 1).join(", ")}, and the fingerprint matches.${whole}` : `Only ${live.length} left. The page can’t be rebuilt.${whole}`
}
btn.forEach((b, i) => b.onclick = () => { on[i] = !on[i]; draw() })
$("#fail").onclick = () => { on.fill(true); [0, 1, 2, 3, 4, 5, 6, 7].forEach(i => on[i] = false); draw() }; $("#back").onclick = () => { on.fill(true); draw() }
draw()

// The shelf. Editions of one comic share pages, so the second one costs only its extra pages.
{ const box = [...document.querySelectorAll("[data-pages]")], big = $("#bigon"), own = {}, KB = 500, kept = new Set, mb = n => Math.round(n * KB / 1000) + "\u00a0MB", sum = o => Object.values(o).reduce((a, b) => a + b, 0)
  const show = () => { const want = { ...own }; let listed = 0; for (const b of box) if (b.checked && !kept.has(b)) { listed += +b.dataset.pages; want[b.dataset.set] = Math.max(want[b.dataset.set] ?? 0, +b.dataset.pages) }
    const have = sum(own), need = sum(want) - have, free = listed - need; $("#got1").style.width = have / 270 * 100 + "%"; $("#got2").style.width = need / 270 * 100 + "%"
    for (const b of box) { b.disabled = kept.has(b); b.closest("label").classList.toggle("held", kept.has(b)) }
    $("#keep").disabled = !listed || !big.checked
    $("#keepsay").textContent = (!listed ? have ? `You hold ${kept.size} ${kept.size > 1 ? "works" : "work"}, ${mb(have)}. ${big.checked ? "Pick more whenever you like." : "The big library is gone and yours still opens. A friend can copy from you."}` : "Nothing yet. Pick something from the shelf." : !big.checked ? "The big library is offline, so these need another copy. What you kept still opens." : `${listed} pages picked. ${free ? `You already have or share ${free}, so ` : ""}${need} to fetch, ${mb(need)}.`); return { want, listed } }
  box.forEach(b => b.onchange = () => show()); big.onchange = () => show(); $("#keep").onclick = () => { const { want } = show(); Object.assign(own, want); box.forEach(b => b.checked && kept.add(b)); show() }; show() }

// Existing links into the technical appendix still land on the relevant paragraph.
function revealNote() {
  const target = document.getElementById(location.hash.slice(1)), note = target?.closest("details.study")
  if (note && !note.open) { note.open = true; target.scrollIntoView() }
}
addEventListener("hashchange", revealNote)
revealNote()
