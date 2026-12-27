# Better PDF 1.0.2

[English](#english) · [简体中文](#简体中文) · [Download and verify](https://github.com/Starry331/BetterPDF/releases/tag/v1.0.2)

## English

The catalogue now has 40 entries on macOS, Windows, iOS and Android. Insert blank page, add page numbers and remove notes and highlights join the original 34 document tools. Find text, add a note and fill a form also open directly from the catalogue. Search recognizes names, formats, synonyms and multiple words. The first-run guide can be skipped or replayed.

The same entry can have a different scope on mobile. For example, mobile exports the selected page to PNG and uses modern DOCX, PPTX and XLSX input. Its Office converter reflows text and cells. Use desktop for legacy Office formats, broader file support and batch conversion. [iOS details](IOS.md) · [Android details](ANDROID.md)

### Gallery

White, black, gray and sand are the four solid themes. The other six use original procedural scenes. Open a preview below for the full 1920 × 1200 image. The local clock switches to day at 06:00 and night at 18:00. Either state can be pinned. The four accent overrides are blue, jade, iris and rose.

| Scene | Day | Night |
|---|---|---|
| Fuji dawn · 富士晨曦 | ![Fuji at sunrise](../public/themes/fuji-day.jpg) | ![Fuji at night](../public/themes/fuji-night.jpg) |
| Alpine mirror · 阿尔卑斯 | ![Alps](../public/themes/alps-day.jpg) | ![Alps at night](../public/themes/alps-night.jpg) |
| Pacific sunset · 太平洋日落 | ![Pacific](../public/themes/pacific-day.jpg) | ![Pacific at night](../public/themes/pacific-night.jpg) |
| Nordic fjord · 北欧峡湾 | ![Fjord](../public/themes/fjord-day.jpg) | ![Fjord at night](../public/themes/fjord-night.jpg) |
| Coral sea · 珊瑚海 | ![Reef](../public/themes/reef-day.jpg) | ![Reef at night](../public/themes/reef-night.jpg) |
| Kelp forest · 海底森林 | ![Kelp](../public/themes/abyss-day.jpg) | ![Kelp at night](../public/themes/abyss-night.jpg) |

The [offline renderer](../scripts/scenery.cpp) uses parameterized terrain, atmospheric scattering approximations, reflected light, branching coral and kelp. Real landscapes informed the composition. The generator reads no photographs or textures. The twelve JPEGs total 4,077,846 bytes before packaging. Rendering happens at build preparation time so the app only displays local images. The two lighting states are discrete. No continuous video plays behind the document.

To regenerate with C++17 and libjpeg, run from the repository root. This replaces the committed images. Different compilers and JPEG encoders can produce different bytes.

```sh
c++ -O3 -std=c++17 scripts/scenery.cpp $(pkg-config --cflags --libs libjpeg) -o /tmp/bpdf-scenery
for n in 0 1 2 3 4 5; do /tmp/bpdf-scenery "$n"; done
```

### Search measurements

Measured on one Apple M5 Mac with Node 22.18.0 and Rust 1.95.0. Run `python3 scripts/bench-102.py` after fetching the v1.0.1 tag and installing the locked npm dependencies. The six runs include the initial run with the mobile simulators running and five with both stopped. Durations and relative speeds are separate medians across runs. The range shows the lowest and highest measured ratios.

| Work measured | 1.0.1 µs | 1.0.2 µs | Median speed | Range |
|---|---:|---:|---:|---:|
| Desktop catalogue, 64 rotating unmatched queries | 4.626 | 1.209 | 3.83× | 3.81–3.87× |
| Desktop catalogue, six repeating queries after warm-up | 5.348 | 0.028 | 194.74× | 190.49–199.44× |
| Shared fuzzy matching, 100 ASCII lines with no hit | 45.815 | 15.546 | 2.94× | 2.86–3.02× |
| Shared fuzzy matching, 100 mixed Chinese and Latin lines with no hit | 37.991 | 36.973 | 1.02× | 0.95–1.07× |

The desktop comparison applies the previous filter and the new index to the same 40 entries. The repeated case fits the 48-entry cache, saving about five microseconds per call. The mixed case was slower on the initial run. The benchmark excludes UI rendering, PDF parsing, OCR, extraction, file I/O and collaboration. **A 20× overall speedup has not been demonstrated.**

### Checks and limits

- Desktop UI type checks and build, 42 automated checks, three shared matcher tests and a browser walkthrough of the guide, catalogue, theme states and persistence. Document edits and conversions were not exhaustively rechecked.
- macOS disk image verification, mounted layout, bundle version and local signature. Windows x64 used the package-only workflow. There was no new Windows installation test.
- iPhone 17 Pro simulator checked the guide, theme selection, search and the file picker. Android ARM64 emulator checked launch, appearance, search and the file picker. The installed APK matched the distribution checksum. Both mobile archives passed catalogue and image checks.
- No new physical phone, iPad, sustained load, frame timing or cross-device LAN measurements. Review the [installation instructions](../README.md) and compare downloads against SHA256SUMS.txt before installing. The IPA requires signing.

## 简体中文

四个平台现在都有 40 个工具入口，包括原来的 34 项、新增的插入空白页、添加页码、清除笔记与高亮，以及阅读器里的查找文字、文字批注、填写表单。手机端图片导出按所选页面处理，Office 支持 DOCX、PPTX、XLSX 输入，会重新排版。旧版 Office 格式和批量转换请使用桌面端。

黑、白、灰、米黄之外，还有[六套程序生成的风景](#gallery)。照片只作视觉参考，生成器不读取照片或纹理。12 张图合计 4,077,846 字节，随应用内置。当地时间早上 6 点切换到日景，晚上 6 点切换到夜景，也可以固定一个时段。背景只改变工作区，导出文件保持原样。

[搜索性能对比](#search-measurements)使用同一台 M5 Mac 和 1.0.1 代码，报告六轮测量的中位数。桌面工具过滤在轮换查询时约快 3.83 倍。反复输入六组固定关键词时，缓存命中每次节省约 5 微秒。英文模糊查找约快 2.94 倍。中英混排在 0.95 到 1.07 倍之间，第一轮略慢，整体接近持平。以上只计查找过程，无法据此推断 PDF 打开、OCR、转换或协作速度。**全应用提速 20 倍的目标尚未达到。**

本次检查覆盖桌面前端、新手引导、主题切换与保存、Mac 磁盘映像、iPhone 17 Pro 模拟器和 Android 模拟器上的重点操作以及移动包资源。Windows 仅构建安装包。尚未重跑每个工具的完整回归、双端真机安装、iPad 布局、长时间压力、高刷或跨设备协作验收。iOS 仍需自行签名。详见[安装说明](../README.zh-CN.md)。
