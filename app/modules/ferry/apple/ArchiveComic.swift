// Import only pictures from a reader the public Apple SDKs link. Never extract an archive pathname.
import Darwin
import FerryDoor
import Foundation
import ImageIO
import UniformTypeIdentifiers
import zlib

struct ArchiveComic {
  enum Trouble: LocalizedError {
    case unreadable, solid, large, write
    var errorDescription: String? {
      switch self {
      case .unreadable: "A CBR or CB7 couldn’t be read. Choose an unlocked comic with pictures."
      case .solid: "This device couldn’t open the solid RAR archive. Save a copy as CBZ or a non-solid RAR and try again."
      case .large: "Too much for one import. Try a smaller comic or choose fewer files."
      case .write: "Couldn’t save the comic. Check the space on your device."
      }
    }
  }

  // Shared by the selection, including unsuccessful imports and entries we won't save.
  private var input = 256 * 1024 * 1024
  private var output = 384 * 1024 * 1024
  private var entries = 2000
  private var pages = 500
  private var pixels = 1_200_000_000

  nonisolated mutating func add(_ file: URL, into shelf: URL) throws -> String {
    try Task.checkCancellation()
    let fd = file.withUnsafeFileSystemRepresentation { path in
      path.map { open($0, O_RDONLY | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK) } ?? -1
    }
    guard fd >= 0 else { throw Trouble.unreadable }
    defer { close(fd) }
    var info = stat()
    guard fstat(fd, &info) == 0, info.st_mode & S_IFMT == S_IFREG, info.st_size > 0 else { throw Trouble.unreadable }
    guard info.st_size <= min(input, 128 * 1024 * 1024), pages > 0, entries > 0 else { throw Trouble.large }
    input -= Int(info.st_size)
    var checks = RAR4Checks(fd: fd)
    guard let reader = archive_read_new() else { throw Trouble.unreadable }
    defer { archive_read_free(reader) }
    if file.pathExtension.lowercased() == "cb7" {
      guard archive_read_support_format_7zip(reader) == 0 else { throw Trouble.unreadable }
    } else {
      guard archive_read_support_format_rar(reader) == 0, archive_read_support_format_rar5(reader) == 0 else { throw Trouble.unreadable }
    }
    guard archive_read_open_fd(reader, fd, 64 * 1024) == 0 else { throw Trouble.unreadable }

    let fm = FileManager.default
    try fm.createDirectory(at: shelf, withIntermediateDirectories: true)
    let stage = try fm.url(for: .itemReplacementDirectory, in: .userDomainMask, appropriateFor: shelf, create: true)
    defer { try? fm.removeItem(at: stage) }
    let book = stage.appending(path: "pages", directoryHint: .isDirectory)
    try fm.createDirectory(at: book, withIntermediateDirectories: false, attributes: [.posixPermissions: 0o700])
    var found: [(name: String, path: URL)] = []
    var names = Set<String>()
    var entry: OpaquePointer?
    while true {
      try Task.checkCancellation()
      let status = archive_read_next_header(reader, &entry)
      if status == 1 { break } // ARCHIVE_EOF
      if status != 0 && checks.solid { throw Trouble.solid }
      guard status == 0, let entry, archive_entry_is_encrypted(entry) == 0,
            archive_entry_symlink(entry) == nil, archive_entry_hardlink(entry) == nil,
            let path = archive_entry_pathname_utf8(entry), strnlen(path, 1025) <= 1024,
            let name = String(validatingCString: path), !name.hasPrefix("/"), !name.contains("\\"),
            !name.contains(":"), !name.split(separator: "/").contains(".."), names.insert(name).inserted
      else { throw Trouble.unreadable }
      guard entries > 0 else { throw Trouble.large }
      entries -= 1
      let checksum = try checks.next()
      let type = archive_entry_filetype(entry)
      if type == S_IFDIR && archive_entry_size(entry) == 0 { continue }
      guard type == S_IFREG, archive_entry_size_is_set(entry) != 0 else { throw Trouble.unreadable }
      let size = archive_entry_size(entry)
      guard size >= 0, size <= min(output, 32 * 1024 * 1024) else { throw Trouble.large }
      output -= Int(size)
      try autoreleasepool {
        let data = try contents(reader, Int(size))
        if let checksum, crc(data) != checksum { throw Trouble.unreadable }
        let parts = name.split(separator: "/")
        guard !parts.contains(where: { $0.hasPrefix(".") || $0 == "__MACOSX" }) else { return }
        let ext = (name as NSString).pathExtension.lowercased()
        guard ["jpg", "jpeg", "png", "webp", "avif"].contains(ext) else { return }
        guard pages > 0 else { throw Trouble.large }
        pages -= 1
        let kind = try picture(data, ext)
        let temp = stage.appending(path: "p\(found.count).\(kind)")
        try data.write(to: temp, options: .withoutOverwriting)
        found.append((name, temp))
      }
    }
    guard archive_read_close(reader) == 0, !found.isEmpty else { throw Trouble.unreadable }
    let sorted = found.sorted { a, b in
      let order = a.name.compare(b.name, options: [.numeric, .caseInsensitive], locale: Locale(identifier: "en_US_POSIX"))
      return order == .orderedSame ? a.name < b.name : order == .orderedAscending
    }
    for (n, page) in sorted.enumerated() {
      try Task.checkCancellation()
      let name = String(format: "%04d.", n + 1) + page.path.pathExtension
      try fm.moveItem(at: page.path, to: book.appending(path: name))
    }
    try Task.checkCancellation()
    let base = file.deletingPathExtension().lastPathComponent
    let title = base.hasPrefix(".") || base == "__MACOSX" || base.isEmpty ? "Comic" : base
    for n in 1...99 {
      let name = n == 1 ? title : "\(title) \(n)"
      do {
        try fm.moveItem(at: book, to: shelf.appending(path: name, directoryHint: .isDirectory))
        return name
      } catch CocoaError.fileWriteFileExists { continue }
    }
    throw Trouble.write
  }

