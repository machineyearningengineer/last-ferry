// Keys and signatures. Each is two: ML-DSA-65, which a quantum computer can't forge, and Ed25519, which has been attacked for longer. Both have to agree. RFC 10073 says how they join.
import { MLDSA } from "./mldsa.js"
const KEY = 1952, SIG = 3309, LABEL = "COMPSIG-MLDSA65-Ed25519-SHA512", utf8 = new TextEncoder, no = "not signed by this publisher"
const join = (...parts) => { const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0)); let at = 0; for (const p of parts) { out.set(p, at); at += p.length } return out }
const digest = async (how, b) => new Uint8Array(await crypto.subtle.digest(how, b))
const b64 = b => { let s = ""; for (const x of b) s += String.fromCharCode(x); return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "") }
/** One spelling only, so two different texts can never mean the same key or signature. */
const un64 = s => { const b = typeof s === "string" && /^[\w-]+$/.test(s) ? Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), c => c.charCodeAt(0)) : []; if (!b.length || b64(b) !== s) throw Error(no); return b }
/** What both halves really sign. */
const meant = async said => join(utf8.encode("CompositeAlgorithmSignatures2025" + LABEL + "\0"), await digest("SHA-512", utf8.encode(said)))
let machine
/** ML-DSA itself, in WebAssembly, until browsers have their own. Bytes go in through one shared tray and the answer comes back in it. */
async function mldsa(job, size, long, ...parts) {
  const x = await (machine ??= WebAssembly.instantiate(un64(MLDSA)).then(m => m.instance.exports)), tray = new Uint8Array(x.memory.buffer, x.tray(), 8192)
  tray.set(join(...parts)); return x[job](long) === 0 ? null : tray.slice(0, size)
}
/** Whether the key called `by` signed exactly this text. `key` is that key written out in full. */
export async function check(by, said, key, sig) {
  const full = un64(key), both = un64(sig); if (full.length !== KEY + 32 || both.length !== SIG + 64 || b64(await digest("SHA-256", full)) !== by) throw Error(no)
  const text = await meant(said), today = await crypto.subtle.importKey("raw", full.subarray(KEY), "Ed25519", false, ["verify"])
  if (!await crypto.subtle.verify("Ed25519", today, both.subarray(SIG), text) || !await mldsa("check", 1, text.length, full.subarray(0, KEY), both.subarray(0, SIG), text)) throw Error(no)
}
/** A new key for this browser. The Ed25519 half can never be copied out, and nobody can sign without both halves. */
export async function make() {
  const seed = crypto.getRandomValues(new Uint8Array(32)), today = await crypto.subtle.generateKey("Ed25519", false, ["sign", "verify"])
  const full = join(await mldsa("key", KEY, 0, seed), new Uint8Array(await crypto.subtle.exportKey("raw", today.publicKey))); return { id: b64(await digest("SHA-256", full)), key: b64(full), seed, today: today.privateKey }
}
/** A signed list, ready to send. */
export async function seal(who, body) {
  const text = await meant(body), first = await mldsa("sign", SIG, text.length, who.seed, text); return JSON.stringify({ body, key: who.key, sig: b64(join(first, new Uint8Array(await crypto.subtle.sign("Ed25519", who.today, text)))) })
}
