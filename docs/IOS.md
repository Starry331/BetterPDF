# iOS / iPadOS development

[English](#english) · [简体中文](#简体中文)

## English

**No iOS app or IPA is released yet.** Desktop dev.7 hardening and acceptance come first. The mobile target is iPhone and iPad on iOS/iPadOS 18+, with all existing PDF tools, reading/editing, Office compatibility editing and LAN collaboration retained locally. The intended distribution is source plus an IPA requiring the recipient's valid signing configuration.

The dev.8 workspace adds grouped tool menus, document search, phrase highlights, undo and redo, formatted DOCX paragraphs and an XLSX sheet grid with formula editing. On 2026-12-25 the iPhone 17 Pro simulator ran 93 engine checks and two UI tests covering the picker and tool entries. See the [Android preview](ANDROID.md) for the other mobile client.

### Local engine lab

The SwiftUI test client in `mobile/ios` links Rust and the pinned MuPDF C library. It shares the desktop Office, CAJ, export and invitation-pinned TLS code. It is a simulator harness for the native engines. The planned shared Tauri and Svelte production interface is still pending. See the [per-tool results](verification/2026-12-18-tools.md).

Use full Xcode, both Apple Rust targets, the local desktop test runtime, and the checksum-matched MuPDF source archive from `scripts/native-sources.json` in `work/runtime-sources/`. The UI test uses a dedicated simulator and generated documents. Boot a single iPhone 17 Pro named `BPDF · iPhone 17 Pro`.

```sh
python3 scripts/check-ios-environment.py
python3 scripts/mobile-engine.py host
python3 scripts/ios-simulator.py --ui
```

The final command builds and installs the lab, runs the data and Mac loopback checks, then tests the file picker and individual tool cards. Use `--verify` instead for data and loopback checks alone. No signing credentials or personal files are required. The native bridge is private to this client. It accepts picker paths and must not be registered as a general web command.

### Outstanding work

- The lab uses a single active document. Export a copy before closing it. There is no durable background recovery or production mobile release.
- The iPhone 17 Pro simulator covers 34 tool entries plus search, notes and forms. The lab uses MuPDF to create a new archival page tree with an sRGB output intent. Four PDF/A-2b samples passed veraPDF. Install the validation CLI at `work/verapdf/install/verapdf` before running the tests to repeat these independent checks.
- DOCX, PPTX and XLSX use local text and cell reflow. Slide text starts on a fresh page, wide sheets are split into five-column groups and formulas appear as expressions. Review pagination, illustrations and charts. Legacy Office input and desktop layout fidelity still need a mobile Office engine. Native qpdf, Ghostscript, LibreOfficeKit and font integration remain open.
- Verify real device permissions, printing, memory budgets, cancellation during native calls and interoperability across separate devices. A native library can crash the app even when running on a background thread.

### Release gates

Full native functionality must be bundled, with pinned sources and licenses. Test on a lower-memory supported device and a ProMotion device, including two-hour mixed workloads, background interruptions, storage exhaustion, crash recovery and Mac/Windows interoperability. Report package/installed/temp sizes and physical-device frame times. Credentials stay in the keychain or build configuration, never in source control. GitHub IPA downloads cannot be installed without valid signing.

## 简体中文

dev.8 新增分级工具菜单、全文查找、按词高亮、撤销重做、Word 段落格式和 Excel 工作表网格及公式编辑。2026-12-25 在 iPhone 17 Pro 模拟器上通过 93 项引擎检查和两组界面测试。另见 [Android 预览](ANDROID.md)。

**尚未发布 iOS 应用或 IPA。** 当前通过 SwiftUI 验证程序测试原生引擎，正式的 Tauri 与 Svelte 共享界面仍待完成。已在 iOS 27.3 的 iPhone 17 Pro 模拟器上检查工具选择、文档处理和 Mac 双向批注，详见[逐项报告](verification/2026-12-18-tools.md)。当前为单文档工作区，关闭前需导出副本。五档压缩、扫描页自动识别、调整页面尺寸和独立水印已做模拟器测试。已检查 34 个工具入口和 3 个阅读编辑入口。4 份 PDF/A-2b 样本通过 veraPDF。现代 Office 转 PDF 按正文和单元格重排，公式显示为表达式，需复核分页、图片与图表。旧版 Office 输入仍待实现。

完整 Xcode、iOS SDK、Rust 目标、桌面测试运行库以及校验过的 MuPDF 源码就绪后，启动名为 `BPDF · iPhone 17 Pro` 的专用模拟器，按上方命令测试。测试仅使用生成的样本。移动端原生组件、后台恢复、打印、跨设备协作及真机性能仍需验证。完成全部验收后再提供需自行有效签名的 IPA。
