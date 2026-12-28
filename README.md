# Better PDF

**English** · [简体中文](README.zh-CN.md)

Make PDF better. A lightweight, local-first PDF workspace.

**[macOS · Apple Silicon](https://github.com/Starry331/BetterPDF/releases/download/v1.0.3/BPDF-1.0.3-macOS-arm64.dmg)** · **[Windows · x64](https://github.com/Starry331/BetterPDF/releases/download/v1.0.3/BPDF-1.0.3-Windows-x64-setup.exe)** · **[Android · ARM64](https://github.com/Starry331/BetterPDF/releases/download/v1.0.3/BPDF-1.0.3-android-arm64.apk)** · **[iOS · requires signing](https://github.com/Starry331/BetterPDF/releases/download/v1.0.3/BPDF-1.0.3-iOS-resign.ipa)**

[1.0.3 downloads and checksums](https://github.com/Starry331/BetterPDF/releases/tag/v1.0.3) · [Update notes and performance goals](docs/UPDATE-1.0.3.md) · [iOS signing](docs/IOS.md) · [Android installation](docs/ANDROID.md)

### Installing on macOS 14+ · Apple Silicon

1. Download the DMG from [GitHub Releases](https://github.com/Starry331/BetterPDF/releases/latest). The app is locally signed and has not been notarized by Apple. Verify the source and compare the DMG’s SHA-256 with **SHA256SUMS.txt** before continuing.
2. Quit any older copy. Open the DMG, drag **BPDF** to **Applications**, then launch **BPDF** from Applications.
3. If macOS cannot verify the developer, dismiss the alert. Only if you trust this copy, go to **Apple menu → System Settings → Privacy & Security → Security**. Find BPDF, choose **Open Anyway**, authenticate and confirm **Open**. Some versions show **Open** first.
4. The option is available for about an hour after a blocked launch. Try launching the installed app again if needed. On a managed Mac, contact your administrator if the option is unavailable.

If the checksum differs, the app is damaged or macOS reports malware, stop. Keep system protections enabled. [Apple’s instructions](https://support.apple.com/en-us/guide/mac-help/mh40616/mac)

## Using BPDF

**New in 1.0.3** · Edit adjacent Word paragraphs together, review device storage and clear drafts. Mobile now includes English and system printing.

Explore 40 tools on all four platforms. Start with the three-step tour, then search for a task such as `shrink`, a format such as `xlsx`, or a tool name. Find text, add a note and fill a form are available from the desktop catalogue as well as the reader.

Choose **Settings → Appearance** on desktop or **Theme** (iOS) / **Themes** (Android) on Home. Pick white, black, gray, sand or [six original landscapes](docs/UPDATE-1.0.2.md#gallery), change the accent and set the light to day, night or local time. Themes leave the PDF and exported files unchanged. The tour can be replayed from Home.

Switch between English and Simplified Chinese in the mobile tour or Profile → Settings. Use desktop for legacy Office files, broader input formats and batch work. Mobile Office conversion reflows content. Check the layout and export a copy before closing. If LAN editing is interrupted, use the same valid invitation to review unconfirmed edits.

**Installation and checks** · macOS uses a local signature without notarization. Windows is unsigned. Android uses a development key. The iOS archive needs your own signature and provisioning profile. See [checks, timings and limitations](docs/UPDATE-1.0.3.md).

## New page and review tools

These tools export a copy.

| Tool | Behavior |
|---|---|
| Insert blank page | On desktop, enter the page after which to insert a sheet. On mobile, navigate to that page first. The sheet matches the visible page size and orientation. |
| Add page numbers | Adds printable annotations from 1 at the bottom center. Leave room in the footer. Running it again refreshes BPDF labels. Existing printed numbers remain. |
| Remove notes and highlights | Desktop previews the affected count for the selected pages. Mobile applies to the entire copy. Ink, forms and flattened marks remain. This tool does not redact content. |

## Security and reliability

Desktop document workers run separately from the reading window. Mobile engines share the app process. LAN sharing uses invitation-pinned TLS, bounded messages, connection deadlines and conflict checks. See the [security review](docs/SECURITY_REVIEW.md) for tested protections and remaining platform limits.

## Development

Install Node.js, Rust, and Xcode command line tools on macOS or MSVC build tools on Windows. From the project directory:

```sh
npm ci
npm run check
cargo check --manifest-path src-tauri/Cargo.toml
npm run desktop
```

Engine components must be staged in `src-tauri/resources/runtime`. The application does not download missing components or use separately installed conversion software. Runtime binaries are excluded from the source repository; the current development bundle uses macOS arm64 components.

The macOS assembly script builds native workers from the SHA-256-pinned archives in `scripts/native-sources.json`. Place them in `work/runtime-sources`, install CMake, and set `BPDF_OFFICE_SOURCE` to a standalone headless LibreOffice `.app`, then run `npm run prepare:runtime`. The workers target macOS 14 and link only system libraries. LibreOffice, model provenance and clean-machine validation still need release review; this is not yet the complete release supply chain.

```sh
cargo build --manifest-path src-tauri/Cargo.toml --bin bpdf-cli
npm run test:engine
npm test
npm run bundle:dev
```

`bundle:dev` creates a local development `.app`, not a signed or notarized release. `npm run bundle` first checks release evidence. macOS 14 compatibility requires auditing every Mach-O binary, not just changing the application's declared minimum version:

```sh
python3 scripts/audit-macos.py src-tauri/target/release/bundle/macos/BPDF.app --report work/app-audit.json --strict
```

## Project structure

- `src/`: reading workspace, tool options, task queue, and editing panels.
- `src-tauri/src/documents.rs`: document snapshots, undo/redo, saving, and render cache.
- `src-tauri/src/engine.rs`: private request files, process isolation, cancellation, and timeouts.
- `src-tauri/src/jobs.rs`: desktop processing pipelines. The reader supplies three more catalogue actions.
- `src-tauri/src/export.rs`: shared layout model to DOCX, PPTX, XLSX, EPUB, and Markdown.
- `src-tauri/src/caj.rs`: bounded CAJ/HN parsing.
- `native/reader.c`: MuPDF C rendering interface and worker process.
- `src-tauri/resources/engine/worker.js`: trusted MuJS processing script; document JavaScript is not executed.
- `tests/`: file generation, conversion, and output reopening checks.

## Working with documents

Changes are saved as new files; existing output paths are never overwritten. Passwords reach the engine through private temporary files rather than command-line arguments. Conversion and OCR use a single heavy-task queue. Documents stay local unless you explicitly share a copy with invited LAN peers.

Text editing removes the original content before writing the replacement. Image resources are copied per page so moving an image does not modify other pages. Check converted output, especially complex tables, reading order, substituted fonts, and CAJ documents. Tools report conversion warnings and reject unknown formats. macOS printing opens the system PDF viewer; Windows uses a native print worker (physical printer validation is pending).

## LAN collaboration — experimental

Use **Share** in the sidebar to host a copy of the current document or join with an invitation. Select the host's local IPv4 address; both devices need BPDF with its complete runtime. Connections use TLS and invitation certificate verification. The host commits edits and reports conflicts explicitly.

macOS and Windows share the Rust networking implementation, but physical Windows device validation remains pending. See the [status report](docs/STATUS.md) for limitations.

```sh
cargo test --manifest-path src-tauri/Cargo.toml lan_roundtrip -- --ignored
python3 scripts/stress-check.py
```

## License

Project code is licensed under [AGPL-3.0-only](LICENSE). Third-party components retain their own licenses. Collected license files are included in the development runtime; a production release still requires complete corresponding sources, patches, build materials, and font/model license inventories. See [third-party components](docs/THIRD_PARTY.md).
