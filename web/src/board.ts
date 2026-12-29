export const columns = {
  waiting_for_response: "Waiting for response",
  waiting_for_checkout: "Waiting for checkout",
  working: "Working",
  in_review: "In review",
  stalled: "Stalled",
  queued: "Queued",
  done: "Done",
} as const;
export type Column = keyof typeof columns;
export type Brand = "claude_code" | "codex";
export const brands = {claude_code: "Claude Code", codex: "Codex"};
export interface RequestInfo {
  id: number; kind: string; source: "signal" | "text"; tool?: string;
  detail: {message?: string; input?: unknown}; asked_at: string; due_at?: string;
}
type Capability="yes"|"no"|"untested";
export interface Card {
  launch_id?:string; no: number; name: string; agent: string; brand: string; brand_name?:string; origin: string; session_id: string;
  kind: string; parent?: string; children: string[]; ticket?: string; repo?: string;
  model?: string; cwd: string; branch?: string; action?: string; summary?: string;
  conflicts?:string[]; stop?:{task:number;reason:string;needs:string;tried:string}; execution: string; stage?: string; needs_you: string[]; column: Column;
  since: string; stalled_reason?: string; not_seen: boolean; tools: string[];
  request?: RequestInfo; can: {checkout?:Capability;answer: Capability;open_terminal: Capability};
}
export interface Board { brands?:Record<string,string>; cards: Card[]; token: string; offline: boolean; failures: Record<string, number> }
export interface EventRow {id:number; at:string;type:string; detail:unknown}
export interface Version {name:string; reason:string;complete:boolean;created_at:string}
export interface Settings {notify:{after_seconds:number;quiet_start?:number;quiet_end?:number};excluded:string[]}
export async function api<T>(path:string, token?:string, body?:unknown, method="POST"):Promise<T>{
  const response=await fetch("/v1/"+path,{method:body===undefined?"GET":method,
    headers:body===undefined?{}:{"Content-Type":"application/json","X-Acb-Token":token??""},
    body:JSON.stringify(body),redirect:"error"});
  if(!response.headers.get("content-type")?.includes("application/json"))throw Error("Run acb open to connect to the local service.");
  const value=await response.json();
  if(!response.ok)throw Error(value.error?.message??"Request failed. Refresh and try again.");
  return value as T;
}
export function elapsed(since:string,now=Date.now()){
  const s=Math.max(0,Math.floor((now-Date.parse(since))/1000));
  return s>=3600?Math.floor(s/3600)+"h "+Math.floor(s/60%60)+"m":s>=60?Math.floor(s/60)+"m "+s%60+"s":s+"s";
}
export function brandName(c:Card){
  return c.brand_name??(Object.hasOwn(brands,c.brand)?brands[c.brand as Brand]:c.brand);
}
export function groups(cards:Card[],byTicket:boolean,filter:string,labels:Record<string,string>=brands){
  const match=(c:Card)=>[brandName(c),c.name,c.agent,c.repo,c.ticket,c.branch,c.model,c.action,c.summary,c.execution].join(" ").toLowerCase().includes(filter.toLowerCase());
  const rows=new Map<string,Card[]>();
  if(!byTicket)for(const brand of Object.values(labels))rows.set(brand,[]);
  const children=new Map<string,Card[]>();
  for(const card of cards)if(card.parent){
    const family=children.get(card.parent)??[];
    family.push(card);children.set(card.parent,family);
  }
  const roots=new Set(cards.filter(c=>!c.parent).map(c=>c.agent));
  const families=new Map<string,Card[]>();
  for(const card of cards){
    if(card.parent&&roots.has(card.parent))continue;
    const family=children.get(card.agent)??[];
    if(![card,...family].some(match))continue;
    families.set(card.agent,family);
    const group=byTicket?card.ticket||"Unassigned":brandName(card);
    const list=rows.get(group)??[];
    const urgent=[card,...family].filter(c=>c.request).sort(oldest)[0];
    list.push(urgent?{...card,column:"waiting_for_response",since:urgent.since}:card);
    rows.set(group,list);
  }
  return {rows,families};
}
export function oldest(a:Card,b:Card){return Date.parse(a.since)-Date.parse(b.since)}
export function risky(request:RequestInfo){
  return /\b(rm|delete|deploy|destroy|push|drop|truncate)\b/i.test(request.tool+" "+JSON.stringify(request.detail.input))
}
