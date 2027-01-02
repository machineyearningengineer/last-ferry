import AppKit
import FerryDoor
import Security

/// Why Ferry can't restart, in the engine's words.
private struct CantRestart: Decodable, LocalizedError {
  let error: String
  var errorDescription: String? { error }
}

/// A newer Ferry was put where this one was opened from. What's open carries on as it is until you say.
@MainActor final class Renewal {
  static let shared = Renewal()
  private let out = AsyncStream<Bool>.makeStream(bufferingPolicy: .bufferingNewest(1))
  private var first: Data?, watch: (any DispatchSourceFileSystemObject)?, looking = false, told = false

  /// Says true once, when a different build is there and all of it has arrived.
  func stream() -> AsyncStream<Bool> {
    guard first == nil else { return out.stream }
    Task {
      // One that was fetched and never opened is offered again.
      if await Self.waits() { out.continuation.yield(true) }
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
  /// A new version that doesn't start twice has to make way for the one before it. Nothing is opened, and it's over before
  /// anybody sees a window.
  static func begin() {
    // Quitting before there's a window says nothing about a new version, so that start isn't held against it. This can't
    // wait its turn with everything else, because there's no later.
    _ = NotificationCenter.default.addObserver(forName: NSApplication.willTerminateNotification, object: nil, queue: nil) { _ in
      ferry_ask("update-quit", "{}").map { ferry_free($0) }
    }
    // What you chose about updates is written down beside Ferry's own things, and so is where this app was. One that was
    // moved finds what was waiting beside it there.
    let note = Device.home.deletingLastPathComponent().appending(path: "ferry-update").path(percentEncoded: false)
    guard let told = try? String(decoding: JSONEncoder().encode(["note": note]), as: UTF8.self),
          let answer = ferry_ask("update-begin", told) else { return }
    defer { ferry_free(answer) }
    if String(cString: answer) == "true" { exit(0) }
  }
  /// What you left is in the window, so this version works.
  static func ready() { Task { _ = await ask("update-ready") } }
  /// Fetches the newest and checks it. Then it only needs a restart, and the same notice offers one.
  static func take(_ told: String) async -> String {
    let answer = await ask("update-take", told)
    if answer.hasPrefix(#"{"waiting""#) { shared.out.continuation.yield(true) }
    return answer
  }
  /// Another channel may not take what's waiting, and then there's nothing to restart into.
  static func follow(_ told: String) async -> String {
    let answer = await ask("update-channel", told)
    let waits = await waits()
    shared.out.continuation.yield(shared.told || waits)
    return answer
  }
  private static func waits() async -> Bool { await ask("update-state").contains(#""waiting":""#) }
  private static func ask(_ name: String, _ told: String = "{}") async -> String { await FerryModule.say { ferry_ask(name, told) } }
  /// Quits the way ⌘Q does, and opens what's there now once this one has gone. If it doesn't quit, nothing opens.
  func restart() async throws -> Bool {
    // A version Ferry fetched itself has a helper, which also puts this one back if that doesn't start.
    let answer = await Self.ask("update-restart")
    if let why = try? JSONDecoder().decode(CantRestart.self, from: Data(answer.utf8)) {
      // One that was damaged is gone by now, and there's nothing to restart into.
      let waits = await Self.waits()
      out.continuation.yield(told || waits)
      throw why
    }
    if answer == "true" {
      NSApp.terminate(nil)
      return true
    }
    let next = Process()
    next.executableURL = URL(filePath: "/bin/sh")
    next.arguments = ["-c", "n=0; while kill -0 \"$1\" 2>/dev/null; do n=$((n+1)); [ $n -lt 300 ] || exit 1; sleep 0.05; done; exec /usr/bin/open \"$2\"", "ferry", "\(ProcessInfo.processInfo.processIdentifier)", Bundle.main.bundlePath]
    guard (try? next.run()) != nil else { return false }
    NSApp.terminate(nil)
    return true
  }
}
