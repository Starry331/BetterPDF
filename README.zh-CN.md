# Better PDF

[English](README.md) · **简体中文**

**[macOS 14+ · Apple Silicon](https://github.com/Starry331/BetterPDF/releases/download/v0.1.0-dev.7-mac.2/BPDF-dev.7-mac.2-arm64.dmg)** · **[Windows 11 · x64](https://github.com/Starry331/BetterPDF/releases/download/v0.1.0-dev.6/BPDF_0.1.0_x64-setup.exe)** · [所有版本](https://github.com/Starry331/BetterPDF/releases)

本次 [Mac 开发预览](https://github.com/Starry331/BetterPDF/releases/tag/v0.1.0-dev.7-mac.2) 提供五档压缩、扫描页自动识别和 Word 排版优化。打开 DMG，将 BPDF 拖入“应用程序”。本版本采用本地签名，未经 Apple 公证。Windows 新版仍在验收，下载暂为 dev.6。

[逐项检查报告](https://github.com/Starry331/BetterPDF/blob/codex/dev7-hardening/docs/verification/2026-12-18-tools.md) · [开发版源码](https://github.com/Starry331/BetterPDF/tree/codex/dev8-mobile)

**[Android 10+ · ARM64 APK](https://github.com/Starry331/BetterPDF/releases/download/v0.1.0-dev.8-android.1/BPDF-dev.8-android-arm64.apk)** · [Android 构建与验证](https://github.com/Starry331/BetterPDF/blob/codex/dev8-mobile/docs/ANDROID.md)

[iPhone 和 iPad 开发进度](https://github.com/Starry331/BetterPDF/blob/codex/dev8-mobile/docs/IOS.md) · 暂无可下载的 IPA。

本地 PDF 阅读、编辑与转换桌面应用。Tauri 2 / Svelte 5 / TypeScript / Rust，原生 MuPDF 渲染，AGPL-3.0-only。

**当前是开发版本，尚未达到完整首版发布标准。** 34 个工具已接入实际处理流程，并在本机生成和检查输出；这不等于所有格式、排版、损坏文件和平台均已验收。详见 [当前验证状态](docs/STATUS.md)。

两端安装包均内置全部运行引擎、OCR 模型和字体，无需另外下载组件。应用安装占用约 **macOS 601 MB / Windows 914 MB**。Windows 包含 WebView2 离线安装程序；新增系统运行时占用另计，尚待干净系统实测。详见 [压力测试报告](docs/PRESSURE_TESTS.md)。

## 安全与可靠性

文档处理进程与阅读窗口分离。局域网协作使用邀请证书固定的 TLS、消息大小限制、连接时限与冲突检查。已验证的防护及平台限制见 [安全检查报告](docs/SECURITY_REVIEW.md)。

## 开发

构建机需要 Node.js、Rust、Xcode command line tools（macOS）或 MSVC build tools（Windows）。终端位于项目目录：

```sh
npm ci
npm run check
cargo check --manifest-path src-tauri/Cargo.toml
npm run desktop
```

PDF 引擎组件必须预先放入 `src-tauri/resources/runtime`。应用不会下载缺失组件或调用用户机器上其他安装的转换软件。运行组件不提交到源码仓库；本机开发包使用 macOS arm64 组件。

macOS 组装脚本从固定版本、经 SHA-256 校验的源码构建 MuPDF、qpdf、Ghostscript、Tesseract 和 Leptonica；需要 CMake、make 和 Xcode 构建工具。用 `BPDF_OFFICE_SOURCE` 指定独立 headless LibreOffice `.app` 来源后运行 `npm run prepare:runtime`。原生组件可单独通过 `python3 scripts/build-native-macos.py --install` 重建。LibreOffice、OCR 模型及字体的完整来源和分发材料仍待补齐，当前不能作为首版供应链验收完成的依据。

```sh
cargo build --manifest-path src-tauri/Cargo.toml --bin bpdf-cli
npm run test:engine
npm test
npm run bundle:dev
```

`bundle:dev` 生成本机开发 `.app`，不是已签名公证的发行包。正式入口 `npm run bundle` 先检查发布证据。macOS 14 的兼容性必须检查所有 Mach-O 文件，不能只修改应用声明的系统版本：

```sh
python3 scripts/audit-macos.py src-tauri/target/release/bundle/macos/BPDF.app --report work/app-audit.json --strict
```

## 代码分工

- `src/`：阅读工作区、工具参数、任务与编辑面板。
- `src-tauri/src/documents.rs`：文档快照、撤销重做、另存和渲染缓存。
- `src-tauri/src/engine.rs`：私有请求文件、进程隔离、取消和超时。
- `src-tauri/src/jobs.rs`：34 个工具的处理管线。
- `src-tauri/src/export.rs`：共享版面到 DOCX/PPTX/XLSX/EPUB/Markdown。
- `src-tauri/src/caj.rs`：有界 CAJ/HN 解析。
- `native/reader.c`：MuPDF C 渲染接口及独立进程入口。
- `src-tauri/resources/engine/worker.js`：可信 MuJS 处理脚本；不执行文档 JavaScript。
- `tests/`：实际文件生成、转换及重新打开验证。

## 使用约定

处理默认另存，已有路径会拒绝覆盖。文件密码仅经私有临时文件传给引擎，不放入进程命令行。转换及 OCR 使用单重型任务队列，默认不上传文档；显式开启局域网协作后，仅将共享副本发送给持有邀请码的局域网成员。正文修改删除原文字内容后写入新内容；图片资源按页面复制，图片移动不修改其他页面。

应用的输出仍应由用户核对，尤其是复杂表格、阅读顺序、字体替换和 CAJ。工具报告转换警告；未知格式返回明确错误。macOS 打印调用系统 PDF 查看器；Windows 使用原生打印进程，实体打印机验证仍待完成。

## 许可

项目代码见 [LICENSE](LICENSE)。第三方组件仍遵守各自许可。开发运行组件内保留已收集的许可证，正式发行必须补齐完整对应源代码、补丁、构建材料和所有字体/模型的许可清单。见 [第三方组件](docs/THIRD_PARTY.md)。

## 局域网协作（开发功能）

从侧栏“协作”主持当前文档副本，或粘贴邀请码加入。指定本机局域网 IPv4 地址；双方需要运行带完整运行组件的 BPDF。使用 TLS 和邀请证书验证，主持端统一提交修改，冲突时明确提示重新选择内容。跨 macOS/Windows 的网络实现共用 Rust 代码，但 Windows 实机验收尚未完成。详见状态说明中的限制。

```sh
cargo test --manifest-path src-tauri/Cargo.toml lan_roundtrip -- --ignored
python3 scripts/stress-check.py
```
