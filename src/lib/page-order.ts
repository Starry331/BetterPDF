/** Page numbers are 1-based, including the unpaired front on an odd-sized stack. */
export function pageOrder(count:number,kind:'odd'|'even'|'duplex'|'reverse'){
 if(!Number.isInteger(count)||count<1||count>20000)throw new RangeError('Invalid page count');
 const result:number[]=[];
 for(let i=0;i<count;i++){
  if(kind==='duplex')result.push(i%2===0?1+i/2:count-Math.floor(i/2));
  else if(kind==='reverse')result.push(count-i);
  else if(i%2===(kind==='odd'?0:1))result.push(i+1);
 }
 return result;
}
