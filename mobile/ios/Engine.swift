import Foundation

typealias Payload = [String: Any]

struct Problem: LocalizedError {
  let message: String
  var errorDescription: String? { message }
  init(_ text: String) { message = text }
}

// Called only on a background queue. Paths originate from the native picker.
func request(_ body: Payload) throws -> Payload {
  var input = body
  let root = URL.applicationSupportDirectory.appending(path: "Recovery", directoryHint: .isDirectory)
  input["recoveryRoot"] = root.path
  if !FileManager.default.fileExists(atPath: root.path) {
    try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
  }
  var local = root
  var flags = URLResourceValues()
  flags.isExcludedFromBackup = true
  try local.setResourceValues(flags)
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
