import AppKit

extension NSEvent {
  /// What was pressed, written the way `screens/keys.contract` writes it. Shift is already in a letter or a mark.
  var chord: String {
    let raw = charactersIgnoringModifiers ?? ""
    let named: String? = switch specialKey {
    case .leftArrow: "ArrowLeft"
    case .rightArrow: "ArrowRight"
    case .upArrow: "ArrowUp"
    case .downArrow: "ArrowDown"
    case .pageUp: "PageUp"
    case .pageDown: "PageDown"
    case .home: "Home"
    case .end: "End"
    case .carriageReturn, .enter: "Enter"
    default: raw == "\r" || raw == "\u{3}" ? "Enter" : raw == "\u{1B}" ? "Escape" : raw == " " ? "Space" : nil
    }
    let held = modifierFlags.intersection([.command, .control, .option, .shift]), command = held.contains(.command)
    var out = ""
    if held.contains(.control) { out += "Control+" }
    if held.contains(.option) { out += "Alt+" }
    if command { out += "Meta+" }
    if held.contains(.shift), named != nil || command { out += "Shift+" }
    return out + (named ?? (command ? raw.lowercased() : raw))
  }
}
