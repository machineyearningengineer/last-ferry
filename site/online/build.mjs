// What only the live site needs: how a link to it looks when it's shared, a page for lost addresses, the installer and the lists that search engines and AI agents read.
import { copyFileSync, readFileSync, writeFileSync } from "node:fs"
const here = f => new URL(f, import.meta.url), SITE = "https://lastferry.page"
const PAGES = ["", "try", "play", "how", "docs", "map", "look", "first"]

/** Where a page lives, and its card when somebody shares it. */
export const where = (title, about, page) => {
  if (!PAGES.includes(page)) throw Error(`${page} isn't in the list of pages`)
  return `<link rel="canonical" href="${SITE}/${page}"><meta property="og:type" content="website"><meta property="og:site_name" content="Last Ferry"><meta property="og:title" content="${title}"><meta property="og:description" content="${about}"><meta property="og:url" content="${SITE}/${page}"><meta property="og:image" content="${SITE}/card.png"><meta property="og:image:alt" content="Sites go dark. You stay lit."><meta name="twitter:card" content="summary_large_image">`
}
export function online({ dist, head, mark, css }) {
  const lost = head("Nothing at this address").replace(/<link rel="canonical".*?summary_large_image">/, '<meta name="robots" content="noindex">')
  writeFileSync(`${dist}/404.html`, `${lost}<style>${css}</style></head><body>${readFileSync(here("missing.html"), "utf8").replace("{{mark}}", mark)}</body></html>`)
  writeFileSync(`${dist}/robots.txt`, `User-agent: *\nAllow: /\nSitemap: ${SITE}/sitemap.xml\n`)
  writeFileSync(`${dist}/sitemap.xml`, `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${PAGES.map(p => `<url><loc>${SITE}/${p}</loc></url>`).join("\n")}\n</urlset>\n`)
  for (const f of ["install.sh", "llms.txt", "card.png", "../../paper/last-ferry.pdf"]) copyFileSync(here(f), `${dist}/${f.split("/").at(-1)}`)
}
