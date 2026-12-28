# Better PDF for iOS and iPadOS · 1.0.3

[English](#english) · [简体中文](#简体中文)

## English

**Build 18** · Tap the circular avatar at the top left of Home to open **Profile**. Select a picture or restore the default icon. **History** lists up to 12 recently opened documents. **Activity & save locations** lists up to 50 generated outputs and shows the last destination confirmed by the system, when available. Reopening a document requires a valid system grant. If the grant expires, select the original file again.

Use **Profile → Customize shortcuts** to set four Home shortcuts. Choosing an existing shortcut swaps the two positions. Set a local nickname under **Settings**. The nickname does not change your collaboration identity.

Swipe left on a paragraph and choose **Edit together** to change up to eight adjacent plain Word paragraphs, one per line. Tap the printer icon to preview a copy in the system print dialog. Verify Office page breaks before printing. In **Profile → Storage & drafts**, check space and clear cached pages or typing drafts separately.

Home and the PDF reader show the same 40 tools in six groups. When working in a PDF, choose a file conversion to process a separate input without closing the current PDF. File to Image in this flow exports the first page. Mobile Office conversion accepts modern Office formats and may reflow complex layouts.

Tap a paragraph or cell to type in the bottom bar. In a PDF, tap **Edit** and then a horizontal text line or an image. Use **Aa** for extra controls or the list if the object is hard to target. Tap the checkmark to apply. Export a copy before leaving.

**Profile → Settings** has separate switches for recording new activity and showing recent files on Home. Disabling recording preserves existing entries. **Clear all history** removes recent and processing history, including saved locations. It keeps your avatar, source files, saved outputs and recovery copies. History is local and does not sync. Earlier builds have no records to import.


On Home, tap **Theme** to preview the ten themes and choose an accent. Search by name, format or purpose. Tap **Quick tour** to replay the tour. See [1.0.3 coverage](UPDATE-1.0.3.md).

[Download the device IPA](https://github.com/Starry331/BetterPDF/releases/download/v1.0.3/BPDF-1.0.3-iOS-resign.ipa) · [Release scope](UPDATE-1.0.3.md)

**Requires re-signing before installation.** The ARM64 archive targets iOS and iPadOS 18+. It carries a local, ad hoc code signature and contains no provisioning profile. It cannot be installed as downloaded. Choose English or Simplified Chinese during setup or in **Profile → Settings**.

Use an Apple development identity and provisioning profile valid for your app identifier and registered device. In your local signing tool, open the IPA, select your own team and matching bundle identifier, embed the profile and re-sign with that identity. Install the signed build on an authorized device using Xcode's Devices and Simulators window. Keep profiles and keys private. The checksum on GitHub applies to the original archive before signing.

Use **＋ → Recover autosave** to reopen committed edits after an interruption. Export the recovered copy before closing.

The native SwiftUI app links the shared Rust library, MuPDF and offline OCR. Tap **＋** to create a DOCX or XLSX file. Tap an existing paragraph or cell to edit it. Outside a collaboration session, choose **Edit** and tap a horizontal PDF line or an image. Export a copy before leaving. A mobile conversion can reflow text and omit complex Office graphics. Use desktop for DOC, XLS and PPT.

### Build and test

Use a Mac with full Xcode and the device and simulator SDKs. Put the pinned MuPDF archive listed in `scripts/native-sources.json` in `work/runtime-sources/`. From the repository root run

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
python3 scripts/prepare_ocr_models.py
python3 scripts/ios-ipa.py
```

The device build writes `work/mobile-build/BPDF-1.0.3-iOS-resign.ipa` and checks its platform, minimum OS, dynamic libraries, assets, signature structure and ZIP integrity. It contains no test fixtures or simulator test harness. For the following checks, prepare the Mac runtime, install veraPDF in `work/verapdf/install/` and boot a dedicated iPhone 17 Pro simulator named `BPDF · iPhone 17 Pro`.

```sh
python3 scripts/mobile-engine.py host
python3 scripts/ios-simulator.py --ui
```

The simulator runs a separate test build. The 1.0.3 tests covered 118 engine checks, 40 tool entries and two-way Mac collaboration on loopback. Signing and installation on a physical device, iPad layout, hardware performance, physical-device interruption recovery, two-hour stress and cross-device LAN sessions remain unverified. Native libraries run inside the app. Save changes before closing.

## 简体中文

**构建 18**　首页点左上角圆形头像进入「我的」，可以选择图片或恢复默认头像。「历史记录」最多保留最近打开的 12 份文件。「处理记录与保存路径」最多保留 50 条生成副本的记录，保存后显示系统确认的最后一个位置。部分文件提供方只返回文件名。打开权限失效时，请重新选择原文件。

进入「我的 → 自定义常用工具」可设置四个首页入口，选择已有工具会交换位置。「设置」中的昵称仅在本机显示，不会改变协作身份。

在新手引导或「我的 → 设置」切换简体中文和英文。Word 中左滑段落并选择「连续编辑」，每行一段，最多同时编辑 8 个相邻普通段落。点打印机图标可在系统打印界面预览，打印前请核对 Office 分页。「我的 → 本机存储与草稿」可查看空间占用，分别清理缓存与输入草稿。

首页和 PDF 阅读器均展示六组共 40 项工具。阅读 PDF 时，文件转换可另选输入文件，保留当前文档及修改。此时「文件转图片」导出所选文件的首页。移动端 Office 转换支持现代格式，复杂版式可能重排。

点按段落或单元格即可在底栏输入。打开 PDF 后点「编辑」，再点横排文字或图片。点「Aa」展开更多选项，难以点选时可用对象列表。点对勾应用修改，离开前请导出副本。

「我的 → 设置」可分别关闭记录和首页展示。关闭记录后不会新增条目，已有记录保留。「清空全部记录」移除打开和处理记录及保存路径，保留头像、原文件、导出副本和自动保存。记录仅保存在本机，不跨设备同步。旧版没有记录的文件无法补回。


首页点「主题」可预览十套主题、设置强调色。可按名称、格式或用途查找工具。点「新手教程」可再次查看引导。详见 [1.0.3 验证范围](UPDATE-1.0.3.md#简体中文)。

[下载需重签名的 IPA](https://github.com/Starry331/BetterPDF/releases/download/v1.0.3/BPDF-1.0.3-iOS-resign.ipa) · [查看验证范围](UPDATE-1.0.3.md#简体中文)

**此包不能直接安装。** 支持的构建目标为 iOS 和 iPadOS 18 及以上的 ARM64 设备。包内仅有临时代码签名，未内置个人描述文件。请先核对下载校验值，再在本机签名工具中选择自己的开发团队、匹配的应用标识和包含目标设备的描述文件，嵌入描述文件并使用自己的 Apple 开发身份重签。通过 Xcode 的“设备与模拟器”窗口安装到获授权的设备。请勿上传证书、私钥和描述文件。

意外中断后，点“＋ → 恢复自动保存”找回已经应用的修改。关闭前请导出副本。

首页“＋”可新建 Word 文档或 Excel 表格。点按段落或单元格即可编辑。退出协作后，通过“编辑”并点按目标对象可修改 PDF 独立横排文字行和图片。请复核替代字体、换行和图表，并在离开前导出副本。旧版 Office 格式需使用桌面版。

构建与测试命令见英文部分。模拟器测试程序与真机包分别构建。1.0.3 在 iPhone 17 Pro 模拟器通过 118 项处理检查、11 项界面测试，并检查了 40 个工具入口和 Mac 双向回环协作。真机签名安装、iPad 布局、两小时压力、真机强制终止后的恢复及真实跨设备局域网仍待验证。
