import themes from './themes.json';
export const accents:Record<string,[string,string]>={blue:['#255ac9','#95b9ff'],jade:['#00675b','#69dfc9'],iris:['#6741bc','#c8acff'],rose:['#aa315e','#ffacd0']};
export function applyAppearance(id:string, night:boolean, darkSystem:boolean, accent:string) {
 const root=document.documentElement;
 const selected=themes.find(t=>t.id===id) ?? themes[darkSystem?1:0];
 const dark=selected.dark || !!selected.scene && night;
 const palette=dark&&!selected.dark?themes[1]:selected;
 const ink='#'+palette.ink, surface='#'+palette.surface;
 const active=accents[accent]?.[dark?1:0]??'#'+palette.accent;
 const blend=(color:string,amount:number)=>`color-mix(in srgb, ${color} ${amount}%, ${surface})`;
 const vars={bg:'#'+palette.bg,surface,text:ink,blue:active,'blue-soft':blend(active,13),
   soft:blend(ink,5),line:blend(ink,15),muted:blend(ink,68),secondary:blend(ink,78),
   canvas:blend(ink,dark?3:12),wallpaper:selected.scene?`url('/themes/${selected.id}-${night?'night':'day'}.jpg')`:'none'};
 for(const [key,val] of Object.entries(vars))root.style.setProperty('--'+key,val);
 root.dataset.theme=dark?'dark':'light';
 root.dataset.scene=selected.scene?'yes':'no';
 root.style.colorScheme=dark?'dark':'light';
}
