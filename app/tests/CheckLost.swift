import Foundation

// Stands in for the engine: one host always has it, one hasn't yet, one can't be reached and one comes back on the third go.
private final class Door: URLProtocol, @unchecked Sendable {
  static let huge = Data((0..<(9 << 20)).map { UInt8(truncatingIfNeeded: $0 &* 7 ^ $0 >> 11) })
  nonisolated(unsafe) static var asked: [String: Int] = [:]
  override class func canInit(with request: URLRequest) -> Bool { request.url?.scheme == "lost-test" }
  override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
  override func stopLoading() {}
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
    Door.asked = [:]
    let back = await Asked.bytes(at("back")), coming = await Asked.bytes(at("coming")), held = await Asked.bytes(at("held"))
    precondition(back == Data("page".utf8) && Door.asked["back"] == 3, "It came on the third go")
    precondition(coming == nil && Door.asked["coming"] == 1, "Nothing to wait for")
    precondition(held == nil && Door.asked["held"] == 3, "Three goes, then whoever asked says so")
    print("A lost picture is asked for three times. One still on its way is asked for once.")
  }
}
