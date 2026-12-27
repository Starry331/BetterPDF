"""Reproduce the 1.0.2 search measurements. Run after npm ci and fetching v1.0.1."""
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
MATCHER = 'src-tauri/crates/bpdf-core/src/search.rs'


def baseline(file):
    return subprocess.check_output(['git', 'show', 'v1.0.1:' + file], cwd=ROOT)


def run(*args):
    subprocess.run(args, cwd=ROOT, check=True)


# Both versions share the executable and the same strings. Exclude extraction,
# pattern compilation and display from the measured work.
RUST = r"""
mod before;
mod after;
use std::{hint::black_box, time::Instant};

fn sample(mut f: impl FnMut() -> Option<String>) -> f64 {
    let start = Instant::now();
    for _ in 0..128 { black_box(f()); }
    start.elapsed().as_secs_f64() * 1e6 / 128.
}

fn main() {
    for (title, line, needle) in [
        ("Latin", "Shipments from the northern terminal arrived in the afternoon.", "archive"),
        ("Mixed", "从南部出发的夜间航班计划在星期六下午抵达。Flight No. 001.", "档案查询"),
    ] {
        let page = (line.to_string() + "\n").repeat(100);
        let old = before::Query::new(needle,true).unwrap();
        let new = after::Query::new(needle,true).unwrap();
        let a = || old.first_line(black_box(&page));
        let b = || new.first_line(black_box(&page));
        assert!(a().is_none() && b().is_none());
        let found = format!("{}{}",page,needle);
        assert_eq!(old.first_line(&found),new.first_line(&found));
        let (mut x, mut y) = (vec![],vec![]);
        for i in 0..12 {
            let (left,right) = if i%2==0 {(sample(a),sample(b))}
                else {let right=sample(b); (sample(a),right)};
            if i>0 { x.push(left); y.push(right); }
        }
        x.sort_by(f64::total_cmp);
        y.sort_by(f64::total_cmp);
        println!("{title} fuzzy miss (us/page) {:.3} -> {:.3}, {:.2}x",x[5],y[5],x[5]/y[5]);
    }
}
"""

# Use an identical catalogue to isolate the filtering change. Reuse the old
# predicate directly from the tag. A 64-key cycle evicts the 48-key cache.
JS = r"""
import {tools,searchTools} from './bundle.mjs';
import assert from 'node:assert/strict';
import {performance} from 'node:perf_hooks';
const category="all";
const old=query=>PREDICATE;
const current=query=>searchTools(query,category);
const common=['压缩','裁剪','旋转','拆分','去水印','合并','表单','页码'];
const misses=Array.from({length:64},(_,i)=>'unmatched'+i);
const warm=['压缩','裁剪','旋转','拆分','合并','页码'];
for (const q of common) {
  const ids=new Set(current(q).map(t=>t.id));
  for(const t of old(q))assert(ids.has(t.id),q);
}
for(const q of warm)assert(current(q).length>0 && old(q).length>0);
for(const q of misses)assert(old(q).length===0 && current(q).length===0);
let sum=0;
function sample(fn,keys){
  const start=performance.now();
  for(let i=0;i<12000;i++)sum+=fn(keys[i%keys.length]).length;
  return (performance.now()-start)*1000/12000;
}
for(const keys of [misses,warm]){
  const a=[],b=[];
  for(let i=0;i<14;i++){
    if(i%2){a.push(sample(old,keys));b.push(sample(current,keys))}
    else {b.push(sample(current,keys));a.push(sample(old,keys))}
  }
  const median=xs=>xs.slice(3).sort((a,b)=>a-b)[5];
  const x=median(a),y=median(b);
  console.log(keys.length,'tool queries (us/query)',x.toFixed(3),'->',y.toFixed(3),(x/y).toFixed(2)+'x');
}
assert(sum>0);
"""


def main():
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)
        (path/'before.rs').write_bytes(baseline(MATCHER))
        (path/'after.rs').write_bytes((ROOT/MATCHER).read_bytes())
        (path/'bench.rs').write_text(RUST)
        run('rustc', '--edition=2021', '-O', path/'bench.rs', '-o', path/'bench')
        run(path/'bench')
        old = baseline('src/App.svelte').decode()
        predicate = old.split('const filteredTools=$derived(', 1)[1].split(');', 1)[0]
        assert predicate.startswith('tools.filter(') and predicate.endswith(')')
        (path/'bench.mjs').write_text(JS.replace('PREDICATE', predicate))
        # Bundle in memory so this leaves no files under src.
        subprocess.run(['node', '-e', """
          require('esbuild').buildSync({
            stdin:{contents:"export {tools} from './src/lib/catalog'; export {searchTools} from './src/lib/tool-search';",
                   resolveDir:process.cwd()},format:'esm', platform:'node',bundle:true,outfile:process.argv[1]
          })
        """, path/'bundle.mjs'], cwd=ROOT, check=True)
        run('node', path/'bench.mjs')


if __name__ == '__main__':
    main()
