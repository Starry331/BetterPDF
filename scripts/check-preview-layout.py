"""Exercise the real desktop dialog with long synthetic matches and a mock file bridge."""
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
    const sample=(w,h)=>'data:image/svg+xml,'+encodeURIComponent(
      '<svg xmlns="http://www.w3.org/2000/svg" width="'+w+'" height="'+h+'"><rect width="100%" height="100%" fill="white"/><circle cx="50%" cy="48%" r="20%" stroke="navy" stroke-width="12" fill="none"/><text x="60" y="120" font-size="55">BPDF 1.0.3</text></svg>');
    window.__TAURI_INTERNALS__={
      metadata:{currentWindow:{label:'main'},currentWebview:{label:'main'}},
      transformCallback:()=>1,convertFileSrc:value=>value,
      invoke:async (cmd,args)=>{
        if(cmd==='plugin:dialog|open')return ['/test/'+'x'.repeat(190)+'.pdf'];
        if(cmd==='watermark_suggestions')return {sampled:32,total:1000,warnings:['A'.repeat(600)],
          candidates:Array.from({length:40},(_,i)=>({text:String(i)+'BPDF'.repeat(130),kind:'text',hash:'',region:[i,0,1,1],page:0,pages:[0,1,2]}))};
        if(cmd==='watermark_candidates')return {
          bounds:[10,20,810,1220],image:sample(800,1200),
          candidates:[{id:0,hash:'fixture',rect:[210,320,610,620]}]
        };
        if(cmd==='preview_task'){
          const landscape=args.options.watermarkText.startsWith('1');
          const page=landscape?sample(1600,950):sample(950,1600);
          return {image:page,original:page,pages:1000,selected:1000,affected:305,instances:523,message:'First selected page'};
        }
        if(cmd==='plugin:event|listen')return 1;
        if(cmd.includes('fullscreen'))return false;
        return [];
      }
    };
    const wait=n=>new Promise(done=>setTimeout(done,n));
    const all=s=>[...document.querySelectorAll(s)];
    const assert=(v,m)=>{if(!v)throw Error(m)};
    window.addEventListener('load',async()=>{
      try{
        await wait(220);
        all('.rail-button')[1].click();await wait(250);
        const cards=all('.tool-card');
        assert(cards.length===40 && new Set(cards.map(b=>b.dataset.tool)).size===40,'tool count '+cards.length);

        const menu=cards.find(b=>b.dataset.tool==='remove_watermark');
        menu.click();await wait(270);
        const q=sel=>document.querySelector(sel);
        const box=q('.tool-dialog'),panel=q('.preview-panel'),settings=q('.tool-options');
        const width=panel.clientWidth;
        q('.empty-input').click();await wait(50);
        q('.detect').click();await wait(90);
        const choices=all('.watermark-suggestions button');
        assert(choices.length===40,'matches '+choices.length);
        assert(panel.clientWidth===width,'preview changed width');
        assert(settings.scrollHeight>settings.clientHeight,'expected overflow test');
        const stable=()=>{
          for(const e of [box,settings,panel,q('.dialog-body'),q('.watermark-suggestions')])
            assert(e.scrollWidth<=e.clientWidth+1,'overflow '+e.className+' '+e.clientWidth+' '+e.scrollWidth);
          assert(width>box.clientWidth*.52,'preview too narrow '+width);
          assert(box.getBoundingClientRect().bottom<=innerHeight,'footer clipped');
        };
        stable();
        for (const i of [0,1]) {
          choices[i].click();await wait(130);
          const stage=q('.preview-stage'),image=q('.preview-stage img');
          assert(stage && image.naturalWidth>0,'no auto preview');
          assert(stage.clientHeight>=innerHeight*.44,'preview too short '+stage.clientHeight+' in '+innerHeight);
          assert(getComputedStyle(image).objectFit==='contain','preview aspect');
          assert(panel.scrollHeight<=panel.clientHeight+1,'preview vertical overflow');
          const top=stage.getBoundingClientRect().top;
          settings.scrollTop=settings.scrollHeight;
          assert(stage.getBoundingClientRect().top===top,'preview scrolled');
          settings.scrollTop=0;
          stable();
          q('.switch-views button').click();await wait(40);
          assert(q('.switch-views button').getAttribute('aria-pressed')==='true','original');
          stage.click();
          for(let j=0;j<40&&!q('dialog[open] img.fit')?.naturalWidth;j++)await wait(25);
          assert(q('dialog[open] img.fit'),'fullscreen');
          const range=q('dialog[open] input[type=range]');
          const large=q('dialog[open] img');
          const ratio=large.naturalWidth/large.naturalHeight;
          const frame=large.parentElement;
          const fit=Math.min(frame.clientWidth,frame.clientHeight*ratio);
          range.value='2';
          range.dispatchEvent(new Event('input',{bubbles:true}));await wait(80);
          assert(Math.abs(large.clientWidth-fit*2)<3,'zoom size '+large.clientWidth+' '+fit);
          assert(Math.abs(large.clientWidth-large.clientHeight*ratio)<3,'zoom ratio');
          q('dialog[open] header button:last-child').click();
          await wait(80);assert(!q('dialog[open]'),'close comparison');
        }
        const type=q('.tool-options select');
        type.value='image';
        type.dispatchEvent(new Event('change',{bubbles:true}));await wait(50);
        q('.tool-options > button.secondary:not(.detect)').click();await wait(90);
        const plot=q('.watermark-picker'),target=q('.watermark-picker button');
        assert(plot && target,'missing image picker');
        const rect=plot.getBoundingClientRect(),pos=target.getBoundingClientRect();
        assert(rect.width>100 && Math.abs(rect.width*1.5-rect.height)<2,'picker aspect');
        assert(Math.abs(pos.width-rect.width/2)<2 && Math.abs(pos.height-rect.height/4)<2,'box dimensions');
        assert(Math.abs(pos.left-rect.left-rect.width/4)<2 && Math.abs(pos.top-rect.top-rect.height/4)<2,'box origin');
        target.click();await wait(60);
        assert(target.getAttribute('aria-pressed')==='true','image selection');
        stable();
        document.body.dataset.result='layout-ok-'+lang;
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
        for lang,viewport in [('zh','880,600'),('en','1024,680'),('zh','1440,900')]:
            p = subprocess.run([
                chrome, '--headless', '--no-first-run', '--no-default-browser-check',
                '--disable-background-networking', '--disable-component-update',
                '--user-data-dir=' + str(temp / ('profile-' + viewport)),
                '--force-prefers-reduced-motion','--window-size='+viewport, '--virtual-time-budget=25000', '--dump-dom',
                '--screenshot=' + str(dest / ('watermark-'+viewport+'.png')),
                f'http://127.0.0.1:{www.server_port}/?{lang}'
            ], capture_output=True, timeout=60, encoding='utf-8', errors='replace')
            msg = p.stdout.partition('data-result="')[2].partition('"')[0][:120]
            if p.returncode or msg != f'layout-ok-{lang}':
                raise SystemExit(f'{lang} dialog test failed ({p.returncode}) {msg or "no result"}')
            print(msg,viewport, flush=True)
        www.shutdown()
