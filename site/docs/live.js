// Two docks inside the page, read by the real client.
const off = new Set, bent = new Set, bytes = b => Uint8Array.from(atob(b), c => c.charCodeAt(0))
const dock = name => path => { if (off.has(name)) throw new TypeError("switched off"); if (!FILES[path]) return; const b = bytes(FILES[path]); if (bent.has(name) && path.startsWith("f/")) b[b.length >> 1] ^= 1; return b }
let room; const docks = pretend({ "dock.example": dock("dock"), "spare.example": dock("spare") })
const fetch = (u, o) => new URL(u).host === "community.example" ? room(new URL(u), o) : docks(u, o)
