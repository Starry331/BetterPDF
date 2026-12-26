import Foundation

typealias Payload = [String: Any]

struct Problem: LocalizedError {
  let message: String
  var errorDescription: String? { message }
  init(_ text: String) { message = text }
}

// Avoid updating filesystem attributes on every render and idle LAN poll.
// Initialization failures are retryable after storage becomes available.
private final class RecoveryLocation: @unchecked Sendable {
  static let shared = RecoveryLocation()
  private let lock = NSLock()
  private var prepared: String?
  func path() throws -> String {
    lock.lock()
    defer { lock.unlock() }
    if let prepared { return prepared }
    var root = URL.applicationSupportDirectory.appending(path: "Recovery", directoryHint: .isDirectory)
    try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
    let attrs = try root.resourceValues(forKeys: [.isSymbolicLinkKey,.isDirectoryKey])
    guard attrs.isDirectory == true, attrs.isSymbolicLink != true else {
      throw Problem("无法安全打开自动保存目录")
    }
    var flags = URLResourceValues()
    flags.isExcludedFromBackup = true
    try root.setResourceValues(flags)
    prepared = root.path
    return root.path
  }
}

// Called only on a background queue. Paths originate from the native picker.
func request(_ body: Payload) throws -> Payload {
  var input = body
  input["recoveryRoot"] = try RecoveryLocation.shared.path()
  if input["requestId"] == nil { input["requestId"] = UUID().uuidString }
  let raw = try JSONSerialization.data(withJSONObject: input)
  guard let result = String(decoding: raw, as: UTF8.self).withCString({ bpdf_request($0) }) else {
    throw Problem("无法读取结果")
  }
  defer { bpdf_free(result) }
  guard
    let response = try JSONSerialization.jsonObject(with: Data(String(cString: result).utf8))
      as? Payload
  else {
    throw Problem("文档处理失败")
  }
  if let failure = response["error"] as? String { throw Problem(failure) }
  return response
}

func next(_ document: Payload, _ operation: String, _ params: Payload = [:]) -> Payload {
  var cmd = params
  cmd["op"] = operation
  cmd["documentId"] = document["documentId"]
  cmd["revision"] = document["revision"]
  return cmd
}
