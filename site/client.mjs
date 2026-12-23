// The whole web client as one piece of text, for pages that carry everything they need. Keys keep their own names to themselves.
import { readFileSync } from "node:fs"
const bare = f => readFileSync(new URL("../prototype/" + f, import.meta.url), "utf8").replace(/^import .*$/gm, "").replace(/^export /gm, "")
export const client = `const { check, make, seal } = (() => {\n${bare("mldsa.js")}\n${bare("keys.js")}\nreturn { check, make, seal } })()\n${bare("ferry.js")}`
