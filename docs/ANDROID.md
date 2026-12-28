# Better PDF for Android · 1.0.3

[English](#english) · [简体中文](#简体中文)

## English

**Build 18** · Tap the circular avatar at the top left of Home to open **Profile**. Select a picture or restore the default icon. **History** lists up to 12 recently opened documents. **Activity & save locations** lists up to 50 generated outputs and shows the last destination confirmed by the system, when available. Reopening a document requires a valid system grant. If the grant expires, select the original file again.

Use **Profile → Customize shortcuts** to set four Home shortcuts. Choosing an existing shortcut swaps the two positions. Set a local nickname under **Settings**. The nickname does not change your collaboration identity.

Press and hold a paragraph and choose **Edit together** to change up to eight adjacent plain Word paragraphs, one per line. Choose **••• → Print** to preview a copy in the system print dialog. Verify Office page breaks before printing. In **Profile → Storage & drafts**, check space and clear cached pages or typing drafts separately.

Home and the PDF reader show the same 40 tools in six groups. When working in a PDF, choose a file conversion to process a separate input without closing the current PDF. File to Image in this flow exports the first page. Mobile Office conversion accepts modern Office formats and may reflow complex layouts.

Tap a paragraph or cell to type in the bottom bar. In a PDF, tap **Edit** and then a horizontal text line or an image. Use **Aa** for extra controls or the list if the object is hard to target. Tap the checkmark to apply. Export a copy before leaving.

**Profile → Settings** has separate switches for recording new activity and showing recent files on Home. Disabling recording preserves existing entries. **Clear all history** removes recent and processing history, including saved locations. It keeps your avatar, source files, saved outputs and recovery copies. History is local and does not sync. Earlier builds have no records to import.


On Home, tap **Themes** to preview the ten themes and choose an accent. Search by name, format or purpose. Tap **Quick tour** to replay the tour. See [1.0.3 coverage](UPDATE-1.0.3.md).

[Download the ARM64 APK](https://github.com/Starry331/BetterPDF/releases/download/v1.0.3/BPDF-1.0.3-android-arm64.apk) · [Checksums and release notes](https://github.com/Starry331/BetterPDF/releases/tag/v1.0.3)

Build for Android 10+ on 64-bit ARM. Choose English or Simplified Chinese during setup or in **Profile → Settings**. Compare the APK with SHA256SUMS.txt on the release page, then open it in the system installer. The development signing certificate has SHA-256 fingerprint `e574c221537a35e8125557b8f4ab8532b6267ef634b9e9e4389e1d4e1b57ea57`.

Choose **Recover autosave** on Home after an interruption. Closing with discard deletes the recovery file.

Use **Open document** to select a file, **All tools** to browse six categories or search, and **Export** to save a copy. Save before closing or switching away. The single-document workspace keeps undo history in temporary storage. The app includes its PDF engine and English, Simplified Chinese and Traditional Chinese OCR data. Network access is used for opt-in LAN collaboration.

| Area | Supported operations | Limits |
| --- | --- | --- |
| PDF | Page navigation, zoom, search, phrase highlights, notes, text fields, undo and redo | Edit individual horizontal lines with a substitute font. Replace, offset, scale or delete distinct images. Complex objects may be rejected |
| Office | Create DOCX and XLSX files, edit and format DOCX paragraphs, PPTX text edits, XLSX sheet grid, cell values and formulas | No DOC, XLS or PPT. PDF export reflows text and cells. Review pagination, drawings and charts. Formulas can appear as expressions |
| Files | System picker, local processing, export a copy | Import capped at 512 MiB. Individual engines have lower limits. Committed edits have local recovery copies |

Tap **＋** for a new Word document or workbook. In a complete unfiltered sheet, tap an empty grid cell to enter data. In a PDF, choose **Edit** and tap the object. Object editing requires leaving collaboration first.

### 1.0.3 verification

The installed Android 15 ARM64 emulator APK matched the distribution file byte for byte by SHA-256. All 40 menu entries opened the picker in the UI check. A separate test package exercised each processing operation with generated samples. It checked five compression modes, OCR and six scanned exports, PDF/A-2b with independent veraPDF validation, duplicate highlights, undo, redo, edits after reopening, rejected parameters and OCR cancellation. See [device checks](../mobile/android/checks/Checks.java) and [output verification](../scripts/check-android.py).

Android and Mac each hosted a room, added an annotation and received the peer’s edit over an emulator loopback relay. Run `python3 scripts/check-android-lan.py emulator-5554` with the dedicated test emulator and desktop test components ready.

The menu test cancels the system picker. It does not manually complete every export dialog. Physical devices, Android 10, two-hour stress, cross-device LAN, installed size and temporary-space peaks remain unverified. The 1.0.3 APK is 43,204,649 bytes. The native libraries run inside the app process.

### Build and check

Use JDK 21, Android SDK platform 35, build-tools 35.0.0, platform-tools, NDK r28c, Make, Python 3 and Rust. Set `ANDROID_HOME` and `ANDROID_NDK_HOME` to the SDK and NDK directories. Put the [pinned MuPDF archive](../scripts/native-sources.json) in `work/runtime-sources/`. Build from a clean source tree. The build verifies the archive and models. License notices and a dependency inventory are in the APK under `assets/licenses/`.

```sh
rustup target add aarch64-linux-android
python3 scripts/prepare_ocr_models.py
scripts/android-native.sh
python3 scripts/android-apk.py
```

Output goes to `work/android/app/BPDF-1.0.3-android-arm64.apk`. The first build creates a private development keystore under `~/.local/share/BPDF/android-dev/`. Keep it private and retain it to sign updates. A locally generated key cannot update a differently signed installation.

To repeat the tests on a Mac, generate the shared synthetic fixtures with [the iOS lab](IOS.md), including its desktop runtime and veraPDF. Start a dedicated ARM64 emulator and run `python3 scripts/check-android.py emulator-5554` with its serial. This installs the signed APK and a separate instrumentation package. The report goes to `work/android/evidence/results.json`. Run `python3 scripts/check-android-lan.py emulator-5554` after that to verify both collaboration roles against the desktop application over emulator loopback.

## 简体中文

**构建 18**　首页点左上角圆形头像进入「我的」，可以选择图片或恢复默认头像。「历史记录」最多保留最近打开的 12 份文件。「处理记录与保存路径」最多保留 50 条生成副本的记录，保存后显示系统确认的最后一个位置。部分文件提供方只返回文件名。打开权限失效时，请重新选择原文件。

进入「我的 → 自定义常用工具」可设置四个首页入口，选择已有工具会交换位置。「设置」中的昵称仅在本机显示，不会改变协作身份。

在新手引导或「我的 → 设置」切换简体中文和英文。Word 中长按段落并选择「连续编辑」，每行一段，最多同时编辑 8 个相邻普通段落。点「••• → 打印」可在系统打印界面预览，打印前请核对 Office 分页。「我的 → 本机存储与草稿」可查看空间占用，分别清理缓存与输入草稿。

首页和 PDF 阅读器均展示六组共 40 项工具。阅读 PDF 时，文件转换可另选输入文件，保留当前文档及修改。此时「文件转图片」导出所选文件的首页。移动端 Office 转换支持现代格式，复杂版式可能重排。

点按段落或单元格即可在底栏输入。打开 PDF 后点「编辑」，再点横排文字或图片。点「Aa」展开更多选项，难以点选时可用对象列表。点对勾应用修改，离开前请导出副本。

「我的 → 设置」可分别关闭记录和首页展示。关闭记录后不会新增条目，已有记录保留。「清空全部记录」移除打开和处理记录及保存路径，保留头像、原文件、导出副本和自动保存。记录仅保存在本机，不跨设备同步。旧版没有记录的文件无法补回。


首页点「个性化主题」可预览十套主题、设置强调色。可按名称、格式或用途查找工具。点「新手教程」可再次查看引导。详见 [1.0.3 验证范围](UPDATE-1.0.3.md#简体中文)。

[下载 ARM64 APK](https://github.com/Starry331/BetterPDF/releases/download/v1.0.3/BPDF-1.0.3-android-arm64.apk) · [校验值与发布说明](https://github.com/Starry331/BetterPDF/releases/tag/v1.0.3)

意外中断后，从首页点“恢复自动保存”找回已经应用的修改。主动放弃会删除恢复文件。

适用于 Android 10 及以上的 ARM64 设备。下载后比对 SHA256SUMS.txt，再用系统安装器打开。选择“打开文档”进入阅读或编辑，在“全部工具”中按分类或名称查找。离开前请点“导出”保存副本。当前一次打开一份文件，导入上限为 512 MiB，部分操作有更低限制。离开前请确认输入草稿已保存，协作操作已获确认。

点首页“＋”新建 Word 文档或表格。在未筛选且完整显示的工作表中可点空格录入。退出协作后，在 PDF 下方选择“编辑”并点按目标对象。支持 PDF 缩放、查找、按词高亮、批注、文本表单和撤销重做。可编辑 DOCX 段落与格式、PPTX 文字、XLSX 单元格及公式。可修改 PDF 独立横排文字行，支持替代字体、字号、图片移动、缩放、替换和删除。请核对相邻内容。旧版 DOC、XLS、PPT 需桌面版打开。Office 转 PDF 会重排文字和单元格，公式可能显示为表达式，请复核分页、图片和图表。三种 OCR 模型随包提供，局域网协作按需使用网络。

1.0.3 版已在 Android 15 ARM64 模拟器上核对安装文件摘要。40 个菜单入口逐一打开选择器后取消，另用生成的样本验证对应处理和结果。Android 模拟器和 Mac 还通过本地回环转发互换主持，验证了双向批注。真机、Android 10、两小时压力、跨设备协作、安装占用和临时空间峰值仍待验证。构建与复测命令见上方英文部分，签名密钥请留在本机。
