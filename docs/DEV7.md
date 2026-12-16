# dev.7 hardening — work in progress

[English](#english) · [简体中文](#简体中文)

## English

[dev.7-mac.1](https://github.com/Starry331/BetterPDF/releases/tag/v0.1.0-dev.7-mac.1) is an Apple Silicon preview. Windows remains on dev.6 while a PowerPoint import timeout is under investigation. The joint release still requires both platforms to pass the checks below.

Implemented in the current candidate:

- A bundled Rust parser worker for Office parsing/editing, CAJ and conversion reconstruction, with staged output publication. Release builds use unwinding so parser panics are confined to the worker.
- Default-deny macOS worker rules; Windows AppContainer launch with no network capabilities, task-specific file grants and Job Object process limits. Isolation failures return errors rather than running unrestricted.
- Immutable document snapshots and serialized edit commits, cancellation on document closure, revision-aware frontend request sharing and bounded caches.
- Backend limits of two render operations and one text operation; foreground pages take priority over queued thumbnails. Heavy conversion jobs retain their single-worker queue.
- Opaque, revocable preview-image tokens. The WebView no longer receives general cache-directory access. Registered image handles remain bound to their original file if the path is replaced.
- LAN connection shutdown, bounded admission/authentication tracking, separate TLS handshake/request/transfer deadlines, retained pending operation IDs, and optional revision-cached snapshot checksums. Invitation version remains 1.
- Windows printing split into an isolated PDF renderer and a small system-print broker that accepts bounded raw BGR pixels only. The broker no longer links MuPDF or receives document passwords.

### Local evidence — 2026-12-06

- 61 Rust checks passed, including the native isolation, collaboration and raw print-render checks.
- 73 PDF integration checks passed, including all compression presets.
- Office integration checks passed, including DOC/XLS/PPT compatibility and editable DOCX/XLSX/PPTX round trips.
- RustSec reported no vulnerability entries, but maintenance notices, a yanked `pin-project-lite` version and a `glib` soundness notice remain under review. `glib` is absent from the Mac/Windows target dependency trees. The production npm audit reported zero advisories.
- Workflow actions are pinned to commit SHAs and the Rust toolchain to 1.95.0. Native-component audit remains pending.
- 32 frontend tests passed; Svelte/TypeScript reported no errors or warnings; production frontend build passed.
- Windows isolation/printing Rust modules passed cross-target type checking. **This does not establish Windows runtime correctness.**
- Bundled macOS runtime inventory: approximately 576.48 MB. This excludes the application shell and is not the final installed-size report.

### Remaining release gates

Windows AppContainer execution and compatibility, junction/loader-injection negative tests, print-spool cancellation and physical printing; complete backend file-selection authorization; remaining snapshot/lock and temporary-space budgets; UI surfacing of legacy collaboration and retained conflict drafts; actual dev.6/new-version interoperability in both directions; remaining dependency notices and native-component audit; clean offline installations on the target systems; two-hour mixed pressure testing and fault injection; dev.6 performance comparisons and physical high-refresh frame-time measurements. Preview protocol behavior still needs desktop UI verification on both platforms.

Windows CI is supplementary evidence and cannot replace the user's Windows 11 machine. Hardware-only checks stay pending until run. No final release size, performance target or full-security completion is claimed here.

## 简体中文

[dev.7-mac.1](https://github.com/Starry331/BetterPDF/releases/tag/v0.1.0-dev.7-mac.1) 已单独提供 Apple Silicon 开发预览。Windows 仍提供 dev.6，新版 PowerPoint 转换超时正在排查。双平台联合发布仍需通过下列验收。

本轮已接入隔离解析工作程序、Windows AppContainer、macOS 默认拒绝规则、文档快照与取消、后端并发限制、受控预览图像、协作连接与超时管理，以及 Windows PDF 渲染和系统打印分离。

本机已通过 61 项 Rust 检查、73 项 PDF 集成检查、Office 集成检查和 32 项前端测试。Windows 代码通过交叉类型检查，但不能据此认定 Windows 实际运行已通过。内置 Mac 运行库约 576.48 MB，不等于最终安装占用。

仍需完成 Windows 隔离与打印实测、文件选择授权、剩余资源预算与锁优化、协作兼容/草稿界面、dev.6 双向互连、依赖审计、干净系统离线安装、两小时压力与故障注入测试、性能对比和高刷设备实测。缺少的实机证据会明确保留待验收，不用模拟结果替代。
