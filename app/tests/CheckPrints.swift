import Foundation

// A loopback-free transport. A missing cover must be tried again on the next visit.
private final class CoverReply: URLProtocol, @unchecked Sendable {
  override class func canInit(with request: URLRequest) -> Bool { request.url?.scheme == "cover-test" }
  override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
  override func stopLoading() {}
  override func startLoading() {
    let url = request.url!
    let response = HTTPURLResponse(url: url, statusCode: url.host == "missing" ? 404 : 200, httpVersion: nil, headerFields: nil)!
    client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
    client?.urlProtocol(self, didLoad: try! Data(contentsOf: URL(fileURLWithPath: "../ferry/page.jpg")))
    client?.urlProtocolDidFinishLoading(self)
  }
}

@main struct CheckPrints {
  @MainActor static func main() async {
    precondition(URLProtocol.registerClass(CoverReply.self))
    defer { URLProtocol.unregisterClass(CoverReply.self) }
    let cache = Prints(), address = "cover-test://shelf/f/page"
    async let a = cache.get(address, most: 240)
    async let b = cache.get(address, most: 240)
    let (one, two) = await (a, b)
    guard let one, let two else { fatalError("Missing thumbnails") }
    precondition(one === two && one === cache.now(address, most: 240))
    precondition(max(one.image.width, one.image.height) <= 240)
    let larger = await cache.get(address, most: 800)
    precondition(larger != nil && larger !== one)
    let missing = await cache.get("cover-test://missing/f/page", most: 240)
    precondition(missing == nil && cache.now("cover-test://missing/f/page", most: 240) == nil)
    print("Concurrent requests share a thumbnail. Sizes stay separate and failed loads stay out.")
  }
}
