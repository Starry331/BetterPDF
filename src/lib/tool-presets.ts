// Only reusable, non-document-specific controls are persisted. No paths or passwords.
const numbers=['angle','width','height','left','top','right','bottom','chunk','dpi','size','opacity'];
const enums:Record<string,string[]>={quality:['lossless','screen','balanced','print'],language:['eng','chi_sim','chi_tra','chi_sim+chi_tra+eng'],colorMode:['gray','mono']};
export function safePreset(value:unknown):Record<string,number|string|boolean>{
 if(!value||typeof value!=='object'||Array.isArray(value))return {};const input=value as Record<string,unknown>,out:Record<string,number|string|boolean>={};
 for(const key of numbers){const n=input[key];if(typeof n==='number'&&Number.isFinite(n)&&Math.abs(n)<=100000)out[key]=n;}
 for(const [key,allowed] of Object.entries(enums)){const v=input[key];if(typeof v==='string'&&allowed.includes(v))out[key]=v;}
 if(typeof input.autoRotate==='boolean')out.autoRotate=input.autoRotate;return out;
}
