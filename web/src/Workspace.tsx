// Conversations are human-owned. A queued prompt never implies that an agent took it.
import {useEffect,useRef,useState} from "react";
import {useMutation,useQuery,useQueryClient} from "@tanstack/react-query";
import {Activity as Pulse,Archive,ArrowUp,BookOpen,Check,ChevronRight,Columns3,Copy,Inbox,
  MessageSquare,PanelRight,Pin,Plus,Search,Settings2,ShieldCheck,SquarePen,Terminal} from "lucide-react";
import {api,brandName,columns,elapsed,type Card} from "./board";
import type {Options} from "./Launch";
import {attention,available,group,shortcut,status,type ActivityRow,type Procedure,type Session,type Turn,type WorkspacePage} from "./workspaceData";

type Go=(path:string)=>void;
type Input=Record<string,unknown>;
type Run=(op:string,body:Input,after?:()=>void)=>void;
interface Props {
  path:string;go:Go;cards:Card[];token:string;disabled:boolean;lost:boolean;error?:string;
  failures:string[];protection:boolean;refresh:()=>void;
}
interface Draft {text:string;nonce:string;ticket:string;target:string;coding:boolean}
const newDraft=():Draft=>({text:"",nonce:crypto.randomUUID(),ticket:"",target:"",coding:false});
const sessionPath=(id:number)=>"/s/"+id;
export const isWorkspace=(path:string)=>["/","/library","/inbox"].includes(path)||/^\/s\/[1-9]\d*$/.test(path);
const time=(at:string)=>new Date(at).toLocaleString(undefined,{month:"short",day:"numeric",hour:"2-digit",minute:"2-digit"});
const label=(c:Card)=>c.agent+" · "+c.name+" · "+(c.ticket||c.repo||c.cwd);
const starters=[["discover","Investigate a ticket"],["backend review","Review a PR"],["support","Draft a request"],["plan","Plan a change"]];

function CopyText({text}:{text:string}){
  const [state,set]=useState("Copy");
  useEffect(()=>set("Copy"),[text]);
  return <button type="button" onClick={async()=>{
    try{await navigator.clipboard.writeText(text);set("Copied")}catch{set("Select text to copy")}
  }}>{state==="Copied"?<Check size={13}/>:<Copy size={13}/>}{state}</button>
}

export function Timeline({turns,disabled,run,reuse}:{turns:Turn[];disabled:boolean;run:Run;reuse:(text:string)=>void}){
  const [checking,check]=useState<number>();
  return <>{turns.map(t=><article key={t.id} className="turn">
    <div className="user-note">
      <div className="ws-line"><strong>You</strong><small>{time(t.created)} · #{t.id}</small>
      <span className={"state "+t.state}>{t.state==="launched"?"Launch requested":t.state}</span></div>
      <p>{t.body}</p>
      {t.instructions&&<details><summary>Saved instructions for this prompt</summary><p>{t.instructions}</p></details>}
      <div className="ws-line">
        {t.coding&&<small>Coding turn</small>}
        {t.state==="queued"&&<button disabled={disabled} onClick={()=>run("cancel",{id:t.id})}>Cancel queued prompt</button>}
        {t.state==="running"&&(checking===t.id?<><span>Check the terminal first. This releases the turn and pauses the queue. The agent may still be running.</span>
          <button disabled={disabled} onClick={()=>run("interrupt",{id:t.id})}>Mark interrupted</button><button onClick={()=>check(undefined)}>Keep tracking</button></>
          :<button disabled={disabled} onClick={()=>check(t.id)}>Recover a stuck turn</button>)}
        {["failed","interrupted","cancelled","launched"].includes(t.state)&&<button disabled={disabled} onClick={()=>reuse(t.body)}>Use as draft</button>}
      </div>
    </div>
    {t.progress&&<p className="ws-line progress"><Pulse size={15}/>{t.progress}</p>}
    {t.reply&&<div className="reply">
      <div className="ws-line"><strong>{t.state==="failed"?"Reported problem":"Reply"}</strong>
        {t.finished&&<small>{time(t.finished)}</small>}<CopyText text={t.reply}/></div>
      <p>{t.reply}</p>
    </div>}
  </article>)}</>
}

