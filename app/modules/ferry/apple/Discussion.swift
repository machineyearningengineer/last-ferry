import Darwin
import ExactAppModules
import FerryDoor
import Foundation
import UniformTypeIdentifiers
import struct ExactModules.CallContext

extension FerryModule {
  func discussion(context: CallContext, args: LocalFerry_DiscussionArgs) async throws -> String {
    var chosen: URL?
    if args.action == "attach" {
      chosen = try await device.choose([.folder], many: false, copy: false) { $0.first }
      if chosen == nil { return "null" }
    }
    return try await discussions.perform(args.action, group: args.group, told: args.told, chosen: chosen)
  }
}

// The folder is a local capability, never an argument supplied by a link or by JavaScript.
// Each operation balances its access. Closing the app forgets the choices.
actor LocalDiscussions {
  private struct Place {
    let folder: URL
    let device: dev_t
    let inode: ino_t
  }
  private var selected: [String: Place] = [:]
  private enum Problem: Error { case unavailable }

  private func localFile(_ url: URL) throws -> stat {
    var info = stat()
    try url.withUnsafeFileSystemRepresentation { path in
      guard let path, lstat(path, &info) == 0, info.st_flags & UInt32(SF_DATALESS) == 0,
            info.st_mode & S_IFMT != S_IFLNK else { throw Problem.unavailable }
    }
    return info
  }

  func perform(_ action: String, group: String, told: String, chosen: URL?) throws -> String {
    guard let folder = chosen ?? selected[group]?.folder, folder.isFileURL, Device.reach(folder) else {
      throw Problem.unavailable
    }
    defer { folder.stopAccessingSecurityScopedResource() }
    let identity = try localFile(folder)
    let values = try folder.resourceValues(forKeys: [.isDirectoryKey, .isSymbolicLinkKey, .isUbiquitousItemKey, .volumeIsLocalKey])
    guard values.isDirectory == true, values.isSymbolicLink != true, values.volumeIsLocal == true,
          values.isUbiquitousItem != true,
          selected[group].map({ $0.device == identity.st_dev && $0.inode == identity.st_ino }) ?? (selected.count < 16 && action == "attach")
    else { throw Problem.unavailable }

    // Never materialise a cloud placeholder to open or refresh a conversation.
    let files = try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: [.isUbiquitousItemKey])
    for file in files where ["comment", "decision", "icloud"].contains(file.pathExtension) {
      _ = try localFile(file)
      let attrs = try file.resourceValues(forKeys: [.isUbiquitousItemKey, .isRegularFileKey, .isSymbolicLinkKey])
      guard file.pathExtension != "icloud", attrs.isRegularFile == true, attrs.isSymbolicLink != true,
            attrs.isUbiquitousItem != true else { throw Problem.unavailable }
    }
    var body: [String: Any] = [:]
    let command: String
    switch action {
    case "attach":
      command = "rules"
    case "comments", "comment", "respond":
      guard chosen == nil, let input = try JSONSerialization.jsonObject(with: Data(told.utf8)) as? [String: Any] else {
        throw Problem.unavailable
      }
      command = action
      let fields = ["release", "name", "say", "page", "comment", "action", "series", "top"]
      body = input.filter { fields.contains($0.key) }
    default: throw Problem.unavailable
    }
    body["discussion"] = folder.path(percentEncoded: false)
    body["group"] = group
    let request = String(decoding: try JSONSerialization.data(withJSONObject: body), as: UTF8.self)
    guard let raw = ferry_ask(command, request) else { throw Problem.unavailable }
    defer { ferry_free(raw) }
    let response = String(cString: raw)
    guard let result = try JSONSerialization.jsonObject(with: Data(response.utf8)) as? [String: Any],
          result["error"] == nil else { throw Problem.unavailable }
    if action != "attach" { return response }
    // Empty folders have no proof they belong to the supplied community.
    guard result["latest"] is String else { throw Problem.unavailable }
    selected[group] = Place(folder: folder, device: identity.st_dev, inode: identity.st_ino)
    return String(decoding: try JSONEncoder().encode(folder.lastPathComponent), as: UTF8.self)
  }
}
