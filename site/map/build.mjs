// Draws both maps. A new action that isn't on a map, or a screen whose words left the code, stops the build.
import { readFileSync, readdirSync } from "node:fs"
import { shelfActions } from "../../ferry/mcp-scope.mjs"
import { MAPS } from "./map.mjs"

const at = f => new URL("../../" + f, import.meta.url), esc = s => String(s).replace(/[&<>"]/g, c => `&#${c.charCodeAt(0)};`)
const all = ["ferry/src/", "engine/src/", "app/"].flatMap(dir => readdirSync(at(dir), { recursive: true }).filter(f => /\.(rs|js|html|contract)$/.test(f)).map(f => readFileSync(at(dir + f), "utf8"))).join("\n") + readFileSync(at("core/src/fault.rs"), "utf8")
const says = new Map([...all.matchAll(/Action \{\s*name: "([\w-]+)",\s*says: "([^"]+)"/g)].map(m => [m[1], m[2]]))
// The MCP suite checks this list against the running program.
for (const name of shelfActions) if (!says.has(name)) throw Error(`No action named ${name} in the agent list`)
const screens = MAPS.flatMap(m => [m.home, ...m.groups.flatMap(g => g[1])]), used = new Set([...screens.flatMap(s => s.does ?? []), ...MAPS.flatMap(m => m.start.map(s => s[3]).filter(Boolean))])
for (const a of used) if (!says.has(a)) throw Error(`The map shows “${a}”, and Ferry can’t do that`)
for (const a of says.keys()) if (!used.has(a)) throw Error(`Ferry can “${a}”, and no map shows it`)
for (const s of screens) for (const [name, words] of s.states) if (words && !all.includes(words)) throw Error(`The map shows “${name}”, but “${words}” isn’t in the code`)

const built = s => s.does || s.mcp ? "" : " later", ring = ok => `<i class="${ok ? "on" : "off"}" aria-hidden="true"></i>`, soon = ok => ok ? "" : `<span class="soon">Planned</span>`
const ways = s => s.mcp ? ["mcp FOLDER"] : s.does ?? []
const card = (m, g, s) => `<article class="card${built(s)}" id="${m.id}-${esc(s.name).toLowerCase().replace(/\W+/g, "-")}" hidden><small>${g}</small><h3 tabindex="-1">${s.name}</h3><p>${s.note}</p><ol>${s.states.map(([n, ok]) => `<li>${ring(ok)}<span>${n}</span>${soon(ok)}</li>`).join("")}</ol>${ways(s).length ? `<p class="ways">${ways(s).map(a => `<code>ferry ${a}</code>`).join(" ")}</p>` : ""}</article>`
const map = m => `<section class="map" id="${m.id}"><header><h2>${m.who}</h2><p>${m.line}</p></header><div class="flow"><svg aria-hidden="true"></svg>
<div class="col start"><h4>Start</h4><ul>${m.start.map(([n, w, ok]) => `<li class="box${ok ? "" : " later"}">${ring(ok)}<div><b>${n}</b><small>${w}</small></div>${ok ? "" : `<span class="hide">Planned</span>`}</li>`).join("")}</ul></div>
<div class="col home"><h4>Home</h4><div class="box hub"><h3>${m.home.name}</h3><p>${m.home.note}</p><ul class="chips">${m.home.states.map(([n]) => `<li>${n}</li>`).join("")}</ul><p class="ways">${m.home.does.map(a => `<code>ferry ${a}</code>`).join(" ")}</p></div></div>
<div class="col areas">${m.groups.map(([g, ss]) => `<h4>${g}</h4><ul>${ss.map(s => `<li><button type="button" class="box${built(s)}" aria-expanded="false" aria-controls="${m.id}-${esc(s.name).toLowerCase().replace(/\W+/g, "-")}">${ring(s.does || s.mcp)}<b>${s.name}</b><small>${s.states.length}<span class="hide"> states</span></small></button></li>`).join("")}</ul>`).join("")}</div>
<div class="col side">${m.groups.flatMap(([g, ss]) => ss.map(s => card(m, g, s))).join("")}</div></div></section>`

export function maps({ css, head, lockup, code }) {
  const states = screens.flatMap(s => s.states), done = states.filter(s => s[1]).length, read = f => readFileSync(new URL(f, import.meta.url), "utf8")
  return `${head("The map: every screen in Last Ferry", "map")}<style>${css}${read("map.css")}</style></head><body><a class="skip" href="#main">Skip to the maps</a><header class="top"><a href="index.html" aria-label="Last Ferry, home">${lockup}</a>${code}</header><main id="main"><h1>Two maps</h1><p class="lead">Everything you can see and do, for the two kinds of people who use it. A dashed ring means planned.</p>${MAPS.map(map).join("")}
<p><a href="first.html">See the first time you open it</a></p><ul class="sums"><li><b>${says.size}</b> actions from the command line, <b>${shelfActions.length}</b> available to an agent</li><li><b>${done}</b> of ${states.length} screens and states work today</li><li><b>0</b> accounts</li></ul></main><script>${read("map.js")}</script></body></html>`
}
