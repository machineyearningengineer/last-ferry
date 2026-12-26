// A command-line simulator test, using the same three C functions as Ferry.app.
// Report only the failed step. The invitation and private reader address stay out of logs.
import Foundation
import ImageIO

typealias Object = [String: Any]
struct Failed: Error { let step: String }
func require(_ yes: Bool, _ step: String) throws {
  if !yes { throw Failed(step: step) }
}
func answer(_ raw: UnsafeMutablePointer<CChar>?) throws -> Any {
  guard let raw else { throw Failed(step: "empty answer") }
  defer { ferry_free(raw) }
  return try JSONSerialization.jsonObject(with: Data(String(cString: raw).utf8), options: .fragmentsAllowed)
}
func ask(_ name: String, _ args: Object = [:]) throws -> Object {
  let text = String(decoding: try JSONSerialization.data(withJSONObject: args), as: UTF8.self)
  guard let result = try answer(ferry_ask(name, text)) as? Object, result["error"] == nil else {
    throw Failed(step: name)
  }
  return result
}
func waitFor(_ action: String, _ ready: (Object) -> Bool) throws {
  let end = Date().addingTimeInterval(60)
  repeat {
    if ready(try ask(action)) { return }
    Thread.sleep(forTimeInterval: 0.1)
  } while Date() < end
  throw Failed(step: "timeout waiting for " + action)
}
struct Links: Decodable {
  let release, chapter, wrapped, wrongPage, wrongSigner: String
  let pages: [String]
}
func verifyLinks(_ links: Links) throws {
  let made = try ask("pages", ["release": links.release, "portable": true])
  let pages = made["pages"] as? [Object]
  try require(made["portable"] as? String == links.chapter &&
              pages?.compactMap { $0["portable"] as? String } == links.pages, "chapter and page links match")
  for link in [links.pages[2], links.wrapped] {
    let opened = try ask("pages", ["release": link])
    try require(opened["release"] as? String == links.release && opened["target_page"] as? Int == 3 &&
                opened["page"] as? Int == 2, "linked page and saved progress are independent")
  }
  for link in [links.wrongPage, links.wrongSigner] {
    let text = String(decoding: try JSONSerialization.data(withJSONObject: ["release": link]), as: UTF8.self)
    let refused = try answer(ferry_ask("pages", text)) as? Object
    try require((refused?["error"] as? String)?.contains(link == links.wrongPage ? "page" : "publisher") == true,
                "reject a different page or publisher")
  }
  try require(try ask("pages", ["release": links.chapter])["page"] as? Int == 2, "retained progress after bad links")
}
func run() throws {
  guard CommandLine.arguments.count == 3 else { throw Failed(step: "test arguments") }
  let dir = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
  let stage = CommandLine.arguments[2]
  let first = stage == "copy" || stage == "linked"
  let linked = stage == "linked" || stage == "offline"
  let profile = linked ? "linked-reader" : "reader"
  let links = linked ? try JSONDecoder().decode(Links.self, from: Data(contentsOf: dir.appendingPathComponent("links.json"))) : nil
  let comics = dir.appendingPathComponent(profile).path, home = dir.appendingPathComponent(profile + "-data").path
  guard let at = try answer(ferry_open(comics, home, "Simulator")) as? String, URL(string: at)?.host == "127.0.0.1" else {
    throw Failed(step: "opening the reader")
  }
  try waitFor("looking") { $0["on"] as? Bool == false && $0["why"] as? String == nil }
  if first {
    let link = try String(contentsOf: dir.appendingPathComponent("invitation"), encoding: .utf8)
    try require(URL(string: link)?.host == "127.0.0.1", "loopback publisher")
    let copy: Object
    if let links {
      copy = try ask("copy", ["link": links.pages[2], "via": link])
      try require(copy["release"] as? String == links.release && copy["page"] as? Int == 3, "queue exact page link")
    } else {
      copy = try ask("copy", ["link": link])
    }
    try require(copy["queued"] as? Int == 1, "queue one book")
    try waitFor("coming") { ($0["coming"] as? [Object])?.isEmpty == true }
  } else if stage == "repair" {
    let hurt = try ask("check")
    try require((hurt["damaged"] as? [Object])?.count == 1, "detect one damaged archive")
    let fixed = try ask("repair", ["keep-free": 0])
    try require(fixed["pages_fetched"] as? Int == 1 && (fixed["left"] as? [Object])?.isEmpty == true, "replace one page from the remembered publisher")
  }
  let check = try ask("check")
  try require((check["damaged"] as? [Object])?.isEmpty == true && check["missed"] as? Int == 0, "healthy archive")
  guard let series = try ask("series")["series"] as? [Object], series.count == 1, let release = series.first?["first"] as? String
  else { throw Failed(step: "one indexed book") }
  if let links {
    try require(release == links.release && (try ask("shelf")["works"] as? [Object])?.count == 1, "only requested release")
  }
  let request = ["release": release]
  let book = try ask("pages", request)
  guard let pages = book["pages"] as? [Object], pages.count == 3 else { throw Failed(step: "three pages") }
  for (n, page) in pages.enumerated() {
    guard let print = page["print"] as? String, let url = URL(string: at + "/f/" + print),
          let bytes = try? Data(contentsOf: url), let image = CGImageSourceCreateWithData(bytes as CFData, nil),
          CGImageSourceCreateImageAtIndex(image, 0, nil) != nil else { throw Failed(step: "decode page") }
    let expected = try Data(contentsOf: dir.appendingPathComponent("page-\(n).png"))
    try require(bytes == expected, "page content in order")
  }
  let identity = dir.appendingPathComponent("release")
  if first {
    if !linked { try release.write(to: identity, atomically: true, encoding: .utf8) }
    _ = try ask("read", ["release": release, "page": 2, "skipped": false])
  } else {
    try require(try String(contentsOf: identity, encoding: .utf8) == release, "same release after repair")
  }
  try require(try ask("pages", request)["page"] as? Int == 2, "saved reading position")
  if let links {
    try verifyLinks(links)
    print(first ? "ok   copied only the linked chapter, decoded its pages and generated matching links" :
                  "ok   offline, opened page three without moving page two and rejected a wrong page and publisher")
    return
  }
  print(first ? "ok   invited, copied, decoded three pages and saved page two" : "ok   detected damage, fetched one page, verified all bytes and retained the release and reading position")
}
do { try run() }
catch let failure as Failed { print("FAILED " + failure.step); exit(1) }
catch { print("FAILED fixture or bridge I/O"); exit(1) }
