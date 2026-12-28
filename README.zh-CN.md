# Better PDF

[English](README.md) · **简体中文**

**[macOS · Apple Silicon](https://github.com/Starry331/BetterPDF/releases/download/v1.0.3/BPDF-1.0.3-macOS-arm64.dmg)** · **[Windows · x64](https://github.com/Starry331/BetterPDF/releases/download/v1.0.3/BPDF-1.0.3-Windows-x64-setup.exe)** · **[Android · ARM64](https://github.com/Starry331/BetterPDF/releases/download/v1.0.3/BPDF-1.0.3-android-arm64.apk)** · **[iOS · 需自行签名](https://github.com/Starry331/BetterPDF/releases/download/v1.0.3/BPDF-1.0.3-iOS-resign.ipa)**

[1.0.3 下载与校验值](https://github.com/Starry331/BetterPDF/releases/tag/v1.0.3) · [更新说明与性能目标](docs/UPDATE-1.0.3.md#简体中文) · [iOS 签名](docs/IOS.md#简体中文) · [Android 安装](docs/ANDROID.md#简体中文)

### macOS 首次安装 · Apple 芯片，macOS 14 及以上

1. 从 [GitHub 发布页](https://github.com/Starry331/BetterPDF/releases/latest)下载 DMG。BPDF 采用本地签名，未经 Apple 公证。请先确认下载来源，并用 **SHA256SUMS.txt** 核对 DMG 的 SHA-256 校验值。
2. 退出旧版，打开 DMG，把 **BPDF 拖到「应用程序」**，再从「应用程序」双击 BPDF。
3. 如果系统提示无法验证开发者，先关闭提示。仅在确认信任此副本后，进入 ** → 系统设置 → 隐私与安全 → 安全性**，找到 BPDF，点 **「仍要打开」**。部分系统先显示「打开」。按提示验证身份并确认打开。
4. 按钮在尝试打开后约一小时内可用。看不到时，再从「应用程序」打开一次 BPDF，返回上述位置查看。受管理的 Mac 请联系管理员。

校验不符、提示应用已损坏或检测到恶意软件时，请停止安装。无需关闭系统安全保护。[Apple 官方说明](https://support.apple.com/zh-cn/guide/mac-help/mh40616/mac)

## 使用说明

**1.0.3 更新**　连续编辑 Word 段落，查看本机占用并管理缓存与草稿。手机新增英文界面和系统打印。

四端各有 40 个工具入口。 首次打开会显示三步引导。试着搜索「减小体积」「扫描件」或「xlsx」。桌面端的查找文字、文字批注、填写表单也能在工具页直接找到。

桌面端打开「偏好设置 → 个性化主题」，iOS 首页点「主题」，Android 首页点「个性化主题」。可选黑、白、灰、米黄和[六套风景](docs/UPDATE-1.0.2.md#gallery)，支持自定义强调色和日夜切换。主题只改变工作区，PDF 页面和导出文件保持原色。首页可重看新手教程。

手机端可在引导或「我的 → 设置」切换中英文界面。旧版 Office 文件、更多输入格式和批量任务请使用桌面端。手机转换 Office 会重新排版，请核对结果并在关闭前导出副本。局域网协作断线后，可用仍有效的原邀请重新加入并核对待确认修改。

**安装与验证**　Mac 使用本地签名，未经 Apple 公证。Windows 安装程序未签名，Android 使用开发签名，iOS 需自行签名并嵌入有效描述文件。详见[检查结果、提速数据及限制](docs/UPDATE-1.0.3.md#简体中文)。

## 页面和批注新工具

下面三项工具均导出副本。

| 工具 | 用法 |
|---|---|
| 插入空白页 | 桌面端指定页码，手机端先翻到目标页。在该页之后插入一张与可见区域尺寸和方向相同的空白页。 |
| 添加页码 | 从 1 开始，在页脚居中添加可打印的页码批注。请预留页脚空间。重复执行会更新 BPDF 的编号，原先印在正文里的数字会保留。 |
| 清除笔记与高亮 | 桌面端可选页并预览影响数量，手机端处理整份副本。保留手绘、表单和已压平的标记。此工具不能用于隐私脱敏。 |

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
- `src-tauri/src/jobs.rs` 负责桌面文档处理，另有三个工具入口直达阅读器。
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
