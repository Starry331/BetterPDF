// Only reusable, non-document-specific controls are persisted. No paths or passwords.
const numbers=['angle','width','height','left','top','right','bottom','chunk','dpi','size','opacity'];
export const compressionPresets=[
 {id:'lossless',dpi:0,zh:'无损 · 保留原图',en:'Lossless · original images'},
 {id:'light',dpi:450,zh:'轻度 · 高清保留',en:'Light · high detail'},
 {id:'fine',dpi:360,zh:'精细 · 清晰图文',en:'Fine · detailed graphics'},
 {id:'print',dpi:300,zh:'打印',en:'Print'},
 {id:'standard',dpi:240,zh:'标准',en:'Standard'},
 {id:'balanced',dpi:150,zh:'均衡 · 屏幕阅读',en:'Balanced · screen reading'},
 {id:'compact',dpi:110,zh:'紧凑 · 分享',en:'Compact · sharing'},
 {id:'screen',dpi:72,zh:'最小体积',en:'Smallest'}
];
const enums:Record<string,string[]>={quality:compressionPresets.map(p=>p.id),language:['eng','chi_sim+eng','chi_tra+eng','chi_sim+chi_tra+eng'],colorMode:['gray','mono']};
export function safePreset(value:unknown):Record<string,number|string|boolean>{
 if(!value||typeof value!=='object'||Array.isArray(value))return {};const input=value as Record<string,unknown>,out:Record<string,number|string|boolean>={};
 for(const key of numbers){const n=input[key];if(typeof n==='number'&&Number.isFinite(n)&&Math.abs(n)<=100000)out[key]=n;}
 for(const [key,allowed] of Object.entries(enums)){const v=input[key];if(typeof v==='string'&&allowed.includes(v))out[key]=v;}
 if(typeof input.autoRotate==='boolean')out.autoRotate=input.autoRotate;return out;
}