export function Activity({cards,events,open}:{cards:Card[];events:ActivityRow[];open:(c:Card)=>void}){
  const files=[...new Set(events.flatMap(e=>e.files??[]))];
  const tools=[...new Set(cards.flatMap(c=>c.tools))];
  return <aside className="ws-activity" aria-label="Session activity">
    <h2><Pulse size={16}/>Session activity</h2>
    {cards.map(c=><div key={c.no} className={c.parent?"worker":""}>
      <button onClick={()=>open(c)}><span>{c.agent} · {c.name}<small>{c.action||columns[c.column]} · {c.execution}</small></span><ChevronRight size={14}/></button>
      {c.conflicts?.map(text=><p key={text} className="warning">{text}</p>)}
      {c.summary&&<details><summary>Latest message</summary><p>{c.summary}</p><CopyText text={c.summary}/></details>}
    </div>)}
    {cards[0]&&<small>{brandName(cards[0])} · {cards[0].branch||"No branch"}<br/>{cards[0].cwd}</small>}
    {!!tools.length&&<><h3>Reported tools</h3><p>{tools.join(" · ")}</p></>}
    {!!files.length&&<><h3>Reported changes</h3>{files.map(path=><p key={path} className="mono">{path}</p>)}</>}
    <h3>Recent events</h3>
    {!events.length&&<small>Waiting for session events.</small>}
    {events.map(e=><div className="event" key={e.id}><small>A{e.agent} · {time(e.at)}</small>
      <span>{e.event}{e.tool&&" · "+e.tool}</span>
      {e.message&&<details><summary>View message</summary><p>{e.message}</p></details>}
    </div>)}
  </aside>
}

function Outputs({turns,cards,session}:{turns:Turn[];cards:Card[];session:Session}){
  const answers=turns.filter(t=>t.reply&&t.state==="answered");
  const summary=cards.filter(c=>c.summary&&!answers.some(t=>t.reply===c.summary));
  const handoff=[
    [session.title,session.ticket,session.demo?"Simulation":""].filter(Boolean).join(" · "),
    "Queue "+(session.paused?"paused":"active")+" · "+session.pending+" pending",
    ...cards.map(c=>[c.agent,c.name,c.branch,c.execution,c.request?.tool,c.stop?.reason].filter(Boolean).join(" · ")),
    ...turns.slice(-3).map(t=>"#"+t.id+" · "+t.state+"\n"+t.body+"\n"+(t.reply||t.progress||"No response recorded.")),
  ].join("\n\n");
  return <details className="ws-outputs">
    <summary>Outputs ({answers.length+summary.length}) and handoff</summary>
    <small>Replies on this page and the latest agent messages. Review text before sharing.</small>
    {answers.map(t=><details key={t.id}><summary>#{t.id} · {t.shortcut||t.body.slice(0,64)}</summary>
      <pre>{t.reply}</pre><CopyText text={t.reply??""}/></details>)}
    {summary.map(c=><details key={c.no}><summary>{c.agent} · {c.name}</summary><pre>{c.summary}</pre><CopyText text={c.summary??""}/></details>)}
    <h3>Handoff · up to three prompts on this page</h3><pre>{handoff}</pre><CopyText text={handoff}/>
  </details>
}

