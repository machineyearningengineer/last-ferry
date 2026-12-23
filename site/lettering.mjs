// The lettering every page carries inside it, so it looks the same with no internet. DESIGN.md says why it's this one.
import { readFileSync } from "node:fs"
const font = readFileSync(new URL("words.woff2", import.meta.url)).toString("base64")
export const lettering = `/* Commissioner, SIL Open Font License 1.1 */@font-face{font-family:"Ferry Words";font-weight:400 800;src:url(data:font/woff2;base64,${font}) format("woff2")}`
