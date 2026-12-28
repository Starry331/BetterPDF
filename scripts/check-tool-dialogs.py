"""Check the production web UI offline in a disposable browser profile after npm run build."""
import http.server
import os
import shutil
import subprocess
import tempfile
import threading
from pathlib import Path

cwd = Path(__file__).resolve().parents[1]
dest = cwd / 'work' / 'tool-dialogs'
dest.mkdir(exist_ok=True, parents=True)
candidates = [
    shutil.which('google-chrome'), shutil.which('chromium'),
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
]
for key in ('ProgramFiles', 'ProgramFiles(x86)'):
    if key in os.environ:
        candidates.extend(Path(os.environ[key]) / p for p in (
            'Google/Chrome/Application/chrome.exe', 'Microsoft/Edge/Application/msedge.exe'))
chrome = next((str(p) for p in candidates if p and Path(p).is_file()), None)
if not chrome:
    raise SystemExit('Install Chrome, Edge or Chromium to run the dialog tests.')

with tempfile.TemporaryDirectory(dir=dest) as wd:
    temp=Path(wd)
    base=temp/'local'
    shutil.copytree(cwd/'dist',base)
    setup="""<script>
    localStorage.setItem('bpdf-welcome','done')
    const lang=location.search.slice(1)
    localStorage.setItem('bpdf-language',lang)
    localStorage.setItem('bpdf-theme',lang==='zh'?'light':'dark')
    const wait=n=>new Promise(done=>setTimeout(done,n));
    const all=s=>[...document.querySelectorAll(s)];
    const assert=(v,m)=>{if(!v)throw Error(m)};
    window.addEventListener('load',async()=>{
      try{
        await wait(220);
        all('.rail-button')[1].click();await wait(250);
        const cards=all('.tool-card');
        assert(cards.length===40 && new Set(cards.map(b=>b.dataset.tool)).size===40,'tool count '+cards.length);
        let compress;let recognized=0, reader=0;
        for(const b of cards){
          b.click();await wait(180);
          if(['text','fields','note'].includes(b.dataset.tool)){
            const notice=all('.toast')[0]?.textContent;
            assert(notice && notice.includes('PDF'),'reader '+b.dataset.tool);
            all('.toast button')[0].click();await wait(220);reader++;continue;
          }
          const h=all('.tool-dialog h2')[0]?.textContent;
          assert(h && b.textContent.includes(h),'dialog '+h);
          if(all('.sizes').length) {
            compress=b;
            const choices=all('.sizes[role=group] button');
            assert(choices.map(c=>c.textContent).join(',')===(lang==='zh'?'无损,大,中,小,极小':'Lossless,Large,Medium,Small,Smallest'),'labels');
            assert(choices[2].getAttribute('aria-pressed')==='true','default size');
            for(const c of choices){c.click();await wait(30);assert(c.getAttribute('aria-pressed')==='true'&&all('.sizes[role=group] [aria-pressed=true]').length===1,'choice');}
          }
          const ocr=all('.tool-options select').find(s=>s.options[0]?.value==='chi_sim+chi_tra+eng');
          if(ocr){
            assert(ocr.selectedIndex===0,'OCR default');
            assert(Array.from(ocr.options, option=>option.value).join(',')===
              'chi_sim+chi_tra+eng,chi_sim+eng,chi_tra+eng,eng','OCR models');
            for(const i of [1,2,3,0]){
              ocr.selectedIndex=i;
              ocr.dispatchEvent(new Event('change',{bubbles:true}));
              await wait(15);
              assert(ocr.selectedIndex===i,'OCR language');
            }
            recognized++;
          }
          const box=all('.tool-dialog')[0];
          assert(box.scrollWidth<=box.clientWidth+1,'overflow '+h);
          all('.tool-dialog header button')[0].click();await wait(220);
        }
        assert(reader===3,'reader count '+reader);
        assert(recognized===7,'ocr count '+recognized);
        compress.click();await wait(250);
        document.body.dataset.result='ok-'+lang+'-'+cards.length+'-'+recognized;
      }catch(e){document.body.dataset.result='error-'+e.message}
    });
    </script>"""
    f=base/'index.html'
    f.write_text(f.read_text(encoding='utf-8').replace('</head>',setup+'</head>'),encoding='utf-8')
    class Serve(http.server.SimpleHTTPRequestHandler):
        def __init__(self,*a,**kw):super().__init__(*a,directory=str(base),**kw)
        def log_message(self,*a):pass
    with http.server.ThreadingHTTPServer(('127.0.0.1',0),Serve) as www:
        threading.Thread(target=www.serve_forever,daemon=True).start()
        for lang in ['zh','en']:
            p = subprocess.run([
                chrome, '--headless', '--no-first-run', '--no-default-browser-check',
                '--disable-background-networking', '--disable-component-update',
                '--user-data-dir=' + str(temp / ('profile-' + lang)),
                '--force-prefers-reduced-motion','--window-size=1180,800', '--virtual-time-budget=25000', '--dump-dom',
                '--screenshot=' + str(dest / (lang + '.png')),
                f'http://127.0.0.1:{www.server_port}/?{lang}'
            ], capture_output=True, timeout=60, encoding='utf-8', errors='replace')
            msg = p.stdout.partition('data-result="')[2].partition('"')[0][:120]
            if p.returncode or msg != f'ok-{lang}-40-7':
                raise SystemExit(f'{lang} dialog test failed ({p.returncode}) {msg or "no result"}')
            print(msg, flush=True)
        www.shutdown()
