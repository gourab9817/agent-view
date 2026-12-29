import { useState } from "react";
import { CircleHelp, FileCheck2, Play, ScanEye, TriangleAlert, Clock3, Check, ChevronRight, Terminal, GripVertical } from "lucide-react";
import { columns, elapsed, groups, oldest, type Card, type Column } from "./board";

const icons = {waiting_for_response:CircleHelp,waiting_for_checkout:FileCheck2,working:Play,in_review:ScanEye,stalled:TriangleAlert,queued:Clock3,done:Check};
interface Props {
  labels?:Record<string,string>; disconnected?:boolean; cards:Card[]; filter:string; byTicket:boolean; open:(c:Card)=>void;
  move:(c:Card,ticket:string)=>void;
}
function AgentCard({card:c,family,open}:{card:Card;family:Card[];open:Props["open"]}){
 const req=c.request;
 const info=[c.ticket,c.repo || c.cwd,c.branch,c.model].filter(Boolean).join(" · ");
 const access=c.can.answer==="yes"?"Answer here":c.can.open_terminal==="yes"?"Terminal":c.can.open_terminal==="untested"?"Unknown":"Watch only";
 const input=req?.detail.input;
 const command=input && typeof input==="object" && "command" in input ? String(input.command):null;
 return <article className="agent" draggable onDragStart={e=>e.dataTransfer.setData("text/acb",c.agent)}>
    <button className="card-main" data-card={c.agent} onClick={()=>open(c)}>
      <span className="line"><strong title={c.origin}>{c.name}</strong><span className="mono">{c.agent}</span></span>
      <span className="truncate subtle" title={info}>{info}</span>
      {c.conflicts?.map(w=><span key={w} className="warning">{w}</span>)}
      {c.stop&&<strong>Stopped · {c.stop.reason}</strong>}
      {command?<code>{command}</code>:<span className="truncate">{c.stalled_reason||req?.detail.message||c.action||c.summary||c.execution}</span>}
      <span className="line subtle"><span>{c.kind==="background"?"Background":c.execution} · {elapsed(c.since)}</span>
      {c.not_seen?<b className="new">New</b>:<span className="access">{access}<GripVertical aria-hidden size={14}/></span>}</span>
      {req&&<span className="review">{req.source==="text"?"Looks like a question":c.can.answer==="yes"?"Review request":"View request"} <ChevronRight size={14}/></span>}
    </button>
    {family.map(kid=><button className="child" key={kid.no} data-card={kid.agent} onClick={()=>open(kid)}><span>{kid.name}</span><strong>{kid.request?"Waiting":kid.execution}</strong></button>)}
  </article>
}
export function BoardView({labels,cards,filter,byTicket,open,move,disconnected}:Props){
 const {rows,families}=groups(cards,byTicket,filter,labels);
 const [fold,setFold]=useState<Column[]>(["queued","done"]);
 return <div className="groups">{[...rows].map(([name,list])=><section key={name} className="group-row"
  onDragOver={e=>{if(byTicket)e.preventDefault()}} onDrop={e=>{e.preventDefault();const card=cards.find(c=>c.agent===e.dataTransfer.getData("text/acb"));if(card&&byTicket)move(card,name==="Unassigned"?"":name)}}>
  <h2><Terminal size={16} aria-hidden/>{name}<span className="subtle">{list.length} {list.length===1?"session":"sessions"}</span></h2>
  {list.length>0?<div className="lanes">{(Object.keys(columns) as Column[]).map(column=>{
    const entries=list.filter(c=>c.column===column).sort(oldest);
    const Icon=icons[column];
    const heading=<><Icon aria-hidden size={14}/>{columns[column]}<span>{entries.length}</span></>;
    const collapse=()=>setFold(fold.includes(column)?fold.filter(f=>f!==column):[...fold,column]);
    if(fold.includes(column))return <button key={column} className="fold" aria-expanded={false} onClick={collapse}>{heading}</button>;
    return <div key={column} className={"lane "+column}>
      <h3>{column==="queued"||column==="done"?<button aria-expanded onClick={collapse}>{heading}</button>:heading}</h3>
      {entries.map(c=><AgentCard key={c.no} card={c} family={families.get(c.agent)??[]} open={open}/>)}
      {!entries.length&&<span className="empty">No agents</span>}
    </div>
  })}</div>:<p className="empty">{disconnected?"Awaiting connection":filter?"No matching sessions":"No agents yet"}</p>}
 </section>)}</div>
}
