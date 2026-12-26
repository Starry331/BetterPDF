# Better PDF 1.0.0 · Product report

[English](#english) · [简体中文](#简体中文) · [Downloads and checksums](https://github.com/Starry331/BetterPDF/releases/tag/v1.0.0) · [Performance](V1-PERFORMANCE.md)

## English

The four builds share [source d3a59a0](https://github.com/Starry331/BetterPDF/tree/d3a59a048fc042884b045c7ab550b69a1abcd060). Release documentation and the Windows staging workflow were updated afterward. Package sizes below count bytes downloaded, excluding any system runtime already present.

| Target | File | Bytes | Installation |
|---|---|---:|---|
| macOS 14+ Apple Silicon | DMG | 255,748,665 | Drag BPDF to Applications. Local signature, no notarization |
| Windows 11 x64 | EXE | 536,989,415 | Unsigned NSIS installer with offline WebView2 setup |
| iOS / iPadOS 18+ ARM64 | IPA | 39,299,707 | [Provision and sign first](IOS.md) |
| Android 10+ ARM64 | APK | 38,936,566 | [Development signature](ANDROID.md) |

The Mac application files total 591,305,169 bytes excluding symlinks. The iOS app payload is 59,195,293 bytes. Clean install footprints, additional system runtimes and peak temporary storage were not measured for these builds.

### Workflows

- Open a PDF, navigate and annotate it, fill supported fields, or edit text and distinct images. Use the default exact search for identifiers. Fuzzy search normalizes spaces, hyphens and full-width ASCII and tolerates limited edits up to 63 normalized characters.
- Select **Searchable PDF** for PNG, JPEG or scanned PDFs. Choose English, Simplified or Traditional Chinese as appropriate. OCR adds a searchable layer over the page image. For editable output, use PDF to Word and review numbers, tables and line breaks.
- Desktop includes 34 tools for organizing, converting, optimizing and protecting files. Compression offers five presets. The mobile UI is in Simplified Chinese and supports DOCX paragraphs, XLSX cells and formulas, PPTX text and individual PDF objects. Use desktop for DOC, XLS and PPT. Complex layouts may reflow.
- Recovery covers applied edits. Export the recovered copy before leaving. Unsubmitted typing, discarded sessions and unsaved files outside the workspace are outside this guarantee. Recovery files can contain private document data.

### LAN collaboration and recovery

Share PDFs only with trusted participants. Guests receive a document copy. Keep the invitation private. The host validates revisions and retains the latest 1,024 operation IDs for deduplication. Peers pin the invited TLS certificate. Compatible peers stream a SHA-256 digest with a new revision and verify it before adopting the temporary snapshot. Older peers can use the earlier protocol.

Each guest keeps one unconfirmed operation per room. The client encrypts the operation, its ID and base revision with AES-256-GCM and stages it on disk before sending. Rejoin the active room with the same valid invitation to retry after interruption. A different invitation cannot recover that draft. A confirmed conflict requires manual review. Copy any recoverable text before submitting a replacement. This mechanism does not encrypt every workspace file, keep a document history or merge offline edits automatically.

### Scope of delivery

Checked package filenames, byte counts and SHA-256 against release assets. [Windows build](https://github.com/Starry331/BetterPDF/actions/runs/51946798569) ran in package-only mode. No fresh application tests, performance benchmarks, clean installations, hardware validation, long stress runs or independent security review were performed. [Earlier candidate checks](V1-CANDIDATE.md) used different artifacts. Real-world CAJ/HN compatibility and full third-party source review remain open.

## 简体中文

四端程序基于同一提交 `d3a59a0` 构建。上表列出下载字节数。Mac 应用内普通文件合计约 591.31 MB，iOS 应用内容约 59.20 MB。各端实际安装占用、额外运行时及临时空间峰值未测。Mac 未公证，Windows 未签名，Android 使用开发签名，iOS 需自行签名并嵌入有效描述文件。

### 日常处理

- 桌面提供 34 项整理、转换、优化与保护工具。压缩有无损、大、中、小、极小五档。手机支持编辑 DOCX 段落、XLSX 单元格与公式、PPTX 文本及部分 PDF 对象。旧版 Office 输入请用桌面端。
- 纯图片或扫描件可通过“文字识别 OCR”生成可搜索 PDF。支持 PNG、JPEG、PDF 以及简体中文、繁体中文和英文。要改正文可转 Word，再核对数字、表格和换行。识别文字层不会直接改写原图。
- 查编号请用精确查找。模糊查找可忽略空格、连字符和全半角英文差异，接受有限错字，最多 63 个标准化字符。
- 自动保存覆盖已应用的修改。中断后选择“恢复自动保存”，离开前导出副本。未提交输入和主动放弃的内容不保证恢复。恢复文件可能包含正文，请保护好本机账户。

### 多人协作

仅向可信成员发送邀请，加入者会取得共享 PDF 副本。客户端核对邀请中的 TLS 证书。新旧端协商传输方式，双方支持时边发边计算新修订的摘要，接收端核对大小和摘要后再接管临时文件。主持端检查修订，记录最近 1,024 个操作 ID 用于去重。

每个房间在加入端保留一条待确认操作。发送前用 AES-256-GCM 加密保存内容、操作 ID 和基础修订。掉线后用仍有效的原邀请重新加入，系统沿用原操作 ID 重试。遇到冲突先核对最新文档并另存可恢复的文字，再提交新修改。新提交会替换该条草稿。换邀请无法打开旧草稿。此保护仅覆盖待确认操作，不提供全工作区加密、永久历史或离线自动合并。

### 交付范围

已核对四端构建产物、文件大小和 SHA-256。Windows 使用仅打包流程。本轮未运行功能回归、性能基准、真机安装、长时间压力测试或独立安全审计。历史候选版记录不能作为本批安装包的验收结果。真实 CAJ/HN 样本兼容性及第三方源码材料仍需复核。
