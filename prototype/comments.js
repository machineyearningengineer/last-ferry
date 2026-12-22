// Comments on any website, with no account. <ferry-comments about="RELEASE" in="COMMUNITY KEY" at="https://community.example"></ferry-comments>
// Want your own design? Use thread() and say() and draw it yourself. This tag is only one way to show them.
import { signed, sha } from "./ferry.js"
const b64 = b => btoa(String.fromCharCode(...new Uint8Array(b))).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, ""), enc = new TextEncoder
const until = q => new Promise((ok, no) => { q.onsuccess = () => ok(q.result); q.onerror = () => no(q.error) })
/** This browser's key for this website. It's made the first time you comment, it can't be copied out, and other websites get a different one. */
export async function me(where = "ferry-me") {
  const o = indexedDB.open(where, 1); o.onupgradeneeded = () => o.result.createObjectStore("me"); const db = await until(o), box = how => db.transaction("me", how).objectStore("me")
  let pair = await until(box("readonly").get("pair")); if (!pair) { const made = await crypto.subtle.generateKey("Ed25519", false, ["sign", "verify"]); await until(box("readwrite").add(made, "pair")).catch(() => {}); pair = await until(box("readonly").get("pair")) }
  db.close(); return { id: b64(await crypto.subtle.exportKey("raw", pair.publicKey)), pair }
}
/** Read a thread. Each comment is checked against its writer's key, and a changed one is left out. */
export async function thread(at, about, story) {
  const r = await fetch(`${at}/about/${about}${story ? "?story=" + encodeURIComponent(story) : ""}`, { credentials: "omit", referrerPolicy: "no-referrer" }); if (!r.ok) throw Error("Comments are out of reach"); const it = await r.json()
  const comments = await Promise.all(it.comments.slice(0, 1000).map(async c => { if (c.state !== "shown") return { id: c.id, at: c.at, state: c.state }; try { const raw = enc.encode(c.raw); if (await sha(raw) !== c.id) return null; const m = await signed(raw, JSON.parse(JSON.parse(c.raw).body).by); return m.kind === "comment" && m.about === about && m.to === it.community ? { id: c.id, at: c.at, state: "shown", by: m.by, name: m.name, say: m.say, page: m.page, reply: m.reply } : null } catch { return null } }))
  return { ...it, comments: comments.filter(Boolean) }
}
/** Sign one message and send it. `kind` is comment, takeback, rate, wish and so on. `pass` comes from your own server, if your community asks for one. */
export async function say(who, at, to, kind, it) {
  const body = JSON.stringify({ kind, by: who.id, to, number: Date.now(), ...it }), sig = b64(await crypto.subtle.sign("Ed25519", who.pair.privateKey, enc.encode(body)))
  const r = await fetch(at, { method: "POST", body: JSON.stringify({ body, sig }), credentials: "omit" }); if (!r.ok) throw Error(await r.text() || "That didn't send"); return r.text()
}
if (globalThis.customElements) customElements.define("ferry-comments", class extends HTMLElement {
  async connectedCallback() {
    const about = this.getAttribute("about"), to = this.getAttribute("in"), at = this.getAttribute("at"), root = this.shadowRoot ?? this.attachShadow({ mode: "open" }), el = (tag, part, text = "") => { const e = document.createElement(tag); if (part) e.part = part; e.textContent = text; return e }
    const css = el("style", "", ":host{display:block}ol{list-style:none;margin:0;padding:0}form{display:grid;gap:10px}label{display:grid;gap:4px}input,textarea,button{font:inherit;color:inherit;box-sizing:border-box;width:100%}p{margin:0;white-space:pre-wrap;overflow-wrap:anywhere}[hidden]{display:none}"), list = el("ol", "list"), form = el("form", "form"), name = el("input", "name"), text = el("textarea", "text"), send = el("button", "send", "Post"), status = el("p", "status"); status.setAttribute("role", "status"); name.maxLength = 40; name.required = text.required = true; name.autocomplete = "nickname"; text.maxLength = 2000; text.rows = 3
    const field = (t, i) => { const l = el("label", "label", t); l.append(i); return l }; form.append(field("Name", name), field("Comment", text), send); root.replaceChildren(css, list, form, status); let who
    const draw = async () => { const t = await thread(at, about); who ??= (await indexedDB.databases?.().catch(() => []))?.some(d => d.name === "ferry-me") ? await me() : null
      list.replaceChildren(...t.comments.map(c => { const li = el("li", "comment"); if (c.state !== "shown") { li.append(el("p", "gone", c.state === "gone" ? "Taken back by its writer" : "Waiting for a moderator")); return li }
        const by = el("b", "by", c.name), key = el("small", "key", " " + c.by.slice(0, 4)); li.append(by, key, el("p", "say", c.say)); if (c.page) by.after(el("small", "page", ` on page ${c.page}`)); if (who?.id === c.by) { const x = el("button", "takeback", "Take back"); x.type = "button"; x.onclick = () => post("takeback", { comment: c.id }); li.append(x) } return li })); if (!t.comments.length) list.append(el("li", "none", "No comments yet")) }
    const post = async (kind, it) => { send.disabled = true; try { who ??= await me(); await say(who, at, to, kind, { ...it, pass: await this.pass?.(who.id) }); if (kind === "comment") text.value = ""; status.textContent = ""; await draw() } catch (e) { status.textContent = e.message } send.disabled = false }
    form.onsubmit = e => { e.preventDefault(); post("comment", { about, name: name.value, say: text.value, page: +this.getAttribute("page") || undefined }) }; this.refresh = () => draw().catch(e => status.textContent = e.message); await this.refresh()
    // Add the word live to the tag and new comments appear by themselves.
    if (this.hasAttribute("live") && globalThis.EventSource) { this.news = new EventSource(at); this.news.onmessage = e => { try { if (JSON.parse(JSON.parse(e.data).body).about === about) this.refresh() } catch {} } }
  }
  disconnectedCallback() { this.news?.close() }
})
