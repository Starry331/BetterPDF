// The picker and the OS drop event must apply the same all-or-nothing policy.
export function selectInputs(current:string[],incoming:string[],extensions:string[],multiple:boolean){
 const paths=[...new Set(incoming)];
 if(!paths.length || paths.some(path=>{
  const name=path.split(/[\/\\]/).pop() || '';
  const dot=name.lastIndexOf('.');
  return dot<=0 || !extensions.includes(name.slice(dot+1).toLowerCase());
 }))return 'unsupported';
 if(!multiple&&paths.length>1)return 'single';
 return multiple?[...new Set([...current,...paths])]:paths;
}

export function pageRange(value:string){
 return value.normalize('NFKC').trim().replace(/[、，]/g,',').replace(/[–—−]/g,'-');
}
