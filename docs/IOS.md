# iOS / iPadOS development

[English](#english) · [简体中文](#简体中文)

## English

**No iOS app or IPA is released yet.** Desktop dev.7 hardening and acceptance come first. The mobile target is iPhone and iPad on iOS/iPadOS 18+, with all existing PDF tools, reading/editing, Office compatibility editing and LAN collaboration retained locally. The intended distribution is source plus an IPA requiring the recipient's valid signing configuration.

### Implemented foundation

Cancellation registration and bounded foreground-priority scheduling now live in the `bpdf-core` Rust crate. The desktop app uses this same crate. It has no Tauri, subprocess, networking or file-access dependency. Its four behavioral tests pass on the Mac host, and type checks pass for `aarch64-apple-ios` and `aarch64-apple-ios-sim`. These checks do not link or run an iOS application.

Run the read-only environment check from the repository root:

```sh
python3 scripts/check-ios-environment.py
```

It checks full Xcode, device/simulator SDKs, Rust targets, CMake and Ninja. It does not download tools, select Xcode or modify signing settings. On the current development machine, the Rust targets and native build tools are installed; full Xcode and both iOS SDKs are missing. Install and launch Xcode, install its iOS platform components, then select its Developer directory or set `DEVELOPER_DIR` for the build process.

### Not implemented or verified yet

- iOS application entry point, native bridges and responsive iPhone/iPad workspace.
- iOS library builds and integration for MuPDF, qpdf, Tesseract, Ghostscript and LibreOfficeKit. Desktop executables are not mobile runtime components.
- File import/export authorization, system printing/sharing, lifecycle checkpoints and resource-pressure handling.
- iOS LAN permission handling, interoperability, signing, offline installation and device acceptance.

No capability is considered delivered merely because its desktop button exists. The full tool matrix requires successful outputs, rejection/cancellation cases and independent result checks before a mobile release. Native-library crashes cannot be contained by a worker thread; in-process iOS processing must not be presented as desktop process isolation.

### Release gates

Full native functionality must be bundled, with pinned sources and licenses. Test on a lower-memory supported device and a ProMotion device, including two-hour mixed workloads, background interruptions, storage exhaustion, crash recovery and Mac/Windows interoperability. Report package/installed/temp sizes and physical-device frame times. Credentials stay in the keychain or build configuration, never in source control. GitHub IPA downloads cannot be installed without valid signing.

## 简体中文

**目前没有发布 iOS 应用或 IPA。** 按已确认顺序，先完成桌面 dev.7 加固与验收，再开发支持 iOS/iPadOS 18+ 的 iPhone、iPad 完整功能版。保留所有 PDF 工具、阅读编辑、Office 兼容编辑和局域网协作，全部本地运行。

本轮已把取消和有界调度抽成桌面实际使用的共享 Rust 核心，4 项行为测试通过，真机及 Apple Silicon 模拟器目标类型检查通过。这不等于应用编译、链接或真机运行通过。

运行 `python3 scripts/check-ios-environment.py` 可检查构建前提。当前已安装 Rust iOS 目标及构建工具，仍缺完整 Xcode 和 iOS SDK。原生处理库移植、移动界面、文件授权、生命周期、协作与实机验收均未完成。

只有完整功能和实机验证通过后才提供源码及供自行签名的 IPA；不会将桌面可执行程序、空功能按钮或模拟测试作为移动版交付，也不承诺锁屏后永久在线。
