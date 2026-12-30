import {oldest,type Card} from "./board";

export interface Session {
  id:number; title:string; ticket?:string; agent?:number; demo?:boolean; pinned:boolean;
  archived:boolean; paused:boolean; connected:boolean; updated:string; unread:number; running:boolean;
  latest?:Turn["state"]; pending:number;
}
export interface Turn {
  id:number; body:string; shortcut?:string; instructions?:string; coding?:boolean;
  state:"queued"|"running"|"answered"|"cancelled"|"failed"|"interrupted"|"launched";
  notice?:string; progress?:string; reply?:string; created:string; finished?:string;
}
export interface ActivityRow {id:number; agent:number; at:string; event:string; tool?:string; files?:string[]; message?:string}
export interface Procedure {name:string; body:string; builtin:boolean}
export interface WorkspacePage {
  head?:Turn; launch_id?:string; unread_through?:number;
  default?:{brand:string;preset:string;folder:string};
  sessions:Session[]; library:Procedure[]; turns:Turn[]; activity:ActivityRow[]; targets:number[]; notify:boolean;
}
export function shortcut(text:string,library:Procedure[]) {
  const start=text.trimStart().toLowerCase()+" ";
  return library.filter(p=>start.startsWith("\\"+p.name+" ")).sort((a,b)=>b.name.length-a.name.length)[0];
}
export function group(session:Session,cards:Card[]){
  const root=cards.find(c=>c.no===session.agent);
  return root?[root,...cards.filter(c=>c.no!==root.no && c.session_id===root.session_id)]:[];
}
export function available(sessions:Session[],targets:number[],cards:Card[]) {
  const busy=new Set(sessions.map(s=>s.agent));
  return cards.filter(c=>!c.parent && targets.includes(c.no) && !busy.has(c.no));
}
export function attention(cards:Card[]) {
  return cards.filter(c=>c.request || c.column.startsWith("waiting") || c.stop || c.column==="stalled").sort(oldest);
}
export function status(s:Session,cards:Card[]){
  if(attention(group(s,cards)).length)return "Needs you";
  if(s.archived)return "Archived";
  if(s.paused)return "Paused";
  if(s.demo)return "Simulation";
  if(!s.agent)return s.latest==="launched"?"Check launch":"Saved locally";
  if(!s.connected)return "Disconnected";
  if(s.running)return "Working";
  if(s.pending)return "Queued";
  return s.unread?"New reply":"Ready";
}
