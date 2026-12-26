/** Compositor-only movement. Share one preference observer across all surfaces. */
export type MotionKind = 'page' | 'document' | 'panel' | 'dialog' | 'item' | 'feedback' | 'backdrop';
export type MotionOptions = { key?: unknown; kind?: MotionKind; initial?: boolean };
const presets = {
  page:     {duration: 148, x: 0, y: 5, opacity: .76},
  document: {duration: 128, x: 6, y: 0, opacity: .84},
  panel:    {duration: 144, x: 7, y: 0, opacity: .62},
  dialog:   {duration: 156, x: 0, y: 7, opacity: .42},
  item:     {duration: 116, x: 0, y: 3, opacity: .78},
  feedback: {duration: 128, x: 0, y: 3, opacity: .58},
  backdrop: {duration: 108, x: 0, y: 0, opacity: 0},
} as const;
const curve = 'cubic-bezier(.18,.78,.22,1)';
const query = '(prefers-reduced-motion: reduce)';
const playing = new Set<Animation>();
let preference: MediaQueryList | undefined;
let users = 0;

export function motionSpec(kind: MotionKind='page', reduced=false) {
  const preset = presets[kind];
  return {...preset, duration: reduced ? 0 : preset.duration};
}

function reduce() {
  if (!preference?.matches) return;
  for (const animation of playing) animation.cancel();
  playing.clear();
}

function frames(kind: MotionKind, direction: number): Keyframe[] {
  const {x,y,opacity} = presets[kind];
  if (!x && !y) return [{opacity}, {opacity:1}];
  return [
    {opacity, transform:`translate3d(${direction*x}px,${y}px,0)`},
    {opacity:1, transform:'translate3d(0,0,0)'}
  ];
}

export function motion(node: HTMLElement, options: MotionOptions={}) {
  if (!users++) {
    preference = matchMedia(query);
    preference.addEventListener('change', reduce);
  }
  let running: Animation | undefined;
  let current = options;
  function stop() {
    if (!running) return;
    playing.delete(running);
    running.cancel();
    running = undefined;
  }
  function play(direction=1) {
    stop();
    if (preference?.matches || !node.animate) return;
    const kind = current.kind ?? 'page';
    const animation = node.animate(frames(kind,direction), {duration:presets[kind].duration,easing:curve});
    playing.add(animation);
    running = animation;
    animation.onfinish = animation.oncancel = () => {
      playing.delete(animation);
      if (running === animation) running = undefined;
    };
  }
  if (options.initial !== false) play();
  return {
    update(next: MotionOptions) {
      if (next.key === current.key && next.kind === current.kind) return;
      const reverse = typeof next.key === 'number' && typeof current.key === 'number' && next.key < current.key;
      current = next;
      play(reverse ? -1 : 1);
    },
    destroy() {
      stop();
      if (!--users) {
        preference?.removeEventListener('change', reduce);
        preference = undefined;
      }
    }
  };
}

/** Individual translate preserves CSS centering without a synchronous layout read. */
export function surfaceTransition(node: HTMLElement, options: {kind?: MotionKind; exit?: boolean}={}) {
  const s = motionSpec(options.kind ?? 'dialog', (preference ?? matchMedia(query)).matches);
  const individual = typeof CSS !== 'undefined' && CSS.supports('translate','1px 1px');
  const base = !individual && s.duration && (s.x || s.y) ? getComputedStyle(node).transform : 'none';
  return {
    duration: options.exit ? Math.min(96,s.duration) : s.duration,
    easing: options.exit ? (t:number)=>t*t : (t:number)=>1-(1-t)**3,
    css(t:number) {
      if (!s.duration || (!s.x && !s.y)) return `opacity:${t}`;
      const x=(1-t)*s.x, y=(1-t)*s.y;
      return individual ? `opacity:${t};translate:${x}px ${y}px`
        : `opacity:${t};transform:${base==='none'?'':base+' '}translate3d(${x}px,${y}px,0)`;
    }
  };
}
