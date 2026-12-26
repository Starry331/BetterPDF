# Better PDF

[English](README.md) · **简体中文**

**[macOS · Apple Silicon](https://github.com/Starry331/BetterPDF/releases/download/v1.0.0/BPDF-1.0.0-macOS-arm64.dmg)** · **[Windows · x64](https://github.com/Starry331/BetterPDF/releases/download/v1.0.0/BPDF-1.0.0-Windows-x64-setup.exe)** · **[Android · ARM64](https://github.com/Starry331/BetterPDF/releases/download/v1.0.0/BPDF-1.0.0-android-arm64.apk)** · **[iOS · 需自行签名](https://github.com/Starry331/BetterPDF/releases/download/v1.0.0/BPDF-1.0.0-iOS-resign.ipa)**

[1.0.0 下载和校验值](https://github.com/Starry331/BetterPDF/releases/tag/v1.0.0) · [产品报告](docs/V1-PRODUCT.md#简体中文) · [提速报告](docs/V1-PERFORMANCE.md#简体中文) · [iOS 签名](docs/IOS.md#简体中文) · [Android 安装](docs/ANDROID.md#简体中文)

**1.0.0** 支持从 PNG、JPEG 和扫描 PDF 识别文字，在阅读器中模糊查找。局域网协作会在本机加密保存每个房间最近一条待确认操作。使用原来仍有效的邀请重新加入后可重试。遇到冲突请先核对并另存草稿，提交新修改会替换旧草稿。

桌面版提供 34 项本地处理工具，包含五档压缩、OCR 和 Office 转换。手机端可新建 Word 和 Excel 文件、编辑段落与单元格、修改 PDF 独立横排文字行和图片。旧版 Office 格式请使用桌面端。离开手机工作区前请导出副本。

**安装与验收范围**　Mac 包采用本地签名，未经 Apple 公证。Windows 安装程序未签名。Android 使用开发签名。iOS 必须自行签名并嵌入有效描述文件。本版仅核对构建产物与摘要，未重新执行功能、稳定性和性能测试。[历史候选版记录](docs/V1-CANDIDATE.md#简体中文)不代表这些安装包已通过真机验收。相对 dev.10 的整体 10 倍提速目标尚未证实。

## 安全与可靠性

桌面版的文档处理进程与阅读窗口分离。移动版原生库与应用共用进程。局域网协作使用邀请证书固定的 TLS、消息大小限制、连接时限与冲突检查。已验证的防护及平台限制见 [安全检查报告](docs/SECURITY_REVIEW.md)。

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
