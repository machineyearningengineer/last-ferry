import AppKit
import Security

/// A newer Ferry was put where this one was opened from. What's open carries on as it is until you say.
@MainActor final class Renewal {
  static let shared = Renewal()
  private let out = AsyncStream<Bool>.makeStream(bufferingPolicy: .bufferingNewest(1))
  private var first: Data?, watch: (any DispatchSourceFileSystemObject)?, looking = false, told = false

  /// Says true once, when a different build is there and all of it has arrived.
  func stream() -> AsyncStream<Bool> {
    guard first == nil else { return out.stream }
    Task {
      first = await Self.build(whole: false)
      // Something with no signature has nothing to compare.
      guard first != nil else { return }
      listen()
      for await _ in NotificationCenter.default.notifications(named: NSApplication.didBecomeActiveNotification) { look() }
    }
    return out.stream
  }
  /// Installers move the old app aside or write over it, and either one touches its folder.
  private func listen() {
    watch?.cancel()
    watch = nil
    let file = Darwin.open(Bundle.main.bundlePath, O_EVTONLY)
    guard file >= 0 else { return }
    let source = DispatchSource.makeFileSystemObjectSource(fileDescriptor: file, eventMask: [.rename, .delete, .write], queue: .main)
    source.setEventHandler { MainActor.assumeIsolated { Renewal.shared.look() } }
    source.setCancelHandler { close(file) }
    source.resume()
    watch = source
  }
  private func look() {
    guard !told, !looking else { return }
    looking = true
    Task {
      defer { looking = false }
      // A big app takes a moment to copy. After that, coming back to Ferry looks again.
      for _ in 0..<15 {
        try? await Task.sleep(for: .seconds(1))
        if let now = await Self.build(whole: false), now == first { break }
        guard await Self.build(whole: true) != nil else { continue }
        told = true
        watch?.cancel()
        out.continuation.yield(true)
        return
      }
      listen()
    }
  }
  /// What the signature of the app on disk says it is, which no two builds share. `whole` also checks that every file is there.
  private nonisolated static func build(whole: Bool) async -> Data? {
    let app = Bundle.main.bundleURL
    return await Task.detached(priority: .utility) {
      var code: SecStaticCode?, about: CFDictionary?
      guard SecStaticCodeCreateWithPath(app as CFURL, [], &code) == errSecSuccess, let code,
            !whole || SecStaticCodeCheckValidity(code, SecCSFlags(rawValue: kSecCSCheckNestedCode), nil) == errSecSuccess,
            SecCodeCopySigningInformation(code, [], &about) == errSecSuccess else { return nil }
      return (about as? [String: Any])?[kSecCodeInfoUnique as String] as? Data
    }.value
  }
  /// Quits the way ⌘Q does, and opens what's there now once this one has gone. If it doesn't quit, nothing opens.
  func restart() -> Bool {
    let next = Process()
    next.executableURL = URL(filePath: "/bin/sh")
    next.arguments = ["-c", "n=0; while kill -0 \"$1\" 2>/dev/null; do n=$((n+1)); [ $n -lt 300 ] || exit 1; sleep 0.05; done; exec /usr/bin/open \"$2\"", "ferry", "\(ProcessInfo.processInfo.processIdentifier)", Bundle.main.bundlePath]
    guard (try? next.run()) != nil else { return false }
    NSApp.terminate(nil)
    return true
  }
}
