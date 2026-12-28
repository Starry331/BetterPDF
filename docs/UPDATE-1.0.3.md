# Better PDF 1.0.3

[English](#english) · [简体中文](#简体中文)

## English

- **Word** · Select a paragraph and choose **Edit together**. On iPhone swipe left on a row, on Android hold a row. The first eligible row also has a visible shortcut. Edit up to eight consecutive plain paragraphs in the current list, one per line. Apply once to keep the paragraph boundaries and styles. For rich text, objects or a table boundary, use individual editing. Undo the group as one operation.
- **Device storage** · Open Profile → Storage & drafts. View preview and recognition cache, typing drafts and autosave sizes separately. Clear drafts only if you can discard unapplied input. Clearing records keeps your files. Use Home to review recovery copies. During reading, tap the document title on iOS or ••• on Android to inspect and release cached pages.
- **Mobile** · Choose English in the tour or under Profile → Settings. Tap the printer on iOS or ••• → Print on Android. Office documents are converted locally before printing. Review the system preview for layout changes. Printing passes a copy to the selected system print service. Use a trusted service.
- **OCR and loading** · Desktop OCR stages bounded groups of scans. Mobile editable export reuses exact raster matches within the same recognition session. Revisited pages reuse checked render files. A new collaboration snapshot invalidates prior page previews.
- **Scope** · 40 tools on each platform. Mobile Office conversion reflows content. Legacy Office conversion requires desktop. Scanning depends on camera access or imported photos. Installation details are in the [README](../README.md). The iOS archive needs your own signing and provisioning profile.

For reproducible comparisons against 1.0.2, after preparing the mobile host engine run `python3 scripts/benchmark-v1.py --baseline 1.0.2 --pages 1000` and `python3 scripts/bench-scan.py`. These measure shared code on the build host. Timings exclude screen presentation. The 50× loading goal has not been established. See the [release](https://github.com/Starry331/BetterPDF/releases/tag/v1.0.3) for measurements and verification scope.

## 简体中文

- **Word 连续编辑**　选中段落后点「连续编辑」。iPhone 左滑段落，Android 长按段落。第一行符合条件时也会显示快捷入口。一次可改当前列表中最多 8 个连续的普通段落，每段保留一行。一次应用或撤销，保留各段样式。富文本、图片或跨表格单元格的内容请分开编辑。
- **本机存储**　进入「我的 → 本机存储与草稿」，分别查看预览与识别缓存、输入草稿、自动恢复副本。清理缓存会保留原件。删除草稿前请确认不再需要未应用的输入。恢复副本可在主页单独处理。阅读时点 iOS 文档标题或 Android 的 ••• 可清理缓存。
- **移动端**　在引导或「我的 → 设置」切换英文。iOS 点打印机图标，Android 点「••• → 打印」。Office 先在本机转成 PDF，请查看系统预览以确认分页。打印会把副本交给所选的系统打印服务，请选择可信的服务。
- **OCR 与加载**　桌面端分批渲染扫描页。手机导出可编辑文件时，同一次识别可以复用像素完全一致的页面。再次浏览已缓存页面时直接读预览。协作同步到新版后，旧预览失效。
- **范围**　四端各有 40 个工具入口。手机 Office 转换会重新排版，旧格式转换请使用桌面端。扫描可使用相机或导入照片。安装方式见[说明](../README.zh-CN.md)。IPA 需要自行签名并嵌入描述文件。

上方命令可复测共享核心与 1.0.2 的差异，不包含屏幕显示时间。尚未证实加载提速 50 倍。实测数据与验收范围见[版本说明](https://github.com/Starry331/BetterPDF/releases/tag/v1.0.3)。
