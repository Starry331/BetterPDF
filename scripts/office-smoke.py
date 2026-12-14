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
    result = subprocess.run([cli, request], capture_output=True, timeout=165, encoding='utf-8')
    if not result.stdout:
        raise RuntimeError(f'CLI failed with code {result.returncode}')
    report = json.loads(result.stdout)
    if not report['ok']:
        raise RuntimeError(report.get('error', 'Task failed'))
    return report['result']


with tempfile.TemporaryDirectory(prefix="BPDF 兼容 ") as temp:
    folder = Path(temp)
    source = str(folder / 'test.pdf')
    editable = str(folder / '中文.v2.docx')
    target = str(folder / 'result.pdf')
    invoke(folder, action='fixture', pages=1, output=source)
    invoke(folder, mode='job', tool='to_docx', inputs=[source], output=editable, options={})
    print('Editable DOCX created', flush=True)
    invoke(folder, mode='job', tool='word_pdf', inputs=[editable], output=target, options={})
    page = invoke(folder, action='page', page=0, input=target)
    if not any('BPDF Test' in line['text'] for line in page['lines']):
        raise RuntimeError('Office conversion lost editable text')
    print('Office round trip preserved text')
