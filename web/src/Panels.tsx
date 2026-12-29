// Detail panels use the current request ID. Replacing a request resets every review control.
import { useEffect, useRef, useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import {CardDrafts} from "./Work";
import { X, TriangleAlert, Terminal } from "lucide-react";
import {api,brandName,columns,risky,type Card,type EventRow,type RequestInfo,type Settings,type Version} from "./board";

export type Change = (path:string,body?:unknown,method?:string)=>void;
export function Panel({title,close,children}:{title:string;close:()=>void;children:ReactNode}){
  const ref=useRef<HTMLDialogElement>(null);
  useEffect(()=>{
    const el=ref.current!;
    el.showModal();
    return ()=>el.close();
  },[]);
  return <dialog ref={ref} aria-label={title} onCancel={e=>{e.preventDefault();close()}}>
    <div className="panel-head"><h2>{title}</h2><button aria-label="Close panel" onClick={close}><X size={18}/></button></div>
    {children}
  </dialog>
}

function Request({req,allow,change}:{req:RequestInfo;allow:boolean;change:Change}){
  const [answers,setAnswers]=useState<Record<string,string>>({});
  const input=req.detail.input as {questions?:{question:string;options:{label:string}[]}[]}|null;
  const questions=req.tool==="AskUserQuestion"&&Array.isArray(input?.questions)?input.questions:[];
  const [reason,setReason]=useState("");
  const [reviewed,setReviewed]=useState(false);
  const [end,setEnd]=useState(false);
  const riskyAction=risky(req);
  const box=useRef<HTMLPreElement>(null);
  function check(){
    const el=box.current;
    if(el && el.scrollTop+el.clientHeight>=el.scrollHeight-1)setEnd(true);
  }
  useEffect(check,[]);
  const path="requests/"+req.id+"/";
  if(req.source==="text")return <section><h3>Looks like a question</h3>
    <p>{req.detail.message}</p><button onClick={()=>change(path+"dismiss")}>Not a question</button></section>;
  return <section className="request" data-request={req.id}>
    <h3>{req.tool||"Permission request"}</h3>
    {riskyAction&&<strong className="warning"><TriangleAlert size={16}/>Review this command carefully</strong>}
    <pre ref={box} tabIndex={0} onScroll={check}>{JSON.stringify(req.detail.input??req.detail,null,2)}</pre>
    {!allow?<p>Answer this request in the terminal.</p>:<>
      {req.due_at&&<p>Returns to the terminal at {new Date(req.due_at).toLocaleTimeString()}</p>}
      {questions.map(q=><label key={q.question}>{q.question}<select value={answers[q.question]??""} onChange={e=>setAnswers({...answers,[q.question]:e.target.value})}><option value="">Choose</option>{Array.isArray(q.options)&&q.options.map(o=><option key={o.label}>{o.label}</option>)}</select></label>)}
      {!end?<p>Read to the end before allowing.</p>:riskyAction&&!reviewed?
        <button onClick={()=>setReviewed(true)}>I reviewed the command</button>:
        <button id="allow" disabled={questions.some(q=>!answers[q.question])} className="primary" onClick={()=>change(path+"answer",questions.length?{answer:"allow",answers}:{answer:"allow"})}>{req.tool==="ExitPlanMode"?"Approve plan":questions.length?"Send answers":"Allow once"}</button>}
      <form onSubmit={e=>{e.preventDefault();change(path+"answer",{answer:"deny",message:reason})}}>
        <label>Reason for denial<input id="reason" maxLength={1024} value={reason} onChange={e=>setReason(e.target.value)}/></label>
        <button>Deny</button>
      </form>
    </>}
  </section>
}
function History({no}:{no:number}){
  const [before,setBefore]=useState<number[]>([]);
  const base="agents/"+no;
  const cursor=before.at(-1);
  const events=useQuery({queryKey:["history",no,cursor],queryFn:()=>api<{events:EventRow[]}>(base+"/events"+(cursor?"?before="+cursor:""))});
  const versions=useQuery({queryKey:["history",no,"versions"],queryFn:()=>api<{versions:Version[]}>(base+"/versions")});
  const rows=events.data?.events??[];
  return <>
    <section><h3>Context versions</h3>
      {versions.error?.message}
      {versions.data?.versions.map(v=><p key={v.name}><b>{v.name}</b> · {v.reason.replaceAll("_"," ")} {!v.complete&&" · Incomplete"} · {new Date(v.created_at).toLocaleString()}</p>)}
      {versions.data?.versions.length===0&&"No snapshots yet."}
    </section>
    <section><h3>Timeline</h3>{events.error?.message}
      {rows.map(row=><details key={row.id}>
        <summary>{row.type} · {new Date(row.at).toLocaleString()}</summary>
        <pre>{JSON.stringify(row.detail,null,2)}</pre>
      </details>)}
      {before.length>0&&<button onClick={()=>setBefore(before.slice(0,-1))}>Newer</button>}
      {rows.length===100&&<button onClick={()=>setBefore([...before,rows[99].id])}>Older</button>}
    </section>
  </>
}
export function Detail({card:c,change,preview}:{card:Card;change:Change;preview:boolean}){
  const req=c.request;
  const canAnswer=c.can.answer==="yes"&&(!req?.due_at||Date.parse(req.due_at)>Date.now());
  return <>
    <section>
      <strong>{brandName(c)} · {c.origin} · {columns[c.column]}</strong>
      <p className="mono">{c.cwd} {c.branch&&" · "+c.branch}</p>
      {c.can.open_terminal==="yes"?<button id="terminal" onClick={()=>change("agents/"+c.no+"/open")}><Terminal size={14}/>{c.kind==="background"?"Attach":"Open terminal"}</button>:<p className="subtle">Terminal control unavailable for this session.</p>}
    </section>
    {c.stop&&<section><h3>Stopped</h3><p>{c.stop.reason}</p><p>Needs {c.stop.needs}</p><p>Tried {c.stop.tried}</p><button onClick={()=>change("tasks/"+c.stop?.task+"/resume")}>Let it continue</button></section>}
    {!req&&!preview&&c.can.checkout!=="no"&&c.ticket&&<section><form onSubmit={e=>{e.preventDefault();change("work/prompt.send",{id:c.no,body:new FormData(e.currentTarget).get("body")})}}>
        <label>Next prompt<textarea name="body" maxLength={4000} required/></label><button>Queue prompt</button></form>
        <p>Delivered when this agent requests its next prompt.</p></section>}
    {req&&<Request req={req} allow={canAnswer} change={change}/>}
    {!req&&!preview&&c.needs_you.includes("checkout")&&<CardDrafts agent={c.agent} change={change}/>}
    <section><h3>Session</h3>
      <dl>{Object.entries({"Execution":c.execution,"Stage":c.stage||"Unknown","Needs you":c.needs_you.join(", ")||"—","Model":c.model||"Unknown","Parent":c.parent,"Children":c.children.join(", "),"Tools":c.tools.join(", ")||"Unknown","Action":c.action,"Reason":c.stalled_reason}).filter(([,v])=>v).map(([k,v])=><div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>
      {c.summary&&<p>{c.summary}</p>}
      <form onSubmit={e=>{e.preventDefault();change("sessions/"+c.session_id,{ticket:new FormData(e.currentTarget).get("ticket")},"PATCH")}}>
        <label>Ticket<input key={c.ticket} name="ticket" pattern="[A-Z0-9\-]*" maxLength={40} defaultValue={c.ticket??""} placeholder="Unassigned"/></label><button>Save link</button>
      </form>
    </section>
    {!preview&&<History key={c.no} no={c.no}/>}
  </>
}
export function Preferences({change}:{change:Change}){
  const health=useQuery({queryKey:["health"],queryFn:()=>api<{health:Record<string,unknown>}>("health")});
  const settings=useQuery({queryKey:["settings"],queryFn:()=>api<{settings:Settings}>("settings")});
  const cfg=settings.data?.settings;
  return <>
    <section><h3>Health</h3>{health.error?.message}
      <dl>{Object.entries(health.data?.health??{}).map(([k,v])=><div key={k}><dt>{k.replaceAll("_"," ")}</dt><dd>{v===true?"OK":v===false?"Check setup":v&&typeof v==="object"?Object.keys(v).join(", ")||"None":String(v??"Unknown")}</dd></div>)}</dl>
      <button onClick={()=>void health.refetch()}>Check again</button>
    </section>
    <section><h3>Notifications and privacy</h3>{settings.error?.message}
      {cfg&&<form className="stack" onSubmit={e=>{
        e.preventDefault();
        const data=new FormData(e.currentTarget);
        const excluded=String(data.get("excluded")).split("\n").filter(Boolean);
        change("settings",{notify:{after_seconds:Number(data.get("delay")),quiet_start:Number(data.get("start")),quiet_end:Number(data.get("end"))},excluded},"PUT");
      }}>
        <label>Alert after (seconds)<input name="delay" type="number" min="0" max="86400" required defaultValue={cfg.notify.after_seconds}/></label>
        <label>Quiet from (hour)<input name="start" type="number" min="0" max="23" required defaultValue={cfg.notify.quiet_start??0}/></label>
        <label>Quiet until (hour)<input name="end" type="number" min="0" max="23" required defaultValue={cfg.notify.quiet_end??0}/></label>
        <p>Set both hours to zero to turn off quiet hours.</p>
        <label>Excluded folders, one absolute path per line<textarea name="excluded" rows={5} defaultValue={cfg.excluded.join("\n")}/></label>
        <button className="primary">Save settings</button>
      </form>}
    </section>
  </>
}