function Library({items,run,disabled,use}:{items:Procedure[];run:Run;disabled:boolean;use:(name:string)=>void}){
  const [name,setName]=useState("");
  const [body,setBody]=useState("");
  const [editing,edit]=useState(false);
  const [remove,confirm]=useState("");
  return <div className="ws-page"><h1>Library</h1>
    <p>Choose a shortcut to start a prompt. You can review its instructions before sending.</p>
    <form onSubmit={e=>{e.preventDefault();run("save",{name,body},()=>{setName("");setBody("");edit(false)})}} className="ws-procedure">
      <h2>{editing?"Edit shortcut":"New shortcut"}</h2>
      <input autoComplete="off" aria-label="Shortcut name" disabled={editing} value={name} onChange={e=>setName(e.target.value.toLowerCase())}
        required maxLength={40} pattern="[a-z][a-z0-9 \-]{0,39}" placeholder="Name, e.g. release check"/>
      <textarea aria-label="Instructions" rows={3} required maxLength={3000} value={body} onChange={e=>setBody(e.target.value)} placeholder="What should the agent check or prepare? Leave out credentials."/>
      <div className="ws-line"><button disabled={disabled||!body.trim()||!name.trim()||(!editing&&items.some(p=>p.name===name))} className="primary">Save shortcut</button>
        {editing&&<button type="button" onClick={()=>{setName("");setBody("");edit(false)}}>Cancel</button>}</div>
    </form>
    {items.map(p=><article className="procedure" key={p.name}>
      <div className="ws-line"><code>{"\\"+p.name}</code><button onClick={()=>use(p.name)}>Use shortcut</button>
      {!p.builtin&&<><button onClick={()=>{setName(p.name);setBody(p.body);edit(true);document.querySelector<HTMLTextAreaElement>(".ws-procedure textarea")?.focus()}}>Edit</button>
        <button disabled={disabled} onClick={()=>remove===p.name?run("remove",{name:p.name},()=>confirm("")):confirm(p.name)}>{remove===p.name?"Confirm removal":"Remove"}</button></>}
      </div><p>{p.body}</p>
    </article>)}
  </div>
}

function NeedsYou({cards,sessions,go}:{cards:Card[];sessions:Session[];go:Go}){
  const waiting=attention(cards);
  const unread=sessions.filter(s=>s.unread&&!s.archived);
  const finished=cards.filter(c=>c.not_seen&&!waiting.includes(c)&&!sessions.some(s=>s.agent===c.no&&s.unread));
  return <div className="ws-page"><h1>Needs you</h1>
    <p>Review each question or draft in its original session.</p>
    {waiting.map(c=><button className="wait-row" key={c.no} onClick={()=>go("/a/"+c.agent)}>
      <span>{label(c)}<small>{c.request?.tool||c.request?.detail.message||c.stop?.reason||columns[c.column]}</small></span>
      {elapsed(c.since)}<ChevronRight size={16}/></button>)}
    {!!unread.length&&<h2>Conversation updates</h2>}
    {unread.map(s=><button className="wait-row" key={s.id} onClick={()=>go(sessionPath(s.id))}>
      <span>{s.title}<small>{s.ticket} · {s.unread} unread</small></span><ChevronRight size={16}/></button>)}
    {!!finished.length&&<h2>Finished or stopped</h2>}
    {finished.map(c=><button className="wait-row" key={c.no} onClick={()=>go("/a/"+c.agent)}><span>{label(c)}<small>{c.execution}</small></span><ChevronRight size={16}/></button>)}
    {!waiting.length&&!unread.length&&!finished.length&&<p>All caught up.</p>}
  </div>
}

function LaunchPrompt({turn,disabled,run}:{turn:Turn;disabled:boolean;run:Run}){
  const config=useQuery({queryKey:["launch"],queryFn:()=>api<Options>("launch")});
  const cfg=config.data;
  const presets=Object.entries(cfg?.presets??{}).flatMap(([brand,names])=>names.map(preset=>({brand,preset})));
  if(!cfg?.enabled||!presets.length||!cfg.folders.length)return <small>To open a new agent, configure a trusted folder and launch preset. You can also connect an existing session.</small>;
  if(turn.coding)return <small>Connect an existing agent to verify its working tree before coding.</small>;
  return <details><summary>Open a new terminal with this prompt</summary>
    <form className="launch" onSubmit={e=>{
      e.preventDefault();
      const data=new FormData(e.currentTarget);
      run("launch",{id:turn.id,...presets[Number(data.get("preset"))],folder:data.get("folder"),terminal:data.get("terminal")});
    }}>
      <label>Preset<select name="preset">{presets.map(({brand,preset},i)=><option key={i} value={i}>{preset} · {brand}</option>)}</select></label>
      <label>Folder<select name="folder">{cfg.folders.map(p=><option key={p}>{p}</option>)}</select></label>
      <label>Terminal<select name="terminal"><option>Terminal</option><option>Ghostty</option></select></label>
      <p>Starts a real session with prompt #{turn.id}. It may use paid tokens. Confirm the matching agent before sending follow-ups.</p>
      <button disabled={disabled}>Launch with prompt #{turn.id}</button>
    </form>
  </details>
}

