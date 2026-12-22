// The whole client. <ferry-reader from="PUBLISHER KEY" at="https://any.dock https://another.dock"></ferry-reader>
const un64 = s => Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), c => c.charCodeAt(0)), text = b => new TextDecoder("utf-8", { fatal: true }).decode(b)
export const sha = async b => [...new Uint8Array(await crypto.subtle.digest("SHA-256", b))].map(x => x.toString(16).padStart(2, "0")).join("")
const PICTURES = new Set(["image/png", "image/jpeg", "image/webp", "image/avif"]), PRINT = /^[0-9a-f]{64}$/
export async function get(url, most, headers, seen) { // never read more than we agreed to
  const r = await fetch(url, { signal: AbortSignal.timeout(8000), headers, credentials: "omit", referrerPolicy: "no-referrer" }); if (!r.ok) throw Error("missing"); seen?.(r.headers)
  const parts = []; let n = 0; for (const s = r.body.getReader(); ;) { const { done, value } = await s.read(); if (done) break; if ((n += value.length) > most) { await s.cancel(); throw Error("too big") } parts.push(value) }
  const out = new Uint8Array(n); let o = 0; for (const p of parts) { out.set(p, o); o += p.length } return out
}
export async function signed(bytes, by) { const { body, sig } = JSON.parse(text(bytes)), key = await crypto.subtle.importKey("raw", un64(by), "Ed25519", false, ["verify"]); if (!await crypto.subtle.verify("Ed25519", key, un64(sig), new TextEncoder().encode(body))) throw Error("not signed by this publisher"); const it = JSON.parse(body); if (it.by !== by) throw Error("wrong publisher"); return it }
// A signed list can suggest more addresses. It can't point you at your own router unless you started on that network.
const inside = u => /^(localhost|127\.|10\.|192\.168\.|169\.254\.|172\.(1[6-9]|2\d|3[01])\.|0\.|\[)|\.(local|internal|home\.arpa)$|^[^.]+$/.test(new URL(u).hostname)
export const more = (typed, told = []) => [...new Set([...typed, ...told.filter(u => { try { return new URL(u).protocol === "https:" && !inside(u) || /^https?:/.test(u) && typed.some(inside) } catch { return false } })])]
export const sound = pages => Array.isArray(pages) && pages.length <= 5000 && pages.every(p => PRINT.test(p.print) && Number.isInteger(p.bytes) && p.bytes > 0 && p.bytes <= 64 << 20)
/** Ask each dock in turn. A dock that is down, wrong or lying is skipped, and `why` says so. */
export async function any(docks, path, most, ok, why) { for (const d of docks) try { const b = await get(`${d}/${path}`, most); return [await ok(b), d] } catch (e) { why?.push(`${d}: ${e.message}`) } throw Error("No copy can be reached") }
export async function open(by, docks, why) {
  if (!globalThis.crypto?.subtle) throw Error("This browser only checks pages on a secure address")
  const heads = (await Promise.allSettled(docks.map(async d => signed(await get(`${d}/by/${by}.json`, 4096), by)))).flatMap(r => r.status === "fulfilled" && PRINT.test(r.value.release) ? [r.value] : []).sort((a, b) => b.number - a.number); if (!heads.length) throw Error("No copy can be reached")
  const [release] = await any(docks, "r/" + heads[0].release, 4 << 20, async b => { if (await sha(b) !== heads[0].release) throw Error("changed"); return signed(b, by) }, why)
  if (!sound(release.pages) || !release.pages.every(p => PICTURES.has(p.type))) throw Error("Not a comic Ferry can show")
  return { ...release, docks: more(docks, release.docks) }
}
export const page = (release, i, why) => { const p = release.pages[i]; return any(release.docks, "f/" + p.print, p.bytes, async b => { if (await sha(b) !== p.print) throw Error("changed page, thrown away"); return new Blob([b], { type: p.type }) }, why) }
if (globalThis.customElements) customElements.define("ferry-reader", class extends HTMLElement {
  async connectedCallback() { const root = this.attachShadow({ mode: "open" }), img = new Image(), bar = document.createElement("p"), next = document.createElement("button"); next.textContent = "Next page"; next.part = "next"; bar.setAttribute("role", "status"); img.style = "display:block;width:100%;height:auto"; root.append(img, bar, next); let at = 0, r
    const show = async () => { const [blob, from] = await page(r, at); URL.revokeObjectURL(img.src); img.src = URL.createObjectURL(blob); await img.decode(); img.alt = r.pages[at].alt ?? ""; bar.textContent = `${r.title}, page ${at + 1} of ${r.pages.length}, from ${new URL(from).host}`; this.dispatchEvent(new CustomEvent("page", { detail: { page: at + 1, from } })) }
    const fail = e => { bar.textContent = e.message }; next.onclick = () => { at = (at + 1) % r.pages.length; show().catch(fail) }; try { r = await open(this.getAttribute("from"), this.getAttribute("at").split(/\s+/)); await show() } catch (e) { fail(e) } }
})
