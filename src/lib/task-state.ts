import type {Task} from './types';
const terminal=(task:Task)=>['completed','failed','cancelled'].includes(task.state);
// A list response may have been captured before a newer progress event arrived.
export function mergeTasks(current:Task[],incoming:Task[]):Task[]{
 const tasks=new Map(current.map(task=>[task.id,task]));
 for(const next of incoming){
  const old=tasks.get(next.id);
  if(old){
   if(terminal(old)&&!terminal(next))continue;
   if(old.revision!==undefined&&next.revision!==undefined&&next.revision<old.revision)continue;
   if(old.state==='running'&&next.state==='queued')continue;
   if(old.state==='running'&&next.state==='running'&&next.progress<old.progress)continue;
  }
  tasks.set(next.id,next);
 }
 return [...tasks.values()].slice(-200);
}