  private nonisolated func contents(_ reader: OpaquePointer, _ size: Int) throws -> Data {
    // One extra byte catches an entry larger than it claimed. Consume through EOF so decoder errors surface.
    var data = Data(count: size + 1)
    try data.withUnsafeMutableBytes { (buffer: UnsafeMutableRawBufferPointer) in
      var at = 0
      while true {
        try Task.checkCancellation()
        let n = archive_read_data(reader, buffer.baseAddress!.advanced(by: at), min(65536, buffer.count - at))
        guard n >= 0, at + n <= size else { throw Trouble.unreadable }
        if n == 0 {
          guard at == size else { throw Trouble.unreadable }
          break
        }
        at += n
      }
    }
    data.removeLast()
    return data
  }

  private nonisolated mutating func picture(_ data: Data, _ ext: String) throws -> String {
    let kind = ext == "jpeg" ? "jpg" : ext
    guard let source = CGImageSourceCreateWithData(data as CFData, nil),
          CGImageSourceGetStatus(source) == .statusComplete,
          let type = CGImageSourceGetType(source), UTType(filenameExtension: kind)?.identifier == type as String,
          let info = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
          let wide = info[kCGImagePropertyPixelWidth] as? Int, let tall = info[kCGImagePropertyPixelHeight] as? Int,
          wide > 0, tall > 0 else { throw Trouble.unreadable }
    guard wide <= min(pixels, 100_000_000) / tall else { throw Trouble.large }
    pixels -= wide * tall
    return kind
  }
}

private nonisolated func crc(_ bytes: Data) -> UInt32 {
  bytes.withUnsafeBytes { UInt32(truncatingIfNeeded: crc32(0, $0.bindMemory(to: Bytef.self).baseAddress, uInt($0.count))) }
}

// The system RAR4 decoder can return success for a changed picture. Check the file CRC from each
// classic header ourselves. Read only the headers, at explicit offsets independent of the decoder.
private struct RAR4Checks {
  let fd: Int32
  private var at: Int64 = 0
  private var remaining = 4096
  private(set) var solid = false

  nonisolated init(fd: Int32) {
    self.fd = fd
    var signature = [UInt8](repeating: 0, count: 7)
    if pread(fd, &signature, 7, 0) == 7 && signature == [82, 97, 114, 33, 26, 7, 0] { at = 7 }
  }

  nonisolated mutating func next() throws -> UInt32? {
    guard at != 0 else { return nil }
    while remaining > 0 {
      remaining -= 1
      try Task.checkCancellation()
      var header = [UInt8](repeating: 0, count: 7)
      guard pread(fd, &header, 7, at) == 7 else { throw ArchiveComic.Trouble.unreadable }
      let length = Int(header[5]) + Int(header[6]) * 256
      let flags = Int(header[3]) + Int(header[4]) * 256
      guard length >= 7 else { throw ArchiveComic.Trouble.unreadable }
      var block = Data(count: length)
      let got = block.withUnsafeMutableBytes { pread(fd, $0.baseAddress!, length, at) }
      guard got == length, crc(block.dropFirst(2)) & 65535 == UInt32(header[0]) + 256 * UInt32(header[1])
      else { throw ArchiveComic.Trouble.unreadable }
      func word(_ n: Int) -> UInt32 {
        block.withUnsafeBytes { UInt32(littleEndian: $0.loadUnaligned(fromByteOffset: n, as: UInt32.self)) }
      }
      at += Int64(length)
      if flags & 0x8000 != 0 {
        guard length >= 11 else { throw ArchiveComic.Trouble.unreadable }
        at += Int64(word(7))
      }
      // The classic main header marks solid archives. Let the system try decoding first.
      if header[2] == 0x73 { solid = flags & 0x0008 != 0 }
      if header[2] == 0x74 {
        // This reader accepts one complete, unencrypted volume. The file CRC starts at byte 16.
        guard length >= 32, flags & 0x8007 == 0x8000 else { throw ArchiveComic.Trouble.unreadable }
        return word(16)
      }
    }
    throw ArchiveComic.Trouble.large
  }
}
