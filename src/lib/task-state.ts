import type {Task} from './types';
export const terminal=(task:Task)=>['completed','failed','cancelled'].includes(task.state);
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

// Ignore late events and in-flight list replies after a successful clear.
// Keep only opaque IDs, bounded by the same limit as the native task list.
export class TaskHistory {
 private cleared=new Set<string>();
 clear(current:Task[],ids:string[]){
  for(const id of ids)this.cleared.add(id);
  if(this.cleared.size>200)this.cleared=new Set([...this.cleared].slice(-200));
  return current.filter(task=>!this.cleared.has(task.id));
 }
 merge(current:Task[],incoming:Task[]){
  return mergeTasks(current,incoming.filter(task=>!this.cleared.has(task.id)));
 }
}
