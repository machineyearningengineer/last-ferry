import AppKit

enum SearchKey {
  // Match the character, not a physical key. Some layouts need Shift to type a slash.
  nonisolated static func accepts(_ text: String?, _ flags: NSEvent.ModifierFlags, editing: Bool) -> Bool {
    !editing && text == "/" && flags.isDisjoint(with: [.command, .control, .option, .function])
  }
}
