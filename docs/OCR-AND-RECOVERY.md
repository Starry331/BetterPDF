# OCR and collaboration after 1.0.0

[English](#english) · [简体中文](#简体中文)

## English

These changes are on a development branch. The published 1.0.0 packages predate them.

### Scanned documents

- Desktop batches up to ten pages at compatible resolutions per recognition process. Batches close after reaching 48 MiB of staged images, so a single large page may exceed that threshold. Paths incompatible with Tesseract's file list use one image at a time. Orientation detection remains a separate step.
- Identical rendered images within a batch share recognition. The output reconstructs the original order including duplicates. Searchable PDFs require a matching final page count. Editable exports validate the page markers, sequence and text size before applying coordinates.
- Mobile editable exports load the OCR engine lazily and release it before building the output. The mobile searchable PDF writer remains separate. The editable path keeps up to 128 results or 2 MiB of text per open document in memory. Revision changes invalidate the cache. The cache does not cross documents or recognition languages.
- Android verifies requested language files on their first use each process. Outdated or incomplete copies are replaced from verified APK assets without a download.

### After a disconnection

Use the original invitation while the room is active. In the collaboration panel, choose **Review pending edits**. The app distinguishes pending confirmation, a draft requiring review and a completed edit awaiting local cleanup. Only notes and text edits expose text in this view. Save any important draft separately before submitting a replacement.

Updated peers bind positive and negative replies to the operation ID. A failed snapshot transfer after the host commits an edit leaves the same operation eligible for retry. Deduplication remains limited to the host's most recent 1,024 operations. Older hosts use the legacy reply format. There is one encrypted pending operation per room. A new invitation cannot decrypt an earlier room's draft.

### Performance target

The baseline is the published 1.0.0 build. A 10× speedup would require a median elapsed time at most one tenth of that baseline for the same job and output quality. Compare searchable PDF and editable export separately, using the same input, language, resolution, rotation setting, device and power state. Record cold and warm results separately, including unique and repeated pages, total wall time, peak memory, disk usage, output page order and text accuracy. No new runtime measurements were collected for this refactor.

## 简体中文

本轮修改位于开发分支，已发布的 1.0.0 安装包不含这些修改。

桌面端每批最多识别 10 页，分辨率不同或临时图片达到 48 MiB 时分批。过长或不适合文件列表的路径按单页处理。自动纠偏独立执行。重复的渲染结果可以复用，输出按原页序保留重复页。

手机端扫描件转可编辑文档时，在一次导出中复用模型。每个已打开文档最多缓存 128 页或 2 MiB 识别文字。修改文档后清空缓存。生成可搜索 PDF 仍采用独立流程。Android 首次使用指定语言时校验本地模型，损坏时从应用包恢复。

断线后请使用仍有效的原邀请重新加入，打开“协作 → 查看待确认修改”。新版本双方按操作编号核对回复。主持端已保存但文档传输中断时，加入端沿用原操作编号重试。主持端只保留最近 1,024 个操作编号。旧版本沿用原回复格式。每个房间只保留一条加密待确认操作。冲突后请先另存重要内容，再提交新修改。

10 倍目标以 1.0.0 为基线。应分别比较可搜索 PDF 和可编辑导出，区分首次与重复处理，并复核识别准确率、页序和资源占用。本轮没有新增运行测试或速度实测。