function Connect({session,launchId,next,targets,disabled,run}:{session:Session;launchId?:string;next?:Turn;targets:Card[];disabled:boolean;run:Run}){
  const [target,setTarget]=useState("");
  const launched=!!launchId;
  const candidate=targets.find(c=>c.launch_id===launchId && launched);
  return <div className="connect">
    {launched?<p>{candidate?"Matching start reported by "+label(candidate)+". Confirm this session below.":"Launch unconfirmed. Check the terminal and hooks before retrying."}</p>
      :<strong>Saved locally. No agent has received these prompts.</strong>}
    {!!targets.length&&<div className="ws-line"><select aria-label="Available agents" value={target} onChange={e=>setTarget(e.target.value)}>
      <option value="">Choose an agent…</option>{targets.map(c=><option value={c.no} key={c.no}>{label(c)} · {c.cwd}</option>)}
    </select><button disabled={disabled||!targets.some(c=>String(c.no)===target)} onClick={()=>run("attach",{agent:Number(target)})}>Connect queue</button></div>}
    {!launched&&next&&<LaunchPrompt turn={next} disabled={disabled||session.paused} run={run}/>}
  </div>
}

function SessionSettings({session:s,run,disabled,go,cards}:{session:Session;run:Run;disabled:boolean;go:Go;cards:Card[]}){
  const [edit,editing]=useState(false);
  return <>
    <div className="ws-line session-actions">
      <button aria-label="Edit session" aria-expanded={edit} onClick={()=>editing(!edit)}><SquarePen size={15}/></button>
      <button aria-label={s.pinned?"Unpin":"Pin"} aria-pressed={s.pinned} disabled={disabled} onClick={()=>run("edit",{pinned:!s.pinned})}><Pin size={15}/></button>
      {!s.archived&&!s.demo&&<button disabled={disabled} onClick={()=>run("edit",{paused:!s.paused})}>{s.paused?"Resume queue":"Pause queue"}</button>}
      <button disabled={disabled} onClick={()=>run("edit",{archived:!s.archived})}>{s.archived?"Restore":"Archive"}</button>
    </div>
    {edit&&<form className="ws-settings" onSubmit={e=>{
      e.preventDefault();run("edit",Object.fromEntries(new FormData(e.currentTarget)),()=>editing(false));
    }}><label>Title<input name="title" maxLength={120} defaultValue={s.title} required/></label>
      {!s.agent?<label>Ticket<input name="ticket" defaultValue={s.ticket??""} pattern="[A-Z0-9\-]*" maxLength={40}/></label>:
        cards[0]&&<button type="button" onClick={()=>go("/a/"+cards[0].agent)}>Manage agent</button>}
      <button disabled={disabled}>Save</button></form>}
  </>
}

