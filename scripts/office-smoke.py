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
    with subprocess.Popen([cli, request], stdout=subprocess.PIPE,stderr=subprocess.PIPE,encoding='utf-8',env=dict(os.environ,BPDF_OFFICE_SMOKE='1')) as child:
        try:
            out,err=child.communicate(timeout=9 if data.get('tool')=='ppt_pdf' and os.getenv('BPDF_FIXTURE_GDB') else 165)
        except subprocess.TimeoutExpired:
            if os.environ.get('GITHUB_ACTIONS')=='true' and os.getenv('BPDF_FIXTURE_GDB') and data.get('tool')=='ppt_pdf':
                # The foreground CLI owns this single synthetic conversion.
                # Report module and routine names only, never argument values.
                find_child = """$all=Get-CimInstance Win32_Process; $ids=@(%d);for($i=0;$i -lt 5;$i++){$ids=@($all|Where-Object {$ids -contains $_.ParentProcessId}|ForEach-Object {$_.ProcessId});$all|Where-Object {$ids -contains $_.ProcessId -and $_.Name -eq 'bpdf-worker.exe'}|ForEach-Object {$_.ProcessId}}"""%child.pid
                ids=subprocess.check_output(['pwsh','-NoProfile','-Command',find_child],text=True,timeout=6).split()
                for pid in ids[-1:]:
                    if not pid.isdecimal():continue
                    trace=subprocess.run([os.environ['BPDF_FIXTURE_GDB'],'-nx','-batch','-iex','set auto-load off','-iex','set debuginfod enabled off','-ex','set print frame-arguments none','-ex','attach '+pid,'-ex','thread apply all bt 24','-ex','detach'],capture_output=True,text=True,errors='replace',timeout=14)
                    for line in trace.stdout.splitlines():
                        if line.startswith('Thread '):print('Fixture thread')
                        if line.startswith('#'):print(line.split('(')[0].split(' at ')[0][:135],line.rsplit('\\',1)[-1][:50] if ' from ' in line else '')
                    print('Fixture diagnostics',trace.returncode,flush=True)
                print('Active presentation workers',len(ids),flush=True)
            try:out,err=child.communicate(timeout=130)
            except subprocess.TimeoutExpired:
                child.kill()
                raise
        result=subprocess.CompletedProcess(child.args,child.returncode,out,err)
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
            page = invoke(folder, action='page', page=0, input=target)
            if not any('Notebook' in line['text'] for line in page['lines']):
                raise RuntimeError('Office conversion lost table text')
            print(f'PASS {suffix} round trip preserved text', flush=True)
        except (RuntimeError, subprocess.TimeoutExpired) as error:
            failures.append(suffix)
            print(f'FAIL {suffix}: {error}', flush=True)
    if failures:
        raise RuntimeError('Failed conversions: ' + ', '.join(failures))
