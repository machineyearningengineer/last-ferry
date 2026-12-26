import CoreGraphics
import Foundation

@main struct CheckTiles {
  static func main() {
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
    let image = original.makeImage()!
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
}
