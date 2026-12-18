// Only reusable, non-document-specific controls are persisted. No paths or passwords.
const numbers=['angle','width','height','left','top','right','bottom','chunk','dpi','size','opacity'];
export const compressionPresets=[
 {id:'lossless',dpi:0,zh:'无损',hint:'保留原图质量，仅优化文件结构。',hintEn:'Preserve image quality. Only optimize the PDF structure.',en:'Lossless'},
 {id:'standard',dpi:240,zh:'大',hint:'保留更多图片细节，适合打印。',hintEn:'Keep more detail for printing.',en:'Large'},
 {id:'balanced',dpi:150,zh:'中',hint:'兼顾清晰度与大小，适合日常阅读。',hintEn:'Balance detail and size for everyday reading.',en:'Medium'},
 {id:'compact',dpi:110,zh:'小',hint:'进一步缩小图片，适合分享。',hintEn:'Reduce image size for sharing.',en:'Small'},
 {id:'screen',dpi:72,zh:'极小',hint:'优先减小体积，小字可能模糊。',hintEn:'Prioritize file size. Fine print may blur.',en:'Smallest'}
];
const enums:Record<string,string[]>={quality:compressionPresets.map(p=>p.id),language:['eng','chi_sim+eng','chi_tra+eng','chi_sim+chi_tra+eng'],colorMode:['gray','mono']};
export function safePreset(value:unknown):Record<string,number|string|boolean>{
 if(!value||typeof value!=='object'||Array.isArray(value))return {};const input=value as Record<string,unknown>,out:Record<string,number|string|boolean>={};
 for(const key of numbers){const n=input[key];if(typeof n==='number'&&Number.isFinite(n)&&Math.abs(n)<=100000)out[key]=n;}
 for(const [key,allowed] of Object.entries(enums)){const v=input[key];if(typeof v==='string'&&allowed.includes(v))out[key]=v;}
 if(typeof input.quality==='string' && ['light','fine','print'].includes(input.quality))out.quality='standard';
 if(typeof input.autoRotate==='boolean')out.autoRotate=input.autoRotate;return out;
}
