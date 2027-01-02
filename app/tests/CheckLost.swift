import Foundation

// Stands in for the engine: one host always has it, one hasn't yet, one can't be reached, one comes back on the third go and one is slow.
private final class Door: URLProtocol, @unchecked Sendable {
  static let huge = Data((0..<(9 << 20)).map { UInt8(truncatingIfNeeded: $0 &* 7 ^ $0 >> 11) })
  nonisolated(unsafe) static var asked: [String: Int] = [:]
  override class func canInit(with request: URLRequest) -> Bool { request.url?.scheme == "lost-test" }
  override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
  private var stopped = false
  override func stopLoading() { stopped = true }
  // A megabyte every tenth of a second, so somebody can stop wanting it half way.
  private func drip(_ left: Int) {
    guard !stopped else { return }
    guard left > 0 else { client?.urlProtocolDidFinishLoading(self); return }
    client?.urlProtocol(self, didLoad: Data(count: 1 << 20))
    let on = RunLoop.current
    let me = self
    on.add(Timer(timeInterval: 0.1, repeats: false) { _ in me.drip(left - 1) }, forMode: .common)
  }
  override func startLoading() {
    let url = request.url!, host = url.host!
    Self.asked[host, default: 0] += 1
    if host == "held" || (host == "back" && Self.asked[host]! < 3) {
      client?.urlProtocol(self, didFailWithError: URLError(.cannotConnectToHost))
      return
    }
    if host == "huge" {
      client?.urlProtocol(self, didReceive: HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: ["Content-Length": "\(Self.huge.count)"])!, cacheStoragePolicy: .notAllowed)
      client?.urlProtocol(self, didLoad: Self.huge)
      client?.urlProtocolDidFinishLoading(self)
      return
    }
    if host == "slow" {
      client?.urlProtocol(self, didReceive: HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: ["Content-Length": "\(40 << 20)"])!, cacheStoragePolicy: .notAllowed)
      drip(40)
      return
    }
    let code = ["coming": 404, "broken": 500][host] ?? 200
    client?.urlProtocol(self, didReceive: HTTPURLResponse(url: url, statusCode: code, httpVersion: nil, headerFields: nil)!, cacheStoragePolicy: .notAllowed)
    client?.urlProtocol(self, didLoad: Data("page".utf8))
    client?.urlProtocolDidFinishLoading(self)
  }
}

@main struct CheckLost {
  static func at(_ host: String) -> URL { URL(string: "lost-test://\(host)/f/page")! }
  static func main() async {
    precondition(URLProtocol.registerClass(Door.self))
    defer { URLProtocol.unregisterClass(Door.self) }
    guard case .here(let data) = await Asked.once(at("here")), data == Data("page".utf8) else { fatalError("It was there") }
    guard case .coming = await Asked.once(at("coming")) else { fatalError("The engine hasn't got it yet") }
    guard case .lost = await Asked.once(at("held")) else { fatalError("Nobody answered") }
    guard case .lost = await Asked.once(at("broken")) else { fatalError("The engine couldn't") }
    // An enormous one goes by way of a file, and every byte of it is the same.
    guard case .here(let huge) = await Asked.once(at("huge")), huge == Door.huge else { fatalError("An enormous one didn't come whole") }
    let gone = Task { await Asked.once(at("huge")) }
    gone.cancel()
    guard case .lost = await gone.value else { fatalError("Nobody wanted it any more") }
    let slow = Task { await Asked.once(at("slow")) }
    try? await Task.sleep(for: .seconds(0.7))
    let then = ContinuousClock.now
    slow.cancel()
    guard case .lost = await slow.value, ContinuousClock.now - then < .seconds(1) else { fatalError("Half of an enormous one is enough") }
    for _ in 0..<2000 {
      let one = Task { await Asked.once(at("here")) }
      one.cancel()
      _ = await one.value
    }
    Door.asked = [:]
    let back = await Asked.bytes(at("back")), coming = await Asked.bytes(at("coming")), held = await Asked.bytes(at("held"))
    precondition(back == Data("page".utf8) && Door.asked["back"] == 3, "It came on the third go")
    precondition(coming == nil && Door.asked["coming"] == 1, "Nothing to wait for")
    precondition(held == nil && Door.asked["held"] == 3, "Three goes, then whoever asked says so")
    print("A lost picture is asked for three times. One still on its way is asked for once.")
  }
}
