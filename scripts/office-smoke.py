"""Run the production Office conversion worker before building a desktop installer."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
cli = Path(os.getenv("BPDF_TEST_CLI", root / "src-tauri/target/debug" / ("bpdf-cli.exe" if os.name == "nt" else "bpdf-cli")))


def invoke(directory, **data):
    request = directory / 'request.json'
    request.write_text(json.dumps(data), encoding='utf-8')
    result = subprocess.run([cli, request], capture_output=True, timeout=165, encoding='utf-8', env=dict(os.environ, BPDF_OFFICE_SMOKE='1'))
    if not result.stdout:
        raise RuntimeError(f'CLI failed with code {result.returncode}')
    report = json.loads(result.stdout)
    if not report['ok']:
        raise RuntimeError(report.get('error', 'Task failed'))
    return report['result']


with tempfile.TemporaryDirectory(prefix="BPDF 兼容 ") as temp:
    folder = Path(temp)
    source = str(folder / 'test.pdf')
    resources = Path(os.getenv("BPDF_RESOURCES", root / "src-tauri/resources"))
    mutool = resources / "runtime/bin" / ("mutool.exe" if os.name == "nt" else "mutool")
    subprocess.run([mutool, "run", root / "tests/fixtures.js", source], check=True, timeout=20)
    failures = []
    for suffix, tool in [('docx', 'word_pdf'), ('pptx', 'ppt_pdf'), ('xlsx', 'excel_pdf')]:
        editable = str(folder / f'中文.v2.{suffix}')
        target = str(folder / f'{suffix}.pdf')
        try:
            invoke(folder, mode='job', tool='to_' + suffix, inputs=[source], output=editable, options={})
            print(f'Editable {suffix} created', flush=True)
            invoke(folder, mode='job', tool=tool, inputs=[editable], output=target, options={})
            result = invoke(folder, action='info', input=target)
            if result['pages'] < 1 or (suffix == 'pptx' and result['pages'] != 3):
                raise RuntimeError('Unexpected number of pages')
            for index in range(3 if suffix == 'pptx' else 1):
                page = invoke(folder, action='page', page=index, input=target)
                text = ''.join(''.join(line['text'].split()) for line in page['lines'])
                if 'Notebook' not in text:
                    raise RuntimeError(f'Office conversion lost table text on page {index + 1}')
                if suffix == 'pptx' and f'Page{index + 1}' not in text:
                    raise RuntimeError(f'Missing or out-of-order slide {index + 1}')
            print(f'PASS {suffix} round trip preserved text', flush=True)
        except (RuntimeError, subprocess.TimeoutExpired) as error:
            failures.append(suffix)
            print(f'FAIL {suffix}: {error}', flush=True)
    if failures:
        raise RuntimeError('Failed conversions: ' + ', '.join(failures))
