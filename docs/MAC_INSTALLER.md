# macOS drag installer

[English](#english) · [简体中文](#简体中文)

## English

On a Mac with Xcode, prepare the offline application bundle first. The Python packages below are build tools only. They are never installed on the recipient's Mac.

```sh
python3 -m venv work/dmg-env
work/dmg-env/bin/python -m pip install -r scripts/dmg-requirements.txt
work/dmg-env/bin/python scripts/package-local-dmg.py
python3 scripts/test-packaged-dmg.py
```

For a packaging-only change, supply `--verified-app "/path/to/BPDF.app"` to the packaging command to preserve its existing signature. Use a trusted, previously verified build. The command checks the bundled runtime manifest and signature before packaging. The default output is `outputs/BetterPDF-latest-macOS-arm64.dmg`.

Open the image in Finder and check the left app, right Applications shortcut and arrow. With the volume mounted at its usual path, run `work/dmg-env/bin/python scripts/verify-dmg-layout.py "/Volumes/Better PDF"`. License and status files live under `.Documentation`. The integration suite runs from the mounted read-only application. It does not check notarization or clean-system installation.

## 简体中文

在已安装 Xcode 的 Mac 上准备好离线应用，再执行上面的命令。Python 依赖只用于制作镜像。若只调整安装引导，可向打包命令传入 `--verified-app "/path/to/BPDF.app"`，保留已验证应用及其原有签名。

打开 DMG，检查左侧 BPDF、中间箭头与右侧“应用程序”快捷方式。运行上方布局检查命令可核对图标位置、背景和链接目标。许可与状态文件存放在隐藏的 `.Documentation` 目录。只读镜像回归测试不包含 Apple 公证或全新系统安装验证。
