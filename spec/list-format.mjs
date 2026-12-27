// Register this as "ferry-link" alongside the link pattern in list.schema.json.
const utf8 = new TextEncoder()
export function ferryLink(link) {
  const colon = link.indexOf(":")
  const id = link.slice(colon + 1)
  return colon > 0 && id.length > 0 && !/[\s\p{Cc}]/u.test(id) && utf8.encode(id).length <= 200
}