export function Workspace({path,go,cards,token,disabled,lost,error,failures,protection,refresh}:Props){
  const id=path.startsWith("/s/")?Number(path.slice(3)):undefined;
  const [drafts,setDrafts]=useState<Record<number,Draft>>({});
  const [filter,search]=useState("");
  const [history,archive]=useState(false);
  const [showActivity,toggle]=useState(true);
  const [page,setPage]=useState<{thread:number;before:number}>();
  const before=page?.thread===id?page?.before:undefined;
  const input=useRef<HTMLTextAreaElement>(null);
  const log=useRef<HTMLDivElement>(null);
  const current=useRef(path);
  current.current=path;
  const client=useQueryClient();
  const query=useQuery({queryKey:["workspace",id,before],enabled:!!token&&!lost,
    queryFn:()=>api<WorkspacePage>("workspace"+(id?"?thread="+id+(before?"&before="+before:""):""))});
  const mutation=useMutation({mutationFn:({op,body}:{op:string;body:Input})=>api<{thread?:number}>("workspace/"+op,token,body),
    retry:false,onSettled:()=>{void client.invalidateQueries({queryKey:["workspace"]});void client.invalidateQueries({queryKey:["board"]})}});
  const data=query.error?undefined:query.data;
  const sessions=data?.sessions??[],turns=data?.turns??[],library=data?.library??[];
  const s=sessions.find(c=>c.id===id);
  const family=s?group(s,cards):[];
  const targets=available(sessions,data?.targets??[],cards);
  const frozen=disabled||!!query.error||!data||mutation.isPending;
  const draftKey=id??0;
  const [empty]=useState(newDraft);
  const draft=drafts[draftKey]??empty;
  const selected=shortcut(draft.text,library);
  const updates=sessions.filter(t=>!t.archived&&t.unread);
  const needs=attention(cards).length+updates.length+cards.filter(c=>c.not_seen&&!attention([c]).length&&!updates.some(t=>t.agent===c.no)).length;
  const next=data?.head?.state==="queued"?data.head:undefined;
  const active=data?.head?.state==="running"?data.head:undefined;
  const starting=draft.target==="start";
  const missingTarget=starting?!data?.default||draft.coding||selected?.name==="code":!!draft.target&&draft.target!=="demo"&&!targets.some(t=>t.no===Number(draft.target));
  const waiting=attention(family);
  const last=turns.at(-1);
  const filtered=sessions.filter(t=>t.archived===history&&[t.title,t.ticket,t.id].join(" ").toLowerCase().includes(filter.toLowerCase()));
  const open=(c:Card)=>go("/a/"+c.agent);
  const run:Run=(op,body,after)=>{
    if(frozen)return;
    mutation.mutate({op,body:id?{...body,thread:id}:body},{onSuccess:()=>after?.()});
  };
  function update(change:Partial<Draft>){
    setDrafts(prev=>({...prev,[draftKey]:{...draft,...change,nonce:crypto.randomUUID()}}));
  }
  function useProcedure(name:string){
    const old=drafts[0]??empty;
    const prior=shortcut(old.text,library);
    const rest=prior?old.text.trimStart().slice(prior.name.length+1).trimStart():old.text;
    setDrafts(prev=>({...prev,0:{...old,text:"\\"+name+" "+rest,nonce:crypto.randomUUID()}}));
    go("/");
    requestAnimationFrame(()=>input.current?.focus());
  }
  function send(){
    if(frozen||missingTarget||!draft.text.trim()||s?.archived||before||id&&!s)return;
    const body:Input={body:draft.text,nonce:draft.nonce,coding:draft.coding};
    if(id){body.thread=id;body.expected=s?.agent??0}
    else {
      if(starting)body.start=true;
      else if(draft.target==="demo")body.demo=true;
      else if(draft.target)body.agent=Number(draft.target);
      if(draft.ticket)body.ticket=draft.ticket;
    }
    mutation.mutate({op:"post",body},{onSuccess:r=>{
      setDrafts(prev=>({...prev,[draftKey]:newDraft()}));
      if(!id&&r.thread&&current.current===path){archive(false);search("");go(sessionPath(r.thread))}
    }});
  }
  useEffect(()=>{if(!mutation.isPending)mutation.reset();setPage(undefined)},[path]);
  useEffect(()=>{
    if(!before&&log.current)log.current.scrollTop=log.current.scrollHeight;
  },[id,last?.id,last?.state,before]);
  const problem=error||query.error?.message||mutation.error?.message;
  return <div className="workspace">
    <header>
      <strong><span className="ws-logo"><Terminal size={16}/></span>Agent View</strong>
      <nav aria-label="Workspace navigation">
        <button aria-pressed={path==="/"||!!id} onClick={()=>go("/")}><MessageSquare size={15}/>Workspace</button>
        <button aria-pressed={path==="/inbox"} onClick={()=>go("/inbox")}><Inbox size={15}/>Needs you <b>{needs}</b></button>
        <button aria-pressed={path==="/library"} onClick={()=>go("/library")}><BookOpen size={15}/>Library</button>
      </nav>
      <span className="status"><i className={disabled?"":"online"}/>{disabled?"Offline":"Live"}</span>
      <button onClick={()=>go("/board")}><Columns3 size={15}/>Board</button>
      <button aria-label="Checkout protection" title={protection?"Review hook setup":"Checkout protection"} className={protection?"attention":""} onClick={()=>go("/protection")}><ShieldCheck size={16}/></button>
      <button aria-label="Health and settings" onClick={()=>go("/settings")}><Settings2 size={16}/></button>
    </header>
    {(problem||lost||!!failures.length)&&<div role="alert" className="ws-line">
      {problem||(lost?"Connection lost. Changes are paused.":"Check service health for "+failures.join(", "))}
      <button onClick={refresh}>Refresh</button>
      {id&&query.error&&<button onClick={()=>go("/")}>Return to workspace</button>}
    </div>}
    <main className="ws-grid">
      <aside className="ws-rail" aria-label="Sessions">
        <button className="primary" onClick={()=>{go("/");archive(false);search("");requestAnimationFrame(()=>input.current?.focus())}}><Plus size={16}/>New session</button>
        <label className="search"><Search size={14}/><input type="search" id="search" placeholder="Find a session or ticket" aria-label="Find a session or ticket" value={filter} onChange={e=>search(e.target.value)}/></label>
        <div className="ws-line"><h2>{history?"Archived":"Sessions"}</h2>
          <button aria-pressed={history} onClick={()=>archive(!history)}><Archive size={13}/>{history?"Active":"History"}</button></div>
        <div className="session-list">
          {filtered.map(t=><button key={t.id} aria-current={id===t.id?"page":undefined} onClick={()=>{setPage(undefined);go(sessionPath(t.id))}}>
            <span className="truncate">{t.pinned&&<Pin size={12}/>}{t.title}</span>
            <small>{t.ticket&&t.ticket+" · "}{status(t,cards)}{t.unread>0&&" · "+t.unread+" new"}</small>
          </button>)}
          {!filtered.length&&<p className="subtle">{filter||history?"No matching sessions.":"Your conversations will appear here."}</p>}
        </div>
        <button className="ws-work" onClick={()=>go("/tasks")}>Ticket work <ChevronRight size={14}/></button>
      </aside>
      {path==="/library"?<Library items={library} disabled={frozen} run={run} use={useProcedure}/>:
        path==="/inbox"?<NeedsYou cards={cards} sessions={sessions} go={go}/>:
        id&&!s?<p className="ws-page" role="status">{query.isPending?"Loading session…":"Session unavailable."}</p>:<>
        <section className="conversation" aria-label="Conversation">
          {s&&<div className="ws-head">
            <div><h1>{s.title}</h1><small>#{s.id} · {s.ticket&&s.ticket+" · "}{status(s,cards)}{s.agent&&" · A"+s.agent}</small></div>
            <SessionSettings key={s.id} session={s} run={run} go={go} cards={family} disabled={frozen}/>
            {!!family.length&&<button aria-pressed={showActivity} aria-label="Show session activity" onClick={()=>toggle(!showActivity)}><PanelRight size={15}/></button>}
          </div>}
          {s&&<Outputs key={s.id} turns={turns} cards={family} session={s}/>}
          <div className="conversation-log" ref={log}>
            {!s?<div className="ws-welcome">
              <span className="ws-eyebrow">Quick Ask</span>
              <h1>What are you working on?</h1>
              <p>Start with a question or a task. Add a ticket or connect an agent whenever you’re ready.</p>
              <div className="starters">{starters.map(([name,title])=><button key={name} onClick={()=>useProcedure(name)}>
                <span>{title}</span><small className="mono">{"\\"+name}</small>
              </button>)}</div>
            </div>:<div className="log-body">
              {turns.length===50&&<button onClick={()=>setPage({thread:s.id,before:turns[0].id})}>Older prompts</button>}
              {active&&!before&&!turns.some(t=>t.id===active.id)&&<Timeline turns={[active]} disabled={frozen} run={run} reuse={()=>{}}/>}
              <Timeline turns={turns} disabled={frozen||s.archived} run={run} reuse={text=>{update({text:draft.text?draft.text+"\n"+text:text});setPage(undefined);input.current?.focus()}}/>
              {before?<button onClick={()=>setPage(undefined)}>Latest prompts</button>:<>
                {s.unread>0&&<button disabled={frozen} onClick={()=>run("edit",{seen:data?.unread_through})}><Check size={14}/>Mark updates read</button>}
                {!s.agent&&!s.demo&&!s.archived&&<Connect key={s.id} session={s} launchId={data?.launch_id} next={next} targets={targets} disabled={frozen} run={run}/>}
                {s.agent&&next&&!s.running&&!s.paused&&<div className="connect">
                  <strong>Queued for A{s.agent}</strong>
                  <p>{waiting.length?"Resolve the open request before pickup.":next.notice==="uncertain"?"Notification unconfirmed. Check the terminal.":next.notice==="typed"||next.notice==="message"?"Notice sent. Waiting for pickup.":data?.notify&&next.notice!=="manual"?"Waiting for an idle agent.":"Ask this agent to collect the next prompt."}</p>
                  <div className="ws-line"><code>acb chat take {next.id}</code><CopyText key={next.id} text={"acb chat take "+next.id}/></div>
                </div>}
                {s.paused&&<p>Queue paused. Check the terminal and working tree before resuming. Any running agent continues independently.</p>}
                {s.agent&&!s.connected&&<p>Agent disconnected. Verify its identity when it returns.</p>}
              </>}
            </div>}
          </div>
          {!!waiting.length&&<div className="ws-blockers">{waiting.map(c=><button key={c.no} onClick={()=>open(c)}>Review {c.agent} · {c.request?.tool||columns[c.column]} <ChevronRight size={14}/></button>)}</div>}
          {!s?.archived&&!before&&<form className="composer" onSubmit={e=>{e.preventDefault();send()}}>
            {selected&&<details><summary>{"\\"+selected.name} · Preview instructions</summary><p>{selected.body}</p></details>}
            <textarea aria-label="Prompt" rows={3} ref={input} maxLength={8000} placeholder="Ask a question, describe a task, or type \ for shortcuts"
              value={draft.text} disabled={mutation.isPending} onChange={e=>update({text:e.target.value})}
              onKeyDown={e=>{if((e.metaKey||e.ctrlKey)&&e.key==="Enter"&&!e.nativeEvent.isComposing){e.preventDefault();send()}}}/>
            {draft.text.startsWith("\\")&&!selected&&<div className="ws-line suggestions">
              {library.filter(p=>p.name.startsWith(draft.text.slice(1).toLowerCase())).map(p=><button key={p.name} type="button" onClick={()=>update({text:"\\"+p.name+" "})}>{"\\"+p.name}</button>)}
            </div>}
            <div className="ws-line composer-tools">
              {!s&&<><select aria-label="Prompt destination" disabled={mutation.isPending} value={draft.target} onChange={e=>update({target:e.target.value})}>
                <option value="">Save locally</option><option value="demo">Local simulation</option>
                {data?.default&&<option value="start">Start {data.default.preset} · {data.default.brand}</option>}
                {missingTarget&&!starting&&<option disabled value={draft.target}>Agent unavailable</option>}
                {targets.map(c=><option key={c.no} value={String(c.no)}>{label(c)} · {c.cwd}</option>)}
              </select>
                <input aria-label="Ticket (optional)" autoComplete="off" placeholder="Ticket (optional)" maxLength={40} pattern="[A-Z0-9\-]*" value={draft.ticket} onChange={e=>update({ticket:e.target.value.toUpperCase()})}/></>}
              {!s?.demo&&draft.target!=="demo"&&<label className="ws-code"><input type="checkbox" checked={draft.coding||selected?.name==="code"} disabled={selected?.name==="code"} onChange={e=>update({coding:e.target.checked})}/>Coding</label>}
              <button className="primary" disabled={frozen||missingTarget||!draft.text.trim()}>{starting?"Start session":s?.demo||draft.target==="demo"?"Simulate":s?.agent||draft.target?"Queue prompt":"Save prompt"}<ArrowUp size={15}/></button>
            </div>
            {missingTarget&&<small className="warning">Connect an available agent before sending this prompt.</small>}
            <small>{starting?"Opens a paid agent in "+data?.default?.folder:s?.demo||draft.target==="demo"?"Simulation only. No live agent or external request.":s?.agent||draft.target?"Check the destination. The agent may use paid tools.":"Stored on this Mac. Connect an agent to get a real response."} · ⌘ Enter</small>
            {protection&&!!(s?.agent||draft.target&&draft.target!=="demo")&&<small className="attention">Checkout hooks unverified. Review protection before external actions.</small>}
          </form>}
        </section>
        {!!family.length&&showActivity&&<Activity cards={family} events={data?.activity??[]} open={open}/>}
      </>}
    </main>
  </div>
}
