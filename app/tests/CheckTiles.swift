import CoreGraphics
import Foundation
import ImageIO

@main struct CheckTiles {
  static func main() {
    checkCaching()
    checkRaster()
    let pixels = CGSize(width: 1000, height: 100000)
    let frame = CGRect(x: 0, y: 0, width: 375, height: 37500)
    for top in stride(from: 0, through: 37500, by: 512) {
      let clip = CGRect(x: 0, y: top, width: 375, height: 512)
      let tile = StripTile(pixels: pixels, frame: frame, clip: clip)!
      precondition(tile.target.contains(frame.intersection(clip)))
      precondition(tile.source.height < 1370 && tile.source.maxY <= pixels.height)
    }
    precondition(StripTile(pixels: pixels, frame: frame, clip: .zero) == nil)
    // Reassemble three uneven strips and check every pixel, including the joins and the two ends.
    let width = 16, height = 129
    let rgb = CGColorSpaceCreateDeviceRGB()
    func canvas() -> CGContext {
      CGContext(data: nil, width: width, height: height, bitsPerComponent: 8,
                bytesPerRow: width * 4, space: rgb, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    }
    let original = canvas(), drawn = canvas()
    for y in 0..<height {
      original.setFillColor(red: CGFloat(y) / CGFloat(height), green: 0.4, blue: 0.1, alpha: 1)
      original.fill(CGRect(x: 0, y: y, width: width, height: 1))
    }
    let page = StripPicture(encoded(original.makeImage()!), cache: StripCache())!
    let image = page.image
    precondition(image !== page.original)
    let box = CGRect(x: 0, y: 0, width: width, height: height)
    drawn.translateBy(x: 0, y: CGFloat(height))
    drawn.scaleBy(x: 1, y: -1)
    for top in [0, 50, 100] {
      let clip = CGRect(x: 0, y: top, width: width, height: 50)
      drawn.saveGState()
      drawn.clip(to: clip)
      StripTile(pixels: box.size, frame: box, clip: clip)!.draw(image, in: drawn)
      drawn.restoreGState()
    }
    precondition(memcmp(original.data!, drawn.data!, width * height * 4) == 0)
    print("Visible tile bounds and all reassembled pixels passed")
  }

  static func checkRaster() {
    let webp = try! Data(contentsOf: URL(filePath: "../prototype/page1.webp"))
    precondition(StripPicture(encoded(StripPicture(webp)!.original))!.raster == nil, "Only WebP is drawn in one go")
    var held = (0..<3).map { _ in StripPicture(webp)! }
    precondition(held.allSatisfy { $0.raster?.image.width == $0.original.width && $0.raster?.image.height == $0.original.height })
    // A fourth is still drawn, a tile at a time.
    precondition(StripPicture(webp)!.raster == nil)
    held.removeLast()
    precondition(StripPicture(webp)!.raster != nil)
    print("At most three WebP strips are held decoded, and the rest are drawn in tiles")
  }

  static func encoded(_ image: CGImage, type: String = "public.png") -> Data {
    let bytes = NSMutableData()
    let file = CGImageDestinationCreateWithData(bytes, type as CFString, 1, nil)!
    CGImageDestinationAddImage(file, image, nil)
    precondition(CGImageDestinationFinalize(file))
    return bytes as Data
  }

  static func checkCaching() {
    precondition(StripCache.cost(width: 1024, height: 8192, depth: 8) == StripCache.limit)
    precondition(StripCache.cost(width: 1024, height: 8193, depth: 8) == nil)
    precondition(StripCache.cost(width: 1, height: Int.max, depth: 8) == nil)
    precondition(StripCache.cost(width: Int.max, height: 1, depth: 8) == nil)
    precondition(StripCache.cost(width: 1, height: 1, depth: 16) == nil)
    precondition(StripCache.cost(width: 17, height: 1, depth: 8) == 128)

    func gray(_ height: Int, depth: Int = 8) -> CGImage {
      CGContext(data: nil, width: 1024, height: height, bitsPerComponent: depth,
                bytesPerRow: 0, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: 0)!.makeImage()!
    }
    let cache = StripCache()
    func uncached(_ bytes: Data) {
      let page = StripPicture(bytes, cache: cache)!
      precondition(page.image === page.original)
    }
    uncached(encoded(gray(32), type: "public.jpeg"))
    uncached(encoded(gray(32, depth: 16)))
    uncached(encoded(gray(8193)))
    let half = encoded(gray(4096))
    let first = StripPicture(half, cache: cache)!
    precondition(first.image !== first.original)
    do {
      let second = StripPicture(half, cache: cache)!
      precondition(second.image !== second.original)
      withExtendedLifetime(second) { uncached(half) }
    }
    let next = StripPicture(half, cache: cache)!
    precondition(next.image !== next.original)
    cache.setPressure(true)
    precondition(first.image === first.original && next.image === next.original)
    uncached(half)
    cache.setPressure(false)
    let resumed = StripPicture(half, cache: cache)!
    precondition(resumed.image !== resumed.original)
    print("PNG budget, page release, pressure and uncached fallbacks passed")
  }
}
