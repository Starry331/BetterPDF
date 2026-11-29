# Security and reliability review — 2026-11-29

Scope: shared macOS arm64 and Windows x64 code, local native workers, Office archives and LAN collaboration. This is an engineering review and regression run, not an independent penetration test or a security certification.

## Changes

- Strip dynamic-loader, Ghostscript, interpreter and UNO bootstrap environment overrides. Windows workers use controlled DLL search paths and private working directories.
- Create macOS/Unix run and document cache directories with owner-only permissions (0700), protecting snapshots and tool-input copies from other local accounts. Windows retains the user-profile ACLs.
- Reap workers on every return path, including errors. Unix process groups and Windows kill-on-close Job Objects contain child processes; Windows also limits each worker tree to 1.5 GiB.
- Bound the entire LAN handshake/request read lifetime (15 seconds on hosts, 120 seconds on clients), and connection write lifetime (120 seconds), rather than resetting the budget for each incoming byte. Slow connections fail explicitly; an incomplete snapshot never replaces the local document.
- Release the document lock before unchanged-sync replies; bound lock acquisition to 2 seconds. Enable TCP_NODELAY for small collaboration messages.
- Constant-time invitation-token comparison, valid UUID operation IDs, and SHA-256 binding of retry IDs to edit content and base revision. Different content cannot silently reuse an acknowledged ID.
- Fallible listener/peer thread creation and automatically released connection slots. Maximum eight active peers is retained.
- Upgrade cookie to 0.18.3, url to 2.5.9, zip to 9.0.5. Explicitly verify ZIP local/central header consistency when opening Office parts; retain expanded-size, XML-size, entry-count and duplicate-name limits.
- Page-cache metadata is read once per file and sorting occurs only over budget; preserve the active image. Short worker completion uses adaptive polling.

## Evidence and limits

`npm audit` reports zero advisories. `cargo audit` reports zero vulnerability records after updating the lockfile (previously eight). Six informational maintenance/unsoundness warnings remain in the multi-platform lockfile; dependency-tree checks found none of those six packages in either `aarch64-apple-darwin` or `x86_64-pc-windows-msvc`. Audits do not establish that bundled native engines are vulnerability-free.

Local macOS unit/native integration checks cover token rejection, expired deadlines, certificate mismatch, conflicting edits, idempotent replay, changed-payload replay rejection, lock release during replies, ZIP header mismatch, process cleanup, cancellation and oversized render caching. Frontend: 23 tests; Svelte: zero errors/warnings.

A bounded 1,000-page worker-pressure run passed 43 checks, preserved the original, sampled a maximum 102.2 MiB process-tree RSS and a maximum 51 ms concurrent reader probe. These measurements exclude the GUI, use the local development machine and are not baseline-device or 120 Hz certification. PDF integration after the ZIP upgrade: 70 passing checks. Office integration initially exposed two intermittent spreadsheet preview timeouts. Eight consecutive opens of the same spreadsheet subsequently passed (1.33–1.95 seconds each), followed by a complete 18/18 Office rerun. The initial timeouts were not reproducible and their cause remains unconfirmed; this is not evidence that all Office hangs are eliminated. The macOS application was rebuilt successfully (556.21 MiB reported by the bundler).

Windows installed-package validation exposed non-ASCII installation-path loss in worker arguments; the runtime assembly now embeds per-process UTF-8 manifests. This requires a new Windows build and installed-path regression before publishing.

macOS worker file/network restrictions are covered by native isolation tests. **Windows Job Objects are not a filesystem or network sandbox**; equivalent OS-level Windows isolation remains outstanding. LAN is opt-in and TLS-protected, but no cross-device Windows/macOS hardware session or sustained hostile-LAN penetration test has been completed. Physical Windows printing and clean offline Windows 11 installation remain unverified.

References: [URL advisory](https://rustsec.org/advisories/RUSTSEC-2026-0592.html), [ZIP consistency advisory](https://rustsec.org/advisories/RUSTSEC-2026-0548.html), [Windows UTF-8 process manifests](https://learn.microsoft.com/en-us/windows/apps/design/globalizing/use-utf8-code-page).
