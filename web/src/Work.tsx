// Ticket work, handoffs and history use the same authenticated service as the board.
import {useState,type FormEvent} from "react";
import {useQuery} from "@tanstack/react-query";
import {api,type Card} from "./board";
import type {Change} from "./Panels";

interface Task {
 id:number; ticket:string; role:string; title:string; state:string; owner?:string; chain_id?:number;
 instructions:string; waiting:string[]; missing_needs:string[]; still_owes:string[];
 reason?:string; help?:string; tried?:string; attempts:number; max_attempts:number;
}
interface WorkData {
 tasks:Task[];
 criteria:{id:number;ticket:string;body:string;met:boolean;agents:string[];outdated:boolean}[];
 chains:{id:number;ticket:string;state:string;stop_reason?:string;max_steps:number;max_agents:number;max_minutes:number}[];
 tickets:{ticket:string;accepted?:string;tokens:number}[];
 handoffs:{id:number;ticket:string;when_role:string;then_role:string;enabled:boolean}[];
 conflicts:{no:number;other:number;path:string;branch:string}[];
 usage:{agent:string;input:number;output:number;cached:number}[];
 rules:{id:number;action:string;owner_no:number;decision:string}[];
 results:{id:number;agent:string;ticket:string;verdict:string;summary:string;tests:string[];files_changed:string[];open_questions:string[];outdated_at?:string;code_version?:string;pr_link?:string}[];
 drafts:{id:number;hook_tool?:string;note?:string;delivery?:string;go_ahead_via?:string;approved_by?:string;agent:string;action:string;destination:string;fingerprint:string;body:string;state:string;outcome?:string;publication?:number;link?:string}[];
 versions:string[];
 comparison:{version:string;seq:number;body:string}[];
 activity:{no:number;kind:string;ticket:string;at:string;body:string}[];
}
const views=["Queue","Criteria","Runs","Results","Drafts","Rules","Search","Compare","Catch up"] as const;
function values(e:FormEvent<HTMLFormElement>){
 e.preventDefault();
 const data=new FormData(e.currentTarget);
 return (name:string)=>String(data.get(name)??"").trim();
}
function list(value:string){return value.split(",").map(s=>s.trim()).filter(Boolean)}
export function Work({change,cards,disabled}:{change:Change;cards:Card[];disabled:boolean}){
 const [view,select]=useState<typeof views[number]>("Queue");
 const [ticket,setTicket]=useState("");
 const [query,setQuery]=useState("");
 const [since,setSince]=useState(()=>new Date(Date.now()-86400000).toISOString().slice(0,10));
 const [left,setLeft]=useState("");
 const [right,setRight]=useState("");
 const params=new URLSearchParams({q:view==="Search"?query:"",since:view==="Catch up"?since:"",left,right});
 const work=useQuery({refetchInterval:view==="Drafts"?5000:false,queryKey:["work",params.toString()],queryFn:()=>api<WorkData>("work?"+params)});
 const w=work.data;
 if(!w)return <p role="status">{work.error?.message??"Loading work…"}</p>;
 const filter=(item:{ticket:string})=>!ticket||item.ticket===ticket;
 const act=(op:string,b:object)=>change("work/"+op,b);
 const ticketField=<label>Ticket<input required list="tickets" value={ticket} onChange={e=>setTicket(e.target.value.toUpperCase())} placeholder="ABC-123"/></label>;
 const compare=new Map<number,string[]>();
 for(const line of w.comparison){
    const row=compare.get(line.seq)??["",""];
    row[line.version===left?0:1]=line.body;
    compare.set(line.seq,row);
 }
 return <div className="work">
  <nav>{views.map(v=><button key={v} aria-pressed={view===v} onClick={()=>select(v)}>{v}</button>)}</nav>
  <datalist id="tickets">{w.tickets.map(k=><option key={k.ticket} value={k.ticket}/>)}</datalist>
  {work.error&&<p role="alert">{work.error.message}</p>}
  <fieldset disabled={disabled||!!work.error}>
  {view==="Queue"&&<>
    <details open={!w.tasks.length}><summary>Create a task</summary>
    <form onSubmit={e=>{
      const get=values(e);
      act("task.add",{ticket,title:get("title"),role:get("role"),instructions:get("instructions"),criterion:Number(get("criterion"))||undefined,chain:Number(get("chain"))||undefined,
       waits:list(get("waits")).map(Number),needs:list(get("needs")),produces:list(get("produces")),attempts:Number(get("tries"))});
    }}>
    {ticketField}<label>Title<input required name="title"/></label><label>Role<input required name="role" defaultValue="code"/></label>
    <label>Instructions<textarea name="instructions"/></label>
    <label>Criterion<select name="criterion"><option value="">Any</option>{w.criteria.filter(filter).map(c=><option key={c.id} value={c.id}>{c.body}</option>)}</select></label>
    <label>Run<select name="chain"><option value="">Independent</option>{w.chains.filter(filter).filter(c=>c.state==="running").map(c=><option key={c.id} value={c.id}>{c.ticket} #{c.id}</option>)}</select></label>
    <label>Wait for task numbers<input name="waits" placeholder="1, 2"/></label>
    <label>Required inputs<input name="needs" placeholder="summary, files"/></label>
    <label>Required outputs<input name="produces" placeholder="tests, verdict"/></label>
    <label>Try limit<input type="number" min="1" max="100" name="tries" defaultValue="3" required/></label>
    <button className="primary">Add task</button></form>
    <p>Available inputs and outputs include summary, files, tests, code_version and verdict.</p></details>
    {w.tasks.filter(filter).map(t=><article key={t.id}><h3>#{t.id} · {t.title} <b>{t.state}</b></h3>
      <p>{t.ticket} · {t.role} · {t.owner??"Unassigned"} · {t.attempts}/{t.max_attempts} tries</p><p>{t.instructions}</p>
      {t.waiting.length>0&&<p>Waiting for {t.waiting.join(", ")}</p>}
      {t.missing_needs.length>0&&<p>Missing {t.missing_needs.join(", ")}</p>}
      {t.still_owes.length>0&&<p>Still owes {t.still_owes.join(", ")}</p>}
      {t.reason&&<><p>Stopped because {t.reason}</p><p>Needs {t.help}</p><p>Tried {t.tried}</p>
      <button onClick={()=>act("task.resume",{id:t.id})}>Let it continue</button></>}
    </article>)}
    {!w.tasks.filter(filter).length&&<p>No tasks in this queue.</p>}
  </>}
  {view==="Criteria"&&<>
    <form onSubmit={e=>{const get=values(e);act("criterion.add",{ticket,body:get("body")})}}>{ticketField}<label>Acceptance criterion<input name="body" required/></label><button>Add criterion</button></form>
    {w.tickets.filter(filter).map(k=><article key={k.ticket}><h3>{k.ticket} · {k.tokens} tokens</h3>
      {w.criteria.filter(c=>c.ticket===k.ticket).map(c=><p key={c.id}>{c.met?"✓ Met":c.outdated?"Reopened":"Open"} · #{c.id} {c.body} · {c.agents.join(", ")||"No agent yet"}</p>)}
      {k.accepted?<b>Accepted</b>:<button onClick={()=>act("ticket.accept",{ticket:k.ticket})}>Accept ticket</button>}</article>)}
  </>}
  {view==="Runs"&&<>
   <button className="warning" onClick={()=>act("chain.stop",{})}>Stop all runs</button>
   <form onSubmit={e=>{const get=values(e);act("chain.add",{ticket,steps:+get("steps"),agents:+get("agents"),minutes:+get("minutes")})}}>{ticketField}
   {["steps","agents","minutes"].map((k,i)=><label key={k}>Maximum {k}<input name={k} type="number" min="1" required defaultValue={[5,4,120][i]}/></label>)}<button>Start run</button></form>
   <form onSubmit={e=>{const get=values(e);act("handoff.add",{ticket,from:get("from"),to:get("to")})}}>
   <label>After all<input required name="from" defaultValue="code"/></label><label>Hand off to<input required name="to" defaultValue="qa"/></label><button disabled={!ticket}>Save handoff</button></form>
   {w.handoffs.filter(filter).map(h=><article key={h.id}>{h.ticket} · {h.when_role} → {h.then_role}<button onClick={()=>act("handoff.add",{ticket:h.ticket,from:h.when_role,to:h.then_role,enabled:!h.enabled})}>{h.enabled?"Disable":"Enable"}</button></article>)}
   {w.chains.filter(filter).map(c=><article key={c.id}><h3>#{c.id} · {c.ticket} · {c.state}</h3><p>{c.max_steps} steps · {c.max_agents} agents · {c.max_minutes} minutes</p>{c.stop_reason}
    {c.state==="running"&&<button onClick={()=>act("chain.stop",{id:c.id})}>Stop run</button>}</article>)}
  </>}
  {view==="Results"&&<>
    {w.usage.map(u=><p key={u.agent}>{u.agent} · {u.input} input · {u.output} output · {u.cached} cached tokens</p>)}
    {w.results.filter(filter).map(r=><article key={r.id}><h3>R{r.id} · {r.agent} · {r.ticket} · {r.outdated_at?"Outdated":r.verdict}</h3>
      <p>{r.summary}</p><p>{r.files_changed.join(", ")}</p><p>{r.tests.join(", ")}</p><p>{r.open_questions.join(", ")}</p><pre>{r.code_version}</pre>{r.pr_link}</article>)}
  </>}
  {view==="Drafts"&&<>
    <p>Approval lets the submitting agent retrieve this exact revision once. External delivery requires a receipt.</p>
    <Drafts drafts={w.drafts} change={change}/>
  </>}
  {view==="Rules"&&<>
   <p>Applies to exact Bash commands for one agent while board answers are enabled and connected. Each decision appears on its timeline.</p>
   <form onSubmit={e=>{const get=values(e);act("rule.add",{id:+get("agent"),action:"shell:"+get("command"),decision:get("decision")})}}>
    <label>Agent<select required name="agent">{cards.filter(c=>c.can.checkout!=="no").map(c=><option key={c.no} value={c.no}>{c.agent} · {c.name}</option>)}</select></label>
    <label>Command<input required name="command"/></label><label>Decision<select name="decision"><option>deny</option><option>allow</option></select></label><button>Save rule</button>
   </form>
   {w.rules.map(r=><article key={r.id}>A{r.owner_no} · {r.action} · {r.decision}<button onClick={()=>act("rule.delete",{id:r.id})}>Remove rule</button></article>)}
  </>}
  {view==="Search"&&<form onSubmit={e=>setQuery(values(e)("query"))}><label>Agent, ticket, repo or text<input type="search" name="query" defaultValue={query}/></label><button>Search</button></form>}
  {view==="Catch up"&&<label>Changes since (UTC)<input type="date" value={since} onChange={e=>setSince(e.target.value)}/></label>}
  {(view==="Search"||view==="Catch up")&&<>{!w.activity.length&&"No matching activity."}{w.activity.map((x,i)=><article key={i}><b>A{x.no} · {x.ticket} · {x.kind}</b> · {new Date(x.at).toLocaleString()}<p>{x.body}</p></article>)}</>}
  {view==="Compare"&&<>
    <p>Compare saved lines by sequence number. Up to 2,000 lines are shown.</p>
    {([left,right]).map((v,i)=><label key={i}>Version {i+1}<select value={v} onChange={e=>(i?setRight:setLeft)(e.target.value)}><option value="">Choose a version</option>{w.versions.map(name=><option key={name}>{name}</option>)}</select></label>)}
    {[...compare].map(([seq,lines])=><article key={seq}><b>Line {seq} · {lines[0]===lines[1]?"Same":"Changed"}</b>{lines.map((line,i)=><pre key={i}>{line||"Absent"}</pre>)}</article>)}
  </>}
  </fieldset>
  {ticket&&<button onClick={()=>setTicket("")}>Clear ticket filter · {ticket}</button>}
 </div>
}

export function Drafts({drafts,change}:{drafts:WorkData["drafts"];change:Change}) {
  const act=(op:string,b:object)=>change("work/"+op,b);
  return <>
    {drafts.map(d=><article key={d.id}><h3>D{d.id} · {d.action} · {d.agent}</h3><p>{d.destination} · {d.outcome??d.state}</p>
      <pre>{d.body}</pre>
      {d.hook_tool&&d.state==="held"&&<p>Approval resumes a waiting call. If it has closed, follow the delivery status before you retry the exact tool call.</p>}
      {d.note&&<p>Review note · {d.note}</p>}
      {d.approved_by==="rule"&&<p>Approved by an exemption</p>}
      {d.delivery==="pending"&&!d.outcome&&<p role="status">Queued until the session is clear.</p>}
      {d.delivery==="sending"&&!d.outcome&&<p role="status">Sending notice…</p>}
      {d.go_ahead_via&&<p>Review notice · {d.go_ahead_via==="in_time"?"Resumed in place":d.go_ahead_via}</p>}
      {d.delivery==="uncertain"&&!d.outcome&&<p role="alert">Delivery uncertain. Check the session before sending another notice.</p>}
      {d.delivery==="manual"&&!d.outcome&&<div>
        <p>Check that the original session has no open question. Copy this notice there.</p>
        <pre>{d.state==="changes_requested"?"Changes requested for D"+d.id+". "+d.note:"Draft D"+d.id+" may be tried again. Retry the identical action once through checkout."}</pre>
        <button onClick={()=>act("draft.copied",{id:d.id,fingerprint:d.fingerprint})}>I delivered this notice</button>
      </div>}
      {d.state==="held"&&<>
       {!d.hook_tool&&<form key={d.fingerprint} onSubmit={e=>{const get=values(e);act("draft.edit",{id:d.id,fingerprint:d.fingerprint,body:get("body")})}}><label>Proposed revision<textarea required rows={5} defaultValue={d.body} name="body"/></label><button>Save revision</button></form>}
       <button onClick={()=>act("draft.approve",{id:d.id,fingerprint:d.fingerprint})}>Approve displayed revision</button>
       <form onSubmit={e=>{const get=values(e);act("draft.changes",{id:d.id,fingerprint:d.fingerprint,note:get("note")})}}>
         <label>Review note<input name="note" maxLength={1000} required/></label><button>Ask for changes</button>
       </form>
       <button onClick={()=>act("draft.discard",{id:d.id,fingerprint:d.fingerprint})}>Discard</button></>}
      {d.outcome==="unknown"&&<p role="alert">Verify the destination before resolving. Do not retry while the outcome is unknown.</p>}
      {d.outcome==="unknown"&&["published","failed"].map(state=><button key={state} onClick={()=>act("draft.resolve",{id:d.publication,state})}>Verified {state}</button>)}
      {d.link}</article>)}
  </>
}

export function CardDrafts({agent,change}:{agent:string;change:Change}){
  const query=useQuery({queryKey:["work","card",agent],queryFn:()=>api<WorkData>("work?")});
  if(query.error)return <p role="alert">{query.error.message}</p>;
  if(!query.data)return <p>Loading drafts…</p>;
  const drafts=query.data.drafts.filter(d=>d.agent===agent && (d.state==="held"||d.outcome==="unknown"||(!d.outcome&&!!d.delivery)));
  return <section><h3>Review drafts</h3><Drafts drafts={drafts} change={change}/></section>
}
