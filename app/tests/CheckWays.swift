import AppKit
import os

// The first request for each new cover misses. The back of the pile arrives last.
private final class ArtReply: URLProtocol, @unchecked Sendable {
  private static let counts = OSAllocatedUnfairLock(initialState: [String: Int]())
  static func requests(_ name: String) -> Int { counts.withLock { $0[name] ?? 0 } }
  override class func canInit(with request: URLRequest) -> Bool { request.url?.scheme == "art-test" }
  override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
  override func stopLoading() {}
  override func startLoading() {
    let url = request.url!, name = url.lastPathComponent
    Self.counts.withLock { $0[name, default: 0] += 1 }
    let found = name == "old" || Self.requests(name) > (name == "back" ? 2 : 1)
    let response = HTTPURLResponse(url: url, statusCode: found ? 200 : 404, httpVersion: nil, headerFields: nil)!
    client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
    if found { client?.urlProtocol(self, didLoad: try! Data(contentsOf: URL(fileURLWithPath: "../ferry/page.jpg"))) }
    client?.urlProtocolDidFinishLoading(self)
  }
}

@main struct CheckWays {
  @MainActor static func main() async {
    precondition(URLProtocol.registerClass(ArtReply.self))
    defer { URLProtocol.unregisterClass(ArtReply.self) }
    var failures = [String]()
    func check(_ ok: Bool, _ name: String) { if !ok { failures.append(name) } }
    func until(_ ready: () -> Bool) async {
      for _ in 0..<100 {
        if ready() { return }
        try? await Task.sleep(for: .milliseconds(20))
      }
    }
    let amber = Paint.mix(1, 200.0 / 255, 70.0 / 255)
    for dark in [false, true] {
      check(Paint.read("#ffc846", dark: dark) == amber, "fixed amber")
      check(Paint.read("light-dark(#ffc846, #000000)", dark: dark) == (dark ? Paint.mix(0, 0, 0) : amber), "paired colour")
    }

    let reel = Reel(), look = FlowLook(base: "art-test://shelf")
    reel.bounds = CGRect(x: 0, y: 0, width: 600, height: 400)
    func art(_ layer: CALayer) -> Int {
      (layer.contents == nil ? 0 : 1) + (layer.sublayers ?? []).map(art).reduce(0, +)
    }
    reel.show([FlowCover(id: "one", cover: "old")], look, dark: false)
    await until { art(reel.root) == 1 }
    check(art(reel.root) == 1, "first cover")
    let pile = [FlowCover(id: "one", cover: "new", layers: ["back"])]
    reel.show(pile, look, dark: false)
    check(art(reel.root) == 0, "clear previous cover")
    let spine = SpinePainter(), book = SpineLook(cover: "art-test://shelf/f/spine")
    var spineDrawn = false
    spine.again = { spineDrawn = Prints.shared.now(book.cover, most: 240) != nil }
    spine.show(book)
    await until { ["new", "back", "spine"].allSatisfy { ArtReply.requests($0) == 1 } }
    check(["new", "back", "spine"].allSatisfy { ArtReply.requests($0) == 1 }, "first misses")
    await until {
      reel.show(pile, look, dark: false)
      spine.show(book)
      return art(reel.root) == 2 && spineDrawn
    }
    check(art(reel.root) == 2, "retry unchanged Flow cover and pile")
    check(spineDrawn, "retry unchanged spine")
    check(ArtReply.requests("back") == 3 && ArtReply.requests("new") == 2 && ArtReply.requests("spine") == 2, "no duplicate loads")
    if !failures.isEmpty { print("Failed", failures); exit(1) }
    print("Fixed and paired colours survive. Flow, piles and spines retry missing art.")
  }
}
