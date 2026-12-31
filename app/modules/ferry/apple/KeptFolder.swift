import Foundation
import os

/// A folder somebody chose once, that Ferry can still open after it's been closed.
struct KeptFolder: Sendable {
  private let at: URL
  private let using = OSAllocatedUnfairLock<URL?>(initialState: nil)
  /// What was kept before the last choice, until the app closes.
  private let before = OSAllocatedUnfairLock<Data?>(initialState: nil)

  init(_ at: URL) { self.at = at }
  var chosen: Bool { FileManager.default.fileExists(atPath: at.path(percentEncoded: false)) }
  /// Says whether it could be kept.
  func keep(_ folder: URL) -> Bool {
    guard Device.reach(folder) else { return false }
    defer { folder.stopAccessingSecurityScopedResource() }
    guard let raw = try? folder.bookmarkData() else { return false }
    let was = try? Data(contentsOf: at)
    guard (try? raw.write(to: at, options: .atomic)) != nil else { return false }
    before.withLock { $0 = was }
    return true
  }
  /// The one before the last choice again, or none if there wasn't one.
  func back() -> Bool {
    guard let was = before.withLock({ $0 }) else { return forget() }
    return (try? was.write(to: at, options: .atomic)) != nil
  }
  /// Where it is now.
  func open() -> URL? {
    var old = false
    guard let raw = try? Data(contentsOf: at), let folder = try? URL(resolvingBookmarkData: raw, bookmarkDataIsStale: &old) else { return nil }
    // Once for as long as the app runs, because every start needs a stop.
    let mine = using.withLock { now in
      if now == folder { return true }
      now?.stopAccessingSecurityScopedResource()
      now = Device.reach(folder) ? folder : nil
      return now != nil
    }
    guard mine else { return nil }
    if old, let fresh = try? folder.bookmarkData() { try? fresh.write(to: at, options: .atomic) }
    return folder
  }
  func forget() -> Bool {
    do { try FileManager.default.removeItem(at: at) }
    catch CocoaError.fileNoSuchFile { return true }
    catch { return false }
    return true
  }
}
