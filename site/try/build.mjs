// Build a single offline document. None of the network experiment's scripts are included.
import { readFileSync } from "node:fs"
import { lettering } from "../lettering.mjs"
const read = name => readFileSync(new URL(name, import.meta.url), "utf8")
export function reader(head, lockup, sample) {
  const scripts = ["books", "stats", "reader"].map(name => read(name + ".js")).join("\n")
  const policy = "default-src 'none'; script-src 'unsafe-inline'; img-src data: blob:; style-src 'unsafe-inline'; font-src data:; connect-src data:; base-uri 'none'; form-action 'none'"
  const top = head("Try Ferry · Temporary shelf", "try").replace("<title>", `<meta http-equiv="Content-Security-Policy" content="${policy}"><title>`)
  const body = read("page.html").replace("{{lockup}}", lockup)
  const themes = JSON.parse(read("../look/themes.json"))
  return `${top}<style>${lettering}${read("style.css")}</style></head><body>${body}
    <script>"use strict";const SAMPLE=${JSON.stringify(sample)}, THEMES=${JSON.stringify(themes)};
    ${scripts}</script></body></html>`
}
