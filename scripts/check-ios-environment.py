#!/usr/bin/env python3
"""Read-only iOS prerequisites check. Never installs tools or changes Xcode selection."""
import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess


def command(args, env=None):
    try:
        result = subprocess.run(args, capture_output=True, text=True, timeout=30, env=env)
        return result.stdout.strip() if result.returncode == 0 else None
    except (OSError, subprocess.TimeoutExpired):
        return None


def check():
    checks = []
    def record(name, value, remediation):
        checks.append({'name': name, 'ready': bool(value), 'value': value,
                       'remediation': None if value else remediation})
    record('macOS build host', platform.system() == 'Darwin', 'Use a Mac with full Xcode.')
    developer = os.environ.get('DEVELOPER_DIR') or command(['xcode-select', '-p'])
    xcode = developer and (Path(developer) / 'usr/bin/xcodebuild').is_file()
    record('Full Xcode', developer if xcode else None,
           'Install Xcode, launch it to complete setup, and select its Developer directory.')
    for sdk in ('iphoneos', 'iphonesimulator'):
        path = command(['xcrun', '--sdk', sdk, '--show-sdk-path']) if xcode else None
        record(sdk + ' SDK', path if path and Path(path).is_dir() else None,
               'Install the iOS platform components in Xcode Settings > Components.')
    installed = set((command(['rustup', 'target', 'list', '--installed']) or '').splitlines())
    for target in ('aarch64-apple-ios', 'aarch64-apple-ios-sim'):
        record(target, target if target in installed else None, 'Run: rustup target add ' + target)
    for tool in ('cmake', 'ninja'):
        record(tool, shutil.which(tool), 'Install ' + tool + ' for native-library builds.')
    return {'ready': all(item['ready'] for item in checks), 'checks': checks,
            'note': 'Environment readiness is not feature, signing, native-library or device acceptance.'}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    report = check()
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        for item in report['checks']:
            print(('OK' if item['ready'] else 'MISSING') + ': ' + item['name'])
            if item['remediation']:
                print('  ' + item['remediation'])
        print(report['note'])
    raise SystemExit(0 if report['ready'] else 1)
