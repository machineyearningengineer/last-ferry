// A pretend network for pages that must work offline. The real client calls fetch, and this answers it like a real dock would, Range included.
// `hosts` maps a host name to a function: path in, bytes out (or nothing, for a 404). Throw to act like a machine that's off.
const pretend = hosts => async (url, { headers, signal } = {}) => {
  const u = new URL(url), answer = hosts[u.host] ?? hosts["*"]; if (!answer) throw new TypeError("switched off"); signal?.throwIfAborted()
  const b = await answer(u.pathname.slice(1), u.host); if (!b) return new Response(null, { status: 404 })
  const from = +(/^bytes=(\d+)-$/.exec(headers?.range ?? "")?.[1] ?? 0); return new Response(b.slice(from), { status: from ? 206 : 200 })
}
