#!/usr/bin/env python3
"""Bundle the Rust parser alongside the native engines; never download at runtime."""
import os
from pathlib import Path
import shutil
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
env = dict(os.environ)
if sys.platform == 'darwin':
    env['MACOSX_DEPLOYMENT_TARGET'] = '14.0'
subprocess.run(['cargo', 'build', '--locked', '--release', '--manifest-path',
                str(root / 'src-tauri/Cargo.toml'), '--bin', 'bpdf-worker'], cwd=root, env=env, check=True)
name = 'bpdf-worker' + ('.exe' if sys.platform == 'win32' else '')
source = root / 'src-tauri/target/release' / name
destination = root / 'src-tauri/resources/runtime/bin' / name
destination.parent.mkdir(parents=True, exist_ok=True)
staged = destination.with_name(destination.name + ".pending")
shutil.copy2(source, staged)
if sys.platform == 'darwin':
    subprocess.run(['codesign', '--force', '--sign', '-', str(staged)], check=True)
os.replace(staged, destination)
subprocess.run([sys.executable, str(root / 'scripts/runtime-manifest.py')], cwd=root, check=True)
