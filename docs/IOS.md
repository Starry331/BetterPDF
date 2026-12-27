# Better PDF for iOS and iPadOS · 1.0.2

[English](#english) · [简体中文](#简体中文)

## English

On Home, tap **主题** to preview the ten themes and choose an accent. Search by name, format or purpose. Tap **新手教程** to replay the tour. See [1.0.2 coverage](UPDATE-1.0.2.md).

[Download the device IPA](https://github.com/Starry331/BetterPDF/releases/download/v1.0.2/BPDF-1.0.2-iOS-resign.ipa) · [Release scope](UPDATE-1.0.2.md)

**Requires re-signing before installation.** The ARM64 archive targets iOS and iPadOS 18+. It carries a local, ad hoc code signature and contains no provisioning profile. It cannot be installed as downloaded. The development UI is in Simplified Chinese.

Use an Apple development identity and provisioning profile valid for your app identifier and registered device. In your local signing tool, open the IPA, select your own team and matching bundle identifier, embed the profile and re-sign with that identity. Install the signed build on an authorized device using Xcode's Devices and Simulators window. Keep profiles and keys private. The checksum on GitHub applies to the original archive before signing.

Use **＋ → 恢复自动保存** to reopen committed edits after an interruption. Export the recovered copy before closing.

The native SwiftUI app links the shared Rust library, MuPDF and offline OCR. Tap **＋** to create a DOCX or XLSX file. Tap an existing paragraph or cell to edit it. Choose **编辑 → 编辑文字与图片** to change individual horizontal PDF lines and images outside a collaboration session. Export a copy before leaving. A mobile conversion can reflow text and omit complex Office graphics. Use desktop for DOC, XLS and PPT.

### Build and test

Use a Mac with full Xcode and the device and simulator SDKs. Put the pinned MuPDF archive listed in `scripts/native-sources.json` in `work/runtime-sources/`. From the repository root run

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
python3 scripts/prepare_ocr_models.py
python3 scripts/ios-ipa.py
```

The device build writes `work/mobile-build/BPDF-1.0.2-iOS-resign.ipa` and checks its platform, minimum OS, dynamic libraries, assets, signature structure and ZIP integrity. It contains no test fixtures or simulator test harness. For the following checks, prepare the Mac runtime, install veraPDF in `work/verapdf/install/` and boot a dedicated iPhone 17 Pro simulator named `BPDF · iPhone 17 Pro`.

```sh
python3 scripts/mobile-engine.py host
python3 scripts/ios-simulator.py --ui
```

The simulator runs a separate test build. The dev.10 tests covered 109 checks, 37 tool entries and two-way Mac collaboration on loopback. Signing and installation on a physical device, iPad layout, hardware performance, interruption recovery, two-hour stress and cross-device LAN sessions remain unverified. Native libraries run inside the app. Save changes before closing.

## 简体中文

首页点「主题」可预览十套主题、设置强调色。可按名称、格式或用途查找工具。点「新手教程」可再次查看引导。详见 [1.0.2 验证范围](UPDATE-1.0.2.md#简体中文)。

[下载需重签名的 IPA](https://github.com/Starry331/BetterPDF/releases/download/v1.0.2/BPDF-1.0.2-iOS-resign.ipa) · [查看验证范围](UPDATE-1.0.2.md#简体中文)

**此包不能直接安装。** 支持的构建目标为 iOS 和 iPadOS 18 及以上的 ARM64 设备。包内仅有临时代码签名，未内置个人描述文件。请先核对下载校验值，再在本机签名工具中选择自己的开发团队、匹配的应用标识和包含目标设备的描述文件，嵌入描述文件并使用自己的 Apple 开发身份重签。通过 Xcode 的“设备与模拟器”窗口安装到获授权的设备。请勿上传证书、私钥和描述文件。

意外中断后，点“＋ → 恢复自动保存”找回已经应用的修改。关闭前请导出副本。

首页“＋”可新建 Word 文档或 Excel 表格。点按段落或单元格即可编辑。退出协作后，通过“编辑 → 编辑文字与图片”可修改 PDF 独立横排文字行和图片。请复核替代字体、换行和图表，并在离开前导出副本。旧版 Office 格式需使用桌面版。

构建与测试命令见英文部分。模拟器测试程序与真机包分别构建。此前 dev.10 在 iPhone 17 Pro 模拟器通过 109 项处理检查，并检查了 37 个工具入口和 Mac 双向回环协作。真机签名安装、iPad 布局、两小时压力、真机强制终止后的恢复及真实跨设备局域网仍待验证。
