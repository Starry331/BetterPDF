# Better PDF 1.0 candidate

[English](#english) · [简体中文](#简体中文)

## English

Choose **Searchable PDF** and select a PDF, PNG or JPEG. For Chinese documents, choose the matching script when known. Automatic recognition can mix simplified and traditional glyphs. After export, open the new PDF to search or copy text. For an editable document, use **PDF to Word** on the scan. The OCR output retains a page image with a text layer. Check small print, numbers and tables before relying on the result.

Use **Fuzzy search** in the reader to ignore spacing, hyphens and full-width ASCII differences. The matcher allows one edit from four Latin characters or three Chinese characters, and two from nine characters. Shorter terms require a normalized exact match. The limit is 63 normalized characters. Fuzzy results show the matching line and navigate to its page. Exact search remains the default.

### Validation

- The mounted Apple Silicon DMG passed 161 engine and 18 Office cases. The browser checks covered 34 desktop dialogs in both languages and all seven recognition selectors.
- The iPhone 17 Pro simulator and Android 15 ARM64 emulator recognized standalone PNG and JPEG text. Both passed automatic Traditional Chinese recognition and script-specific checks for searchable PDFs and editable Word text. Checks reopen the output, run qpdf, extract PDF text independently, and read the actual Word XML. Synthetic samples cannot establish an accuracy rate for arbitrary photos or handwriting.
- Each mobile simulator hosted and joined a session with the Mac over loopback. A separate 1,000-page, 201,734,734-byte test covered cancellation, rendering, snapshot transfer and original-file integrity. Search stopped 0.81 ms after the signal in that run.
- Windows shares the desktop changes and awaits a Windows run. Device signing, physical phone and network tests, extended load testing and clean desktop installs remain open. This candidate has no public release tag.

### Measurements

Apple M5, macOS 27.3.1, optimized builds of the mobile library on the same host. Compared against dev.9 commit `ddd0f171ebc06131858e48937ead97657fdf250a`. Each search run opens a fresh document and checks the last-page hit through the public request bridge. One warm-up and 11 timed samples per document size. The search fixtures are synthetic text PDFs, separate from the 200 MB stress input. LAN tests use 12 loopback exchanges on a three-page PDF. These measurements exclude UI event delivery and real Wi-Fi latency.

| Median | dev.9 | Candidate | Ratio |
|---|---:|---:|---:|
| Find last page, 100 pages | 251.75 ms | 2.21 ms | 114× |
| Open and find, 100 pages | 252.31 ms | 2.74 ms | 92× |
| Find last page, 1,000 pages | 4118.73 ms | 14.44 ms | 285× |
| Open and find, 1,000 pages | 4119.42 ms | 15.08 ms | 273× |
| First render, 100 pages | 11.67 ms | 11.60 ms | 1.01× |
| Add a note, 100 pages | 1.71 ms | 1.71 ms | 1.00× |
| Unchanged TLS sync | 46.69 ms | 0.066 ms | 707× |
| Submit a note and receive the updated PDF | 47.95 ms | 5.00 ms | 9.58× |

The 60× target for general processing and collaborative edits remains open. [Input hashes, medians and tail samples](verification/v1-benchmarks.json).

After preparing the desktop runtime and the [mobile host library](IOS.md) and fetching the dev.9 tag, run the following on macOS.

```sh
python3 scripts/benchmark-v1.py
python3 scripts/benchmark-v1.py --pages 1000
python3 scripts/benchmark-v1.py --lan
python3 scripts/ios-simulator.py --ui
python3 scripts/check-android.py emulator-5554
```

The mobile checks require the dedicated iPhone 17 Pro simulator, the Android test emulator, a built preview APK and local validation tools. Run the iOS checks first to generate synthetic Android fixtures.

## 简体中文

打开 **文字识别 OCR**，选 PDF、PNG 或 JPEG。已知中文类型时，建议直接选简体或繁体。自动识别可能混用简繁字形。生成新 PDF 后可以搜索、复制文字。需要编辑时可用 **PDF 转 Word**。OCR 会保留页面图像并增加文字层。数字、小字和表格需要核对。

阅读器默认精确查找。开启 **模糊查找** 后，空格、连字符及全半角英文差异会被忽略。四个英文字母或三个汉字起可容忍一处增删改，九个字符起允许两处。更短的词按标准化后的文字匹配，最长 63 个字符。结果可跳转到对应页面。

### 验证范围

- macOS 从 DMG 只读挂载运行，161 项引擎用例和 18 项 Office 用例通过。中英文各检查 34 个工具窗口及 7 个识别语言选择器。
- iPhone 17 Pro 模拟器及 Android 15 ARM64 模拟器通过独立 PNG、JPEG、繁体自动识别、简繁体扫描件转可搜索 PDF 与可编辑 Word 测试。除重新打开文件查找外，还独立检查 PDF 结构、文字层和 Word 正文。测试使用合成样本，无法推断日常拍照和手写文字的识别率。
- 两个移动端分别与 Mac 在本机回环网络上互换协作主持方。另用 1,000 页、约 202 MB 的文件测试取消、渲染、快照传输和原件校验，这次查找在发出取消信号后 0.81 毫秒结束。
- [上表](#measurements)是 Apple M5 上运行移动核心与 dev.9 原始代码的同机对比。100 页和 1,000 页文本样本首次查找分别约快 114 倍和 285 倍。协作提交批注并收回完整文档约快 9.58 倍，常规处理和协作编辑尚未达到 60 倍目标。
- Windows 共用桌面实现，尚待 Windows 运行验证。真机签名安装、真实局域网、长时间压力测试及干净系统安装仍待验收。当前为本地候选版。
