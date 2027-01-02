import AppKit
import Carbon.HIToolbox

extension NSEvent {
  /// What was pressed, written the way `screens/keys.contract` writes it. Shift is already in a letter or a mark. Caps Lock
  /// makes a capital without it, and that's still the small letter.
  var chord: String {
    let typed = charactersIgnoringModifiers ?? "", raw = modifierFlags.contains(.shift) ? typed : typed.lowercased()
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
  /// Where a letter is, as `KeyW`, whatever it types. Nothing for any other key, or with anything but Shift held.
  var spot: String {
    guard modifierFlags.isDisjoint(with: [.command, .control, .option]), let n = Self.places.firstIndex(of: Int(keyCode)) else { return "" }
    return (modifierFlags.contains(.shift) ? "Shift+" : "") + "Key" + String(UnicodeScalar(UInt8(65 + n)))
  }
  /// The keys from A to Z on an American keyboard.
  private static let places = [
    kVK_ANSI_A, kVK_ANSI_B, kVK_ANSI_C, kVK_ANSI_D, kVK_ANSI_E, kVK_ANSI_F, kVK_ANSI_G, kVK_ANSI_H, kVK_ANSI_I, kVK_ANSI_J, kVK_ANSI_K, kVK_ANSI_L, kVK_ANSI_M,
    kVK_ANSI_N, kVK_ANSI_O, kVK_ANSI_P, kVK_ANSI_Q, kVK_ANSI_R, kVK_ANSI_S, kVK_ANSI_T, kVK_ANSI_U, kVK_ANSI_V, kVK_ANSI_W, kVK_ANSI_X, kVK_ANSI_Y, kVK_ANSI_Z,
  ]
  /// What each of those types with the keyboard you're using. Nothing, if one of them isn't a single letter.
  @MainActor static var letters: String {
    guard let source = TISCopyCurrentKeyboardLayoutInputSource()?.takeRetainedValue(), let held = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData) else { return "" }
    let data = Unmanaged<CFData>.fromOpaque(held).takeUnretainedValue() as Data
    let all = data.withUnsafeBytes { raw -> [String] in
      guard let layout = raw.bindMemory(to: UCKeyboardLayout.self).baseAddress else { return [] }
      return places.map { place in
        var dead: UInt32 = 0, count = 0, typed = [UniChar](repeating: 0, count: 4)
        UCKeyTranslate(layout, UInt16(place), UInt16(kUCKeyActionDisplay), 0, UInt32(LMGetKbdType()), OptionBits(kUCKeyTranslateNoDeadKeysMask), &dead, 4, &count, &typed)
        return String(utf16CodeUnits: typed, count: count)
      }
    }
    return all.allSatisfy { $0.utf16.count == 1 && $0 != " " } ? all.joined() : ""
  }
}
