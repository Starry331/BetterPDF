# Better PDF 1.0.0 · Performance report

[English](#english) · [简体中文](#简体中文) · [Source data in ns](verification/v1-dev10-comparison.json) · [Product report](V1-PRODUCT.md)

## English

**The target of 10× overall speed versus dev.10 is unverified.** The values below are earlier measurements of dev.10 and the 1.0 candidate before the final collaboration changes. No runtime benchmarks were run for the four final packages. The table includes all eight recorded bridge timings and both loopback timings. Ratios are baseline median divided by candidate median. Below 1 means slower.

| Operation | dev.10 ms | Candidate ms | Ratio |
|---|---:|---:|---:|
| Find last page · 首次查到末页 | 4.62183 | 2.20850 | 2.09× |
| Open and find · 打开并查到末页 | 5.14858 | 2.73754 | 1.88× |
| Second query · 更换关键词 | 0.01854 | 0.01479 | 1.25× |
| No match · 查无结果 | 0.01571 | 0.01683 | 0.93× |
| Open · 打开文档 | 0.51362 | 0.53954 | 0.95× |
| First render · 首次渲染 | 11.31725 | 11.59750 | 0.98× |
| Repeat render · 再次渲染 | 0.03571 | 0.04300 | 0.83× |
| Add a note · 添加批注 | 1.64908 | 1.70667 | 0.97× |
| No-change sync · 无变化同步 | 0.05742 | 0.07646 | 0.75× |
| Edit and snapshot · 提交批注并接收文档 | 5.21658 | 5.97067 | 0.87× |

The first eight rows come from the [public mobile bridge](../mobile/tests/v1_benchmark.rs) on an Apple M5 Mac with an optimized host build. The 100-page synthetic text PDF was opened afresh each round with one warm-up and 11 recorded rounds. The last two are [separate loopback samples](../mobile/tests/lan_benchmark.rs) with 12 exchanges each. The historical logs lack a matched pair of input hashes. Treat these comparisons as indicative. UI delays, real Wi-Fi, physical phones and large scanned documents are outside this measurement.

For the first query, 10× would require at most 0.4622 ms. For a note with snapshot, it would require 0.5217 ms. Historical medians were 2.2085 and 5.9707 ms respectively. Repeated render rose by 0.0073 ms and the edit round trip by 0.7541 ms. These samples alone cannot establish a cause.

### Changes in 1.0.0

- In an active foreground room the scheduled gap decreases from 350 to 35 ms on desktop and from 650 to 65 ms on mobile. Idle scheduling backs off. Request duration, network delay, storage and UI work also affect perceived latency.
- Negotiated digest trailers remove a separate hash pass for an uncached revision. Adopting a verified temporary PDF avoids another full local copy. The changed revision still transfers the full PDF.
- Durable guest retries add encryption and storage work. No data supports a 10× claim for end-to-end collaboration, compression, OCR or Office conversion. A future comparison needs matched files and hardware, p50 and p95 time to a visible edit, and failures and recovery counts.

## 简体中文

**相对 dev.10 的整体 10 倍目标尚未证实。** 上表只比较历史 dev.10 与协作重构前的候选版。本次四端安装包没有新增跑分。倍率为基线中位耗时除以候选版中位耗时，低于 1 表示变慢。

前八项来自 Apple M5 Mac 上的移动核心优化构建，使用 100 页合成文字 PDF，每轮重新打开，预热一次、记录 11 次。末两项为独立的本机回环通信记录，每项 12 次。历史日志缺少双方配对的输入哈希，数据仅供参考，未覆盖界面延迟、真实无线网络、手机硬件与大扫描件。

首次搜索约快 2.09 倍，打开并查找约快 1.88 倍。再次渲染多用约 0.0073 毫秒，协作提交批注并收回文档多用约 0.7541 毫秒。要达到 10 倍，首次搜索需缩短到 0.4622 毫秒以内，协作提交需缩短到 0.5217 毫秒以内。现有数据无法确定回退原因。

最终版在前台协作活跃期将桌面计划等待从 350 降至 35 毫秒、手机从 650 降至 65 毫秒，空闲后回落。双方支持时首传边发边算摘要，收端接管校验后的文件，减少一次全文件复制。修改后仍传输整份 PDF，加密保存也有开销。轮询等待缩短到十分之一，不能推算协作端到端或整机提速。压缩、OCR 和 Office 转换暂无同条件对比。
