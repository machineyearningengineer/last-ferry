import CoreGraphics
import Foundation
import ImageIO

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
  static let space = CGColorSpace(name: CGColorSpace.sRGB)!
  static func paper(_ data: UnsafeMutableRawPointer?) -> CGContext {
    CGContext(data: data, width: 4, height: 4, bitsPerComponent: 8, bytesPerRow: 16, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  }
  static func flat(_ shade: CGFloat) -> CGImage {
    let on = paper(nil)
    on.setFillColor(CGColor(srgbRed: shade, green: shade, blue: shade, alpha: 1))
    on.fill([CGRect(x: 0, y: 0, width: 4, height: 4)])
    return on.makeImage()!
  }
  static func dots(_ image: CGImage) -> [Int] {
    var all = [UInt8](repeating: 0, count: 64)
    all.withUnsafeMutableBytes { paper($0.baseAddress).draw(image, in: CGRect(x: 0, y: 0, width: 4, height: 4)) }
    return all.prefix(3).map(Int.init)
  }
  /// One flat colour is a few kilobytes as a file, however many dots it has.
  static func picture(_ wide: Int, _ tall: Int) -> Data {
    let on = CGContext(data: nil, width: wide, height: tall, bitsPerComponent: 8, bytesPerRow: wide, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue)!
    let data = NSMutableData(), to = CGImageDestinationCreateWithData(data, "public.jpeg" as CFString, 1, nil)!
    CGImageDestinationAddImage(to, on.makeImage()!, nil)
    precondition(CGImageDestinationFinalize(to))
    return data as Data
  }
  /// A page as big as a good scan is untouched. Past that it's unpacked smaller, and past what the engine allows it isn't at all.
  static func enormous() async {
    let scan = await unpack(picture(4000, 8000)), big = await unpack(picture(5000, 10_000)), small = await unpack(picture(5000, 10_000), most: 300)
    precondition(scan?.width == 4000 && scan?.height == 8000)
    // A4 and Letter, 600 dots to the inch.
    for (wide, tall) in [(4961, 7016), (5100, 6600)] {
      let page = await unpack(picture(wide, tall))
      precondition(page?.width == wide && page?.height == tall)
    }
    precondition(big.map { $0.width * $0.height <= Dots.full && abs($0.height - $0.width * 2) <= 2 && $0.height > 4900 } == true)
    precondition(small?.height == 300)
    let bomb = await unpack(picture(10_001, 10_000))
    precondition(bomb == nil)
  }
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
    await enormous()
    let missing = await cache.get("cover-test://missing/f/page", most: 240)
    precondition(missing == nil && cache.now("cover-test://missing/f/page", most: 240) == nil)
    // Two colours are another picture beside the first, black becomes the dark one and white the pale one.
    let tint = CoverTint("#123a86", "#dce8f4")!
    let worn = await cache.get(address, most: 240, tint: tint)
    precondition(worn != nil && worn !== one && one === cache.now(address, most: 240))
    precondition(worn!.image.width == one.image.width && worn!.image.height == one.image.height)
    for (shade, wanted) in [(0, [0x12, 0x3a, 0x86]), (1, [0xdc, 0xe8, 0xf4])] as [(CGFloat, [Int])] {
      let got = dots(tint.print(flat(shade))!)
      precondition(zip(got, wanted).allSatisfy { abs($0 - $1) < 3 }, "\(got)")
    }
    // Whoever watches is told of each change once, and never after it has stopped or gone.
    var told = 0
    var watch: TintWatch? = TintWatch()
    weak var left = watch
    watch?.again = { told += 1 }
    CoverTint.now = tint
    CoverTint.now = tint
    precondition(told == 1)
    watch?.stop()
    CoverTint.now = nil
    precondition(told == 1)
    watch = nil
    precondition(left == nil)
    CoverTint.now = tint
    print("Concurrent requests share a thumbnail. Sizes stay separate and failed loads stay out.")
  }
}
