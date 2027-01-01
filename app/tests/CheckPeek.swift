import AppKit
import ImageIO
import UniformTypeIdentifiers

/// The engine, as far as a picture goes.
private final class Engine: URLProtocol, @unchecked Sendable {
  nonisolated(unsafe) static var page = Data()
  override class func canInit(with request: URLRequest) -> Bool { request.url?.scheme == "peek-test" }
  override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
  override func stopLoading() {}
  override func startLoading() {
    client?.urlProtocol(self, didReceive: HTTPURLResponse(url: request.url!, statusCode: 200, httpVersion: nil, headerFields: nil)!, cacheStoragePolicy: .notAllowed)
    client?.urlProtocol(self, didLoad: Self.page)
    client?.urlProtocolDidFinishLoading(self)
  }
}

/// The pages you could go to, over the route: where they stand, which are ready, and who is asked for them.
@main @MainActor struct CheckPeek {
  static func jpeg(_ wide: Int, _ tall: Int) -> Data {
    let paper = CGContext(data: nil, width: wide, height: tall, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
    paper.setFillColor(CGColor(srgbRed: 0, green: 0, blue: 1, alpha: 1))
    paper.fill(CGRect(x: 0, y: 0, width: wide, height: tall))
    // Its top is red, and that's where you'd land.
    paper.setFillColor(CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1))
    paper.fill(CGRect(x: 0, y: tall - wide, width: wide, height: wide))
    let data = NSMutableData(), to = CGImageDestinationCreateWithData(data, UTType.jpeg.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(to, paper.makeImage()!, nil)
    CGImageDestinationFinalize(to)
    return data as Data
  }
  static func page(_ at: Int, _ print: String) -> Page {
    try! JSONDecoder().decode(Page.self, from: Data(#"{"at":\#(at),"print":"\#(print)","wide":800,"tall":1200,"opens":true,"alt":null}"#.utf8))
  }
  static func main() async throws {
    URLProtocol.registerClass(Engine.self)

    let long = await Small.top(jpeg(400, 4000))!
    precondition(long.width == 272 && long.height == 400, "a long page is its top, as wide as there's room for: \(long.width) × \(long.height)")
    let dots = NSBitmapImageRep(cgImage: long)
    precondition(dots.colorAt(x: 100, y: 100)!.redComponent > 0.8 && dots.colorAt(x: 100, y: 390)!.blueComponent > 0.8, "the top of it, the right way up")
    let plain = await Small.top(jpeg(800, 1200))!
    precondition(plain.height == 400)

    Engine.page = jpeg(40, 60)
    let peek = Peek(), pages = (1...120).map { page($0, "p\($0)") }, base = "peek-test://engine"
    peek.calm = { true }
    peek.root.position.y = -20
    peek.room = { 0...400 }
    peek.paint(.init(night: .black, pale: .white, font: CTFontCreateWithName("Helvetica" as CFString, 15, nil), scale: 2, corner: 6))
    var first: [Int] = []
    let told = peek.small.came
    peek.small.came = { first.append($0); told($0) }
    peek.show(stops: pages.map { [$0] }, base: base, absent: [61], rtl: false, near: 60)
    precondition(first.isEmpty && peek.small.now("\(base)/f/p60") == nil, "nothing is made while nobody can see it")
    peek.small.on = true
    for _ in 0..<400 where first.count < 90 { try await Task.sleep(for: .milliseconds(10)) }
    precondition(Set(first) == Set(15...105).subtracting([61]), "the ones around you, and not one that isn't here: \(first.sorted())")
    precondition(first.prefix(6).allSatisfy { abs($0 - 60) <= 5 }, "nearest first: \(first.prefix(6))")

    func cards() -> [CALayer] { peek.root.sublayers!.dropFirst().sorted { $0.position.x < $1.position.x } }
    peek.point(60, x: 200)
    precondition(peek.root.opacity == 1 && peek.root.position.x == 200 && cards().count == 5)
    let up = cards()[2]
    precondition(up.opacity == 1 && up.position.x == 0 && up.sublayers![0].contents != nil, "it's there at once, with its picture")
    precondition(abs(cards()[1].frame.maxX + 76) < 0.01 && abs(cards()[3].frame.minX - 76) < 0.01 && cards().allSatisfy { abs($0.frame.maxY) < 0.01 }, "the others stand beside it, on the same floor")
    precondition(cards().allSatisfy { $0.opacity == 1 } && cards().map { $0.sublayers!.last!.opacity } == [0.65, 0.4, 0, 0.4, 0.65], "nothing shows through them, and the ones beside it are in the dark")
    // They can be reached from the route, and the one you reach stays under the pointer as it comes up.
    precondition(peek.spot(CGPoint(x: 200, y: -100)) == .page(60) && peek.spot(CGPoint(x: 200, y: -10)) == .between && peek.spot(CGPoint(x: 72 + 200, y: -60)) == .between)
    precondition(peek.spot(CGPoint(x: 320, y: -200)) == .page(61) && peek.spot(CGPoint(x: 200, y: -230)) == .away && peek.spot(CGPoint(x: 700, y: -60)) == .away)
    precondition(peek.spot(CGPoint(x: 300, y: -60)) == .page(61), "the one beside it")
    // Going along them, every one moves a little at a time and never back, and the one under the pointer is the one that's up.
    peek.room = { -2000...2000 }
    func middles() -> [CGFloat] { cards().map { peek.root.position.x + $0.position.x } }
    func tall() -> CGFloat { cards().map(\.frame.height).max()! }
    var before = middles(), least = tall()
    for x in stride(from: CGFloat(200), through: 200 + 121 * 3, by: 1) {
      let page = peek.slide(x)
      precondition(peek.spot(CGPoint(x: x, y: -190)) == .page(page!) || peek.spot(CGPoint(x: x, y: -190)) == .between, "\(x)")
      least = min(least, tall())
      let after = middles()
      for old in before where old > x - 250 && old < x + 250 { precondition(after.contains { abs($0 - old) < 1.5 }, "\(x): \(before) \(after)") }
      before = after
    }
    precondition(least > 160 && least < 170, "two are half up on the way: \(least)")
    precondition(abs(200 + 120.88 * 3 - middles().min { abs($0 - 563) < abs($1 - 563) }!) < 0.5, "three along is the third one")
    precondition(peek.slide(200) == 60 && abs(peek.root.position.x - 200) < 0.01 && cards().contains { $0.position.x == 0 && $0.frame.height == 200 }, "and back again is where it began")
    peek.room = { 0...400 }
    peek.point(62, x: 5)
    precondition(peek.root.position.x == 68, "it stays in the window")
    precondition(cards().first { $0.zPosition == 1 }!.position.x == 0)
    peek.point(nil, x: 0)
    precondition(peek.root.opacity == 0)

    // Right to left, the next page is on the left. Two seen together are one stop.
    peek.show(stops: [[pages[0]], [pages[1], pages[2]], [pages[3], pages[4]]], base: base, absent: [], rtl: true, near: 1)
    peek.point(3, x: 200)
    precondition(cards().map { $0.sublayers!.count - 1 } == [2, 2, 1] && cards()[1].bounds.width == 272)
    peek.room = { -2000...2000 }
    precondition(peek.slide(-60) == 4 && peek.slide(-600) == 4 && peek.slide(600) == 1, "it stops at either end")
    peek.room = { 0...400 }

    // Looking ahead never asks a server.
    nonisolated(unsafe) var asked = 0
    StreamPages.server = { _ in asked += 1; throw URLError(.badURL) }
    peek.show(stops: (1...9).map { [page($0, "online/a/b/\($0)")] }, base: base, absent: [], rtl: false, near: 1)
    peek.point(4, x: 200)
    try await Task.sleep(for: .milliseconds(100))
    precondition(asked == 0 && cards().allSatisfy { $0.backgroundColor == nil }, "only its number")
    precondition(peek.spot(CGPoint(x: 200, y: -60)) == .away, "and there's nothing of it to press")
    print("ok   looking ahead along the route")
  }
}
