# Better PDF 1.0.1

[English](#english) · [简体中文](#简体中文) · [Downloads and SHA-256](https://github.com/Starry331/BetterPDF/releases/tag/v1.0.1)

## English

### Navigation

The desktop home screen and Settings now read the version from the same configuration as the installer. Both previously showed a fixed 0.1.0.

The desktop tool gallery shares one motion preference observer. Opening the gallery uses the workspace transition instead of creating an animation per card. Category changes move the results together. Hover and press feedback stay local. A new transition interrupts the previous one.

Android now updates the bitmap and page counter in place when turning pages in the same document. Fast page requests no longer display a progress overlay immediately. iOS animates the incoming page layer without creating a full-page crossfade snapshot. A same-size edit on the current page preserves zoom. Page changes follow the reading direction. System reduced-motion settings are respected.

### Searchable PDF and editable exports

Choose **Searchable PDF** for scans, PNG or JPEG. In a mixed PDF the app preserves eligible text pages, processes scans and reassembles the result in the original order. Ordinary text pages need at least twelve Latin letters, digits or CJK characters and no detected images or replacement characters. Annotations, page groups and optional content can trigger the full recognition path. Keep the original for interactive forms, attachments and navigation. Check layout, tables, small print and numbers before using the output.

- Desktop recognition batches up to ten distinct images at compatible resolutions. A batch closes at 48 MiB of staged input or 128 requested scans. One image can exceed that byte threshold. Repeated renders can reuse results within the batch. Long or incompatible temporary paths use single-image input. Orientation detection is separate.
- On mobile, editable exports reuse a recognition model for the duration of an export. The app retains up to 128 results or 2 MiB of recognized text per document in memory. A revision change invalidates them. Changing language or resolution selects a separate entry. Android verifies requested models on first use and restores damaged copies from the APK.
- OCR processing stays local. Neither model repair nor document conversion needs a download. **PDF to Word** creates editable output. **Searchable PDF** keeps a scan as an image with a searchable layer.

### Recovering collaboration edits

Rejoin with the original active invitation. Open **Review pending edits** in the collaboration panel. The app distinguishes pending confirmation, drafts that need review and confirmed changes awaiting local cleanup. Only text and note content appears in the review field. Save any important draft separately before submitting a replacement.

Updated peers bind confirmation and rejection to the submitted operation ID. A snapshot transfer failure after the host commits a change leaves the same ID eligible for retry. The host remembers the last 1,024 operation IDs. Older hosts use the legacy reply format. Each guest keeps one encrypted pending operation per room. New invitations cannot decrypt an earlier room's draft. This protection does not cover every document stored on the device.

### Performance and scope

| Goal vs 1.0.0 | Measurement needed | Status |
|---|---|---|
| 30× lower animation overhead | Main-thread animation work per navigation, frame times and dropped frames on the same display | Unmeasured |
| 100× faster OCR | Elapsed time through output validation at the same quality, device, document, resolution and language | Unmeasured |

Reducing the number of animation objects cannot establish a frame-rate multiplier. Skipping recognition on native text pages cannot establish a speedup on image-only documents. Separate first and repeated exports, mixed and scanned pages, and include quality and peak memory in future comparisons.

[Mobile builds](https://github.com/Starry331/BetterPDF/commit/7d2a665a80acf89ce304994cc8e88cf0be35a287) preceded the [desktop-only version label fix](https://github.com/Starry331/BetterPDF/compare/7d2a665...bd27c7f). Both desktop packages include the fix. The [Windows build](https://github.com/Starry331/BetterPDF/actions/runs/51981302890) used package-only mode. The Mac home screen showed 1.0.1 after installation. No functional, benchmark or stress suite was run. [1.0.0 product report](V1-PRODUCT.md) · [Earlier measurements](V1-PERFORMANCE.md)

## 简体中文

### 切换与翻页

桌面版首页和设置页的版本号原先固定为 0.1.0，现已与安装包共用同一份版本配置。

桌面端打开工具页时由工作区统一过渡，切换分类时整组结果一起移动，卡片保留悬停与按下反馈。快速切换会中断旧动画。Android 同一文档内翻页只更新页面图像和页码，快速翻页时延迟显示进度浮层。iOS 直接移动并淡入新页面，编辑同尺寸的当前页面时保留缩放。页面方向跟随前进或后退，支持系统减少动态效果设置。

### 文字识别

生成可搜索 PDF 时，程序会逐页判断能否保留原文字。普通页面需含至少 12 个英文字母、数字或汉字，且未检测到图片及替代字符。包含图片、批注、页面组或特殊图层时可能需要完整识别。扫描页保留图像并添加文字层，混合文档按原页序重组。重要表单、附件、目录请保留原件。需要可编辑文字时请选择 PDF 转 Word，并复核排版、数字和表格。

桌面端每批最多处理 10 张不同图片。临时图片达到 48 MiB 或累计 128 张扫描页后分批，单张大图可能超过该阈值。相同渲染结果在批次内复用。手机端导出可编辑文档时复用识别模型，每个文档最多在内存中缓存 128 条或 2 MiB 识别结果。修改后清空，语言或分辨率不同则分开处理。Android 首次使用时校验所需模型，损坏时从应用包恢复，全程离线。

### 协作断线

使用仍有效的原邀请重新加入，在协作面板打开“查看待确认修改”。新版双方按操作编号核对确认和拒绝回复。主持端已保存但传输中断时，加入端沿用原操作编号重试。主持端保留最近 1,024 个操作编号。旧端仍使用原有回复方式。单个房间只保留一条加密待确认操作。冲突时请先另存重要文字再提交新修改，更换邀请无法解开旧草稿。此保护不覆盖设备上的全部文档。

### 性能与验证范围

以 1.0.0 为基线，动画处理开销降至三十分之一、OCR 提速 100 倍均为待验证目标。减少动画对象数量无法直接推算帧率。跳过已有文字页也不能代表纯扫描件的识别速度。需分别测量同一设备上的帧时间、丢帧、首次与重复识别耗时、准确率和内存峰值。

手机端构建后仅改了桌面版的版本标签，Mac 和 Windows 均已重新打包。除构建、静态检查和发布文件校验外，已在 Mac 安装后确认首页显示 1.0.1。未进行完整功能回归、性能基准或压力测试。1.0.0 的历史记录不代表本版验证结果。
