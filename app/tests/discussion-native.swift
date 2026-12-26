import FerryDoor
import Foundation
enum Device { static func reach(_ url: URL) -> Bool { true } }
@main struct Test {
  static func main() async throws {
    let root=CommandLine.arguments[1]
    let folder=URL(fileURLWithPath: root + "/Talk")
    let opened = ferry_open(root+"/Books",root+"/Private","Local")
    defer { ferry_free(opened) }
    let owner=ferry_ask("group","{\"name\":\"Owls\"}")
    defer { ferry_free(owner) }
    let parsed=try JSONSerialization.jsonObject(with: Data(String(cString: owner!).utf8)) as! [String:Any]
    let key=parsed["group"] as! String
    let bridge=LocalDiscussions()
    do {
      _ = try await bridge.perform("attach",group:key,told:"",chosen:folder)
      fatalError("unverified group accepted")
    } catch {}
    let rules = ferry_ask("rules","{\"group\":\"\(key)\",\"discussion\":\"\(root)/Talk\",\"preset\":\"lively\"}")
    defer { ferry_free(rules) }
    print(try await bridge.perform("attach",group:key,told:"",chosen:folder))
    let release=String(repeating:"a",count:64)
    let saved = try await bridge.perform("comment",group:key,told:"{\"release\":\"\(release)\",\"discussion\":\"\(root)/Other\",\"name\":\"Wren\",\"say\":\"Test\"}",chosen:nil)
    let data = try JSONSerialization.jsonObject(with: Data(saved.utf8)) as! [String:String]
    let reply = try await bridge.perform("comments",group:key,told:"{\"release\":\"\(release)\"}",chosen:nil)
    precondition(reply.contains("Test"))
    _ = try await bridge.perform("respond",group:key,told:"{\"release\":\"\(release)\",\"comment\":\"\(data["id"]!)\",\"action\":\"retract\"}",chosen:nil)
    let removed = try await bridge.perform("comments",group:key,told:"{\"release\":\"\(release)\"}",chosen:nil)
    precondition(!removed.contains("Test"))
    let link=folder.appendingPathComponent("blocked.comment")
    try FileManager.default.createSymbolicLink(at:link,withDestinationURL:folder)
    do {
      _ = try await bridge.perform("comments",group:key,told:"{\"release\":\"\(release)\"}",chosen:nil)
      fatalError("Symbolic link accepted")
    } catch {}
    try FileManager.default.removeItem(at:link)
    let moved = URL(fileURLWithPath:root+"/Old")
    try FileManager.default.moveItem(at:folder,to:moved)
    try FileManager.default.createDirectory(at:folder,withIntermediateDirectories:false)
    for file in try FileManager.default.contentsOfDirectory(at:moved,includingPropertiesForKeys:nil) {
      try FileManager.default.copyItem(at:file,to:folder.appendingPathComponent(file.lastPathComponent))
    }
    do {
      _ = try await bridge.perform("comments",group:key,told:"{\"release\":\"\(release)\"}",chosen:nil)
      fatalError("Replaced directory accepted")
    } catch {}
    print("Signed group verified, post shown, retraction respected.")
  }
}
