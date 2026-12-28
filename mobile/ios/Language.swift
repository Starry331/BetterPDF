// SPDX-License-Identifier: AGPL-3.0-only
import SwiftUI

private let englishWords: [String:String] = resource("en") ?? [:]
var inEnglish: Bool {UserDefaults.standard.bool(forKey:"interfaceEnglish")}
func ui(_ source: String) -> String {
  guard inEnglish else { return source }
  return englishWords[source] ?? source
}

struct LanguageSwitch: View {
  @AppStorage("interfaceEnglish") var english=false
  var body: some View {
    Picker("Language",selection:$english) {
      Text("简体中文").tag(false)
      Text("English").tag(true)
    }.pickerStyle(.segmented).accessibilityIdentifier("interface-language")
  }
}
