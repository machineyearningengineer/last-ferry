// Two docks inside the page, read by the real client.
const off = new Set, bent = new Set, bytes = b => Uint8Array.from(atob(b), c => c.charCodeAt(0))
const dock = name => path => { if (off.has(name)) throw new TypeError("switched off"); if (!FILES[path]) return; const b = bytes(FILES[path]); if (bent.has(name) && path.startsWith("f/")) b[b.length >> 1] ^= 1; return b }
const fetch = pretend({ "dock.example": dock("dock"), "spare.example": dock("spare") })
