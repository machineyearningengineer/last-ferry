import Foundation
import QuartzCore

#if os(macOS)
  import AppKit
#else
  import UIKit
#endif

/// Our own engine, asked for a picture. It's on this device, so an answer that takes long isn't coming: something like a
/// firewall has hold of it.
nonisolated enum Asked {
  case here(Data)
  /// The engine answered, and it hasn't got this one yet.
  case coming
  case lost
  static func once(_ url: URL, within: TimeInterval = 10) async -> Asked {
    guard let (data, code) = await Post.get(URLRequest(url: url, timeoutInterval: within)) else { return .lost }
    switch code {
    case 200: return .here(data)
    case 404: return .coming
    default: return .lost
    }
  }
  /// Two more goes before giving up, unless there's nothing to wait for.
  static func bytes(_ url: URL) async -> Data? {
    for pause in [300, 1200, 0] {
      switch await once(url) {
      case .here(let data): return data
      case .coming: return nil
      case .lost: if pause == 0 || Task.isCancelled { return nil }
      }
      try? await Task.sleep(for: .milliseconds(pause))
    }
    return nil
  }
}

/// Fetches one picture. An enormous one goes to a file with no name and is read from there, a bit at a time. In memory it
/// would be held twice while it's fetched and once more until it's unpacked, and there are several near the page you're on.
private nonisolated final class Post: NSObject, URLSessionDataDelegate, URLSessionDownloadDelegate, @unchecked Sendable {
  private static let big: Int64 = 8 << 20
  // Only its own task calls it, one call at a time.
  private var held: Data? = Data(), code: Int?, done: CheckedContinuation<(Data, Int)?, Never>?
  // Whoever asked can stop at any time, and it changes to another task when it goes to a file.
  private let lock = NSLock()
  private var now: URLSessionTask?, stopped = false

  static func get(_ request: URLRequest) async -> (Data, Int)? {
    let post = Post()
    return await withTaskCancellationHandler {
      await withCheckedContinuation {
        post.done = $0
        post.run(URLSession.shared.dataTask(with: request))
      }
    } onCancel: { post.stop() }
  }
  private func run(_ task: URLSessionTask) {
    task.delegate = self
    let stopped = lock.withLock {
      now = task
      return self.stopped
    }
    if stopped { task.cancel() }
    task.resume()
  }
  private func stop() {
    let task = lock.withLock {
      stopped = true
      return now
    }
    task?.cancel()
  }
  func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse, completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
    code = (response as? HTTPURLResponse)?.statusCode
    completionHandler(response.expectedContentLength > Self.big ? .becomeDownload : .allow)
  }
  func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didBecome downloadTask: URLSessionDownloadTask) { run(downloadTask) }
  func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) { held?.append(data) }
  // The file is removed as soon as this returns, and what's been mapped can still be read.
  func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didFinishDownloadingTo location: URL) { held = try? Data(contentsOf: location, options: .alwaysMapped) }
  func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
    var all: (Data, Int)?
    if error == nil, let held, let code { all = (held, code) }
    done?.resume(returning: all)
    (done, held) = (nil, nil)
  }
}

/// Stands where a picture should be and isn't: a dashed edge, like everything here that's still ahead, and words if there's
/// room for them. `Lost` in the look is the same thing for a picture a screen draws.
final class LostMark: CALayer {
  static let page = "This page didn’t load.\nTrying again."
  private let edge = CAShapeLayer(), words = CATextLayer()
  init(_ says: String, dark: Bool, scale: CGFloat) {
    super.init()
    let ink = Shade.faint.cg(dark: dark)
    (edge.fillColor, edge.strokeColor, edge.lineWidth, edge.lineDashPattern) = (nil, ink, 2, [6, 4])
    (words.string, words.foregroundColor, words.fontSize, words.contentsScale) = (says, ink, 17, scale)
    (words.alignmentMode, words.isWrapped) = (.center, true)
    #if os(macOS)
      words.font = NSFont.systemFont(ofSize: 17, weight: .medium)
    #else
      words.font = UIFont.systemFont(ofSize: 17, weight: .medium)
    #endif
    addSublayer(edge)
    addSublayer(words)
  }
  override init(layer: Any) { super.init(layer: layer) }
  required init?(coder: NSCoder) { nil }
  override func layoutSublayers() {
    super.layoutSublayers()
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    // A long drawing is taller than the window, so its words are near the top, where you come to them.
    let room = bounds.insetBy(dx: min(16, bounds.width / 20), dy: min(16, bounds.height / 20))
    edge.frame = bounds
    edge.path = room.width > 24 && room.height > 24 ? CGPath(roundedRect: room, cornerWidth: 8, cornerHeight: 8, transform: nil) : nil
    words.isHidden = room.width < 160 || room.height < 100
    let down = min(bounds.height / 2, 320) - 24
    words.frame = CGRect(x: room.minX + 12, y: isGeometryFlipped || contentsAreFlipped() ? down : bounds.height - down - 48, width: max(0, room.width - 24), height: 48)
    CATransaction.commit()
  }
}
