# Better PDF dev.10

[English](#english) · [简体中文](#简体中文)

## English

### Recover work and prepare scans

After an applied PDF or Office edit, BPDF keeps the last committed version in private local storage. Recovery does not write over your original. On desktop, use **Autosaved on this device** on Home to save a recovered copy under a new name. On Android use **恢复自动保存** on Home. On iPhone use **＋ → 恢复自动保存**. Export the copy before deliberately closing it. Choosing to discard removes the session copy. A crash before you apply a change can still lose the open input field.

On desktop, choose **Extract pages** or **Reorder pages**. On mobile, use **整理页面**. Extract odd or even pages, reverse a stack, or interleave a two-pass scan. Interleave expects the fronts in order followed by the backs in reverse. For a source ordered 1, 3, 5, 6, 4, 2 the output reads 1 through 6. Check the page order before replacing a scan.

LAN peers that both support connection reuse keep a bounded TLS session. A transport retry uses the original operation ID. Older peers retain the single-request protocol. The foreground clients retry with backoff. Keep the document open while a submission is pending. Unacknowledged submissions stay in memory. Recovery covers committed documents only. It cannot reconnect to a room that the host has ended.

### Measurements

Medians from optimized Rust builds on one Apple Silicon Mac. All files were synthetic. The 60× goal remains open for general processing and edits.

| Operation | Comparison | dev.10 | Speedup |
| --- | ---: | ---: | ---: |
| Find a phrase on page 100, fresh document, 7 runs | 247.00 ms | 4.71 ms | 52.4× |
| Check an unchanged revision, 12 exchanges | 50.05 ms | 0.057 ms | 872× |
| Submit a note and receive the complete three-page PDF, 12 exchanges | 45.08 ms | 5.22 ms | 8.6× |

Search compares the previous per-page algorithm and the single-open scan in the same mobile library. Each run starts with an empty document cache. LAN timings compare the dev.9 and dev.10 protocols over loopback after initial connection. They exclude the UI polling interval, network distance, page display, and physical device overhead. Real device response times remain unmeasured.

The 1,000-page file contains 64 images and occupies 201,734,734 bytes. The mobile core on Mac transferred the initial snapshot over loopback in 1.57 s. The median of 12 renders was 19.65 ms. One interrupted search returned cancellation within 1 ms of the signal. The guest rendered the last page after disconnection and the source SHA-256 stayed unchanged. The separate reconnect test interrupted a live connection before acknowledgement, retried the same operation and checked the revision, the recovered contents and preservation of an offline edit.

To reproduce, prepare the test fixtures and host libraries with the mobile build scripts. Run the following from the project root on macOS.

```sh
python3 scripts/large-stress-fixture.py
export BPDF_MUPDF_ROOT="$PWD/work/mobile-build/mupdf-1.28.6-source"
export BPDF_MUPDF_LIB="$BPDF_MUPDF_ROOT/build/host-ocr"
export TESSDATA_PREFIX="$PWD/src-tauri/resources/runtime/tessdata"
cargo test --locked --release --manifest-path mobile/Cargo.toml --test performance --test lan_benchmark -- --ignored --nocapture --test-threads=1
cargo test --locked --manifest-path src-tauri/Cargo.toml --bin bpdf lan_roundtrip -- --ignored
```

### Platform checks

Both [desktop builds](https://github.com/Starry331/BetterPDF/commit/d7cc75c86ca74af5ce48c4c8b64160126d78fd1b) used the same source. [Mobile changes and additional tests](https://github.com/Starry331/BetterPDF/commit/ae6ccfbf5f4fd337775e2038553b508341df3542) followed. The desktop package identifiers retain 0.1.0 for compatibility.

| Target | Verification |
| --- | --- |
| macOS Apple Silicon | Read-only DMG, 3,887 runtime files, 151 PDF checks, 18 Office checks, app icon, Finder layout and ad hoc signature. The matching app also passed eight page order tests. The bundle contains 591,255,110 bytes of files. |
| Windows x64 | Installed in a Unicode path on a [Windows Server 2022 runner](https://github.com/Starry331/BetterPDF/actions/runs/51901173532). 9,138 runtime files, 151 PDF tests, 18 Office tests and 16 installation and workload tests passed. Installed size 909,608,974 bytes excluding system WebView2. |
| Android ARM64 | Android 15 emulator. Installed APK digest, 37 menu entries, 37 processing paths, OCR export and veraPDF checks. |
| iPhone | iPhone 17 Pro simulator. 109 checks, 37 menu entries, 30 result screens and four independent veraPDF 2b checks. |

The mobile checks include a suspended editing session, reopening DOCX and XLSX, inspecting recovered PDF annotations, and reading the actual page numbers after the scan operations. Both mobile clients and Mac exchanged annotations in both hosting roles over loopback. Mac converted documents created by the Android app.

Mobile apps support modern Office files with limited layout fidelity. Legacy Office input requires desktop. The Mac package is locally signed and unnotarized. Windows uses an unsigned installer. Android uses a development key. iOS requires re-signing and provisioning. Windows 11 hardware, iPad layout, physical phones, cross-device LAN, two-hour mobile endurance, actual mobile installed space and peak temporary space remain unverified.

### 34 tools

The Android menu check opens the picker. Engine checks run separately. An iOS result screen records a completed UI export. Each desktop tool has successful processing and separate preview, cancellation and output protection checks.

| Tool | Mac | Windows | Android | iPhone simulator |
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

## 简体中文

**自动保存**只保留每个会话最近一次已经应用的修改，原件保持不变。意外退出后，电脑在主页选择本机自动保存副本并另存，Android 在主页点“恢复自动保存”，iPhone 点“＋ → 恢复自动保存”。明确放弃并关闭会删除副本。未提交的输入框草稿、尚未收到确认的协作操作不保证在进程结束后恢复。

**整理扫描件**支持提取奇数页、偶数页、倒序和双面交错。电脑从“提取页面”或“整理页面”进入，手机从“整理页面”进入。先顺序扫正面，再倒序扫背面，交错后即可恢复阅读顺序。

**断网保护**会保留当前文档和会话内待确认操作。双方支持时复用连接，重试沿用相同操作编号。请在收到确认前保持文档打开。主持人结束房间后无法自动恢复原会话。

**60 倍仍是整体目标。** 在同一台 Mac 上，移动核心首次搜索 100 页文件末页的耗时中位数从 247 毫秒降至 4.71 毫秒，约快 52 倍。同机回环连接下，无变更检查约快 872 倍，提交批注并接收三页 PDF 约快 8.6 倍。以上未计入界面轮询、无线网络和手机显示时间。1,000 页大文件测试通过了搜索取消、断开连接后读取末页和原件校验。

上表按工具列出验证范围。Android 模拟器与 iPhone 17 Pro 模拟器都检查了 37 个入口。iPhone 通过 109 项检查，30 项进入结果界面。两端均验证了恢复 Word、Excel 和 PDF 批注，并与 Mac 互换主持角色。iOS 真机需自行签名，移动端旧版 Office 格式仍需电脑处理。Windows 11 真机、手机真机、iPad、跨设备局域网和两小时移动端压力测试尚未验收。
