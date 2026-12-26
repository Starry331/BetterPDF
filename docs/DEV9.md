# Better PDF dev.9 · verification

[English](#english) · [简体中文](#简体中文)

## English

Development preview, tested December 25–26, 2026. All tests used synthetic documents. The [desktop source](https://github.com/Starry331/BetterPDF/commit/16d24b3a80c4be385de05f75a0c0637b4ec21ba3) is identical on macOS and Windows. The release tag adds the two mobile clients' changes, packaging and documentation.

| Target | Actual test environment | Result |
| --- | --- | --- |
| macOS 14+, Apple Silicon | Mounted DMG on Apple Silicon | 151 PDF and 18 Office checks passed. Checked 3,887 runtime files, app icon, Finder layout and local signature. The Mac workflow job was cancelled remotely. Local tests passed |
| Windows 11, x64 | [Windows Server 2022 runner](https://github.com/Starry331/BetterPDF/actions/runs/51807658810) | Installed the EXE in a Unicode path, verified 9,138 runtime files, 151 PDF, 18 Office and 16 installation and workload checks |
| Android 10+, ARM64 | Android 15 emulator | Signed APK digest matched installed base. Checked 37 menu entries and 37 processing paths separately, cancellation, document creation, edits and reopen. One archival sample passed veraPDF |
| iOS/iPadOS 18+, ARM64 | iPhone 17 Pro simulator | 101 checks, 37 tool entries, 30 UI output checks and four PDF/A-2b samples verified by veraPDF. The device archive passed structural checks only. Re-signing and provisioning are required |

Desktop columns include output, preview, cancellation, cleanup and existing-file tests. Android menu tests stop at the picker, then the test package invokes the installed processing code separately. The iOS column distinguishes the result screen from operations checked in the simulator engine. Each row describes sample coverage, not a guarantee for other inputs.

| Tool | macOS | Windows | Android | iPhone simulator |
| --- | --- | --- | --- | --- |
| 合并 PDF · `merge` | Pass | Pass | Menu + engine | Menu + engine |
| 拆分 PDF · `split` | Pass | Pass | Menu + engine | Result screen |
| 旋转页面 · `rotate` | Pass | Pass | Menu + engine | Result screen |
| 提取页面 · `extract` | Pass | Pass | Menu + engine | Result screen |
| 删除页面 · `delete` | Pass | Pass | Menu + engine | Result screen |
| 整理页面 · `reorder` | Pass | Pass | Menu + engine | Result screen |
| 调整尺寸 · `resize` | Pass | Pass | Menu + engine | Result screen |
| 裁剪页面 · `crop` | Pass | Pass | Menu + engine | Result screen |
| PDF 转 Word · `to_docx` | Pass | Pass | Menu + engine | Result screen |
| PDF 转 PPT · `to_pptx` | Pass | Pass | Menu + engine | Result screen |
| PDF 转 Excel · `to_xlsx` | Pass | Pass | Menu + engine | Result screen |
| PDF 转图片 · `to_images` | Pass | Pass | Menu + engine | Result screen |
| PDF 转 PDF/A · `to_pdfa` | Pass | Pass | Menu + engine | Result screen |
| PDF 转 TXT · `to_txt` | Pass | Pass | Menu + engine | Result screen |
| 转 Markdown · `to_md` | Pass | Pass | Menu + engine | Result screen |
| PDF 转 EPUB · `to_epub` | Pass | Pass | Menu + engine | Result screen |
| Word 转 PDF · `word_pdf` | Pass | Pass | Menu + engine | Result screen |
| PPT 转 PDF · `ppt_pdf` | Pass | Pass | Menu + engine | Result screen |
| Excel 转 PDF · `excel_pdf` | Pass | Pass | Menu + engine | Result screen |
| 图片转 PDF · `images_pdf` | Pass | Pass | Menu + engine | Result screen |
| EPUB 转 PDF · `epub_pdf` | Pass | Pass | Menu + engine | Result screen |
| CAJ 转 PDF · `caj_pdf` | Pass | Pass | Menu + engine | Result screen |
| 文件转 PDF · `file_pdf` | Pass | Pass | Menu + engine | Result screen |
| 文件转图片 · `file_images` | Pass | Pass | Menu + engine | Result screen |
| 压缩 PDF · `compress` | Pass | Pass | Menu + engine | Result screen |
| 文字识别 OCR · `ocr` | Pass | Pass | Menu + engine | Result screen |
| 修复 PDF · `repair` | Pass | Pass | Menu + engine | Result screen |
| 转黑白 · `grayscale` | Pass | Pass | Menu + engine | Result screen |
| 添加水印 · `watermark` | Pass | Pass | Menu + engine | Menu + engine |
| 移除水印 · `remove_watermark` | Pass | Pass | Menu + engine | Result screen |
| 加密 PDF · `protect` | Pass | Pass | Menu + engine | Menu + engine |
| 解锁 PDF · `unlock` | Pass | Pass | Menu + engine | Menu + engine |
| 栅格化 · `rasterize` | Pass | Pass | Menu + engine | Result screen |
| 压平 PDF · `flatten` | Pass | Pass | Menu + engine | Result screen |

### Editing, storage and limits

- Mobile tests included PDF search, highlights, notes and fields, Chinese line replacement, image edits and undo, creating and reopening DOCX and XLSX files, Word paragraph formatting, worksheet range search and formatting. The shared image test compared the other page before and after changing the image. The mounted Mac app converted Android-created Word and Excel files to PDF with the expected Chinese text.
- Mac and each mobile client hosted and joined over loopback. The Android test used temporary emulator port forwarding. Separate-device LAN and two-hour mobile stress tests remain open.
- Mac bundle file sizes totaled 592,581,389 bytes. The Windows runner reported 909,520,910 installed bytes, excluding system WebView2. Actual mobile installed sizes, system runtime growth and temporary peaks are unmeasured. Package checksums are in SHA256SUMS.txt.
- The DMG is locally signed without notarization, the EXE lacks a publisher signature and the APK uses a development key. The iOS device IPA contains no provisioning profile. Use your own valid signing identity. No Windows 11 PC or physical phone was used for this preview.
- Mobile clients use Chinese UI, a single active document, substitute fonts for horizontal PDF text edits, and modern Office formats. Review line spacing, images and charts after reflow. Older DOC/XLS/PPT formats require desktop. Save a copy before closing. The mobile dependency audit reported withdrawn versions of pin-project-lite, serde, serde_core and serde_derive in the lockfile, with no vulnerability finding in that run.

## 简体中文

本轮使用合成样本。Mac 直接从挂载的 DMG 测试，Windows 在 Server 2022 环境安装后测试，分别通过 151 项 PDF、18 项 Office 检查。Windows 另通过 16 项安装与负载检查。GitHub 上的 Mac 源码检查被取消，已在本机复测。

表格每行对应一个工具。Android 在模拟器上逐项打开菜单至系统选择器，再独立检查处理结果。iPhone 17 Pro 模拟器检查 37 个入口，其中 30 项到达导出页，其余操作由引擎测试覆盖。两端还检查了搜索、批注、表单、文字高亮、正文修改、图片编辑、Word 段落和表格录入。Mac 成功读取 Android 新建的两种文档，并在 PDF 中提取到原中文。

这是开发预览。iOS 真机 IPA 需要重新签名，未在真机安装。Windows 11 实机、手机真机、跨设备局域网和移动端两小时压力测试仍待验证。移动端暂不支持旧版 Office 文件，PDF 文字编辑限可分离的横排文字行。请导出副本后再离开。
