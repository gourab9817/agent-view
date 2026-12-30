// Keep the board visible while inspecting a request. Only live data can authorize changes.
import { useEffect, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Columns3, Settings2, Search, Ticket, CircleHelp } from "lucide-react";
import { api, elapsed, oldest, type Card, type Board } from "./board";
import { BoardView } from "./BoardView";
import { Detail, Panel, Preferences, type Change } from "./Panels";
import { Launch } from "./Launch";
import { Protection, type ProtectionData } from "./Protection";
import { Work } from "./Work";
import { examples } from "./examples";
import { Workspace,isWorkspace } from "./Workspace";

const preview=location.pathname==="/dev/cards";
const route=()=>preview?location.hash.slice(1)||"/":location.pathname;
export function App(){
  const [path,setPath]=useState(route);
  const [filter,setFilter]=useState("");
  const [ticket,setTicket]=useState(path==="/tickets");
  const [lost,setLost]=useState(false);
  const [pending,setPending]=useState(0);
  const [,tick]=useState(0);
  const hover=useRef(false);
  const client=useQueryClient();
  const query=useQuery({queryKey:["board"],queryFn:()=>api<Board>("board"),enabled:!preview,
    refetchInterval:q=>q.state.data?.offline||lost?5000:false});
  const data=query.data;
  const coverage=useQuery({queryKey:["protection"],queryFn:()=>api<ProtectionData>("protection"),
    enabled:!preview&&!!data&&!data.offline&&!lost,refetchInterval:15000});
  const report=coverage.data;
  const gaps=report?.brands?.filter(b=>b.controls&&report.hooks[b.id]!=="configured").map(b=>b.label);
  const cards=preview?examples:data?.cards??[];
  const disabled=preview||!data||data.offline||lost||!!query.error;
  const waiting=cards.filter(c=>c.request||c.column.startsWith("waiting")).sort(oldest);
  const requests=waiting.filter(c=>c.request||c.column==="waiting_for_response");
  const card=cards.find(c=>"/a/"+c.agent===path);
  const panel=path==="/protection"||path==="/launch"||path==="/tasks"||path==="/jump"||path.startsWith("/a/")||path==="/waiting"||path==="/settings";
  const [background,setBackground]=useState(path);
  const base=panel?background:path;
  const inWorkspace=!preview&&isWorkspace(base);
  const boardPath=inWorkspace?base:ticket?"/tickets":preview?"/":"/board";
  function navigate(next:string){
    if(!panel)setBackground(path);
    if(next!==path)history.pushState(null,"",preview?"#"+next:next);
    setPath(next);
    if(next==="/"||next==="/board"||next==="/tickets")setTicket(next==="/tickets");
    mutation.reset();
  }
  function refresh(){
    setPending(0);
    void client.invalidateQueries({queryKey:["workspace"]});
    void client.invalidateQueries({queryKey:["work"]});
    if(location.pathname==="/protection")void client.invalidateQueries({queryKey:["protection"]});
    void client.invalidateQueries({queryKey:["board"]});
    void client.invalidateQueries({queryKey:["history"]});
  }
  const mutation=useMutation({
    mutationFn:({url,body,method}:{url:string;body:unknown;method:string})=>api(url,data?.token,body,method),
    onSettled:(_,err,args)=>{
      refresh();
      if(args.url.startsWith("work/exemption."))void client.invalidateQueries({queryKey:["protection"]});
      if(args.url==="settings")void client.invalidateQueries({queryKey:["settings"]});
      if(!err&&args.url.startsWith("requests/"))navigate("/waiting");
    }
  });
  const change:Change=(url,body={},method="POST")=>{
    if(!disabled&&!mutation.isPending)mutation.mutate({url,body,method});
  };
  useEffect(()=>{
    const pop=()=>{const p=route();setPath(p);if(p==="/"||p==="/tickets"||p==="/board")setTicket(p==="/tickets")};
    window.addEventListener("popstate",pop);
    let last=Date.now();
    const timer=setInterval(()=>{
      if(Date.now()-last>10000&&!preview){setLost(true);void query.refetch().then(r=>{if(!r.error)setLost(false)})}
      last=Date.now();tick(n=>n+1);
    },1000);
    return ()=>{clearInterval(timer);window.removeEventListener("popstate",pop)};
  },[]);
  useEffect(()=>{
    if(!data?.token)return;
    const feed=new EventSource("/v1/stream");
    feed.onopen=()=>{setLost(false);hover.current=false};
    feed.onerror=()=>setLost(true);
    feed.addEventListener("reload",()=>{
      if(hover.current&&document.querySelector(".agent:hover"))setPending(n=>n+1);
      else refresh();
    });
    return ()=>feed.close();
  },[data?.token]);
  useEffect(()=>{
    if(card?.not_seen&&!disabled)change("agents/"+card.no+"/seen");
  },[card?.no,card?.not_seen,disabled]);
  const prefix=useRef(0);
  useEffect(()=>{
    function key(e:KeyboardEvent){
      if(e.isComposing||e.repeat||e.altKey)return;
      const k=e.key.toLowerCase();
      if(e.metaKey||e.ctrlKey){
        if(k==="k"){e.preventDefault();navigate("/jump")}
        return;
      }
      if(e.target instanceof HTMLSelectElement||e.target instanceof HTMLInputElement||e.target instanceof HTMLTextAreaElement)return;
      if(card){
        if(k==="a")document.getElementById("allow")?.click();
        if(k==="d"){e.preventDefault();document.getElementById("reason")?.focus()}
        if(k==="t")document.getElementById("terminal")?.click();
      }
      if(k==="g"){prefix.current=Date.now();return}
      if(Date.now()-prefix.current<1200){
        prefix.current=0;
        if(k==="b"||k==="w"||k==="t")navigate(k==="b"?(preview?"/":"/board"):k==="w"?"/waiting":"/tickets");
        return;
      }
      if(!panel&&k==="/"){e.preventDefault();document.getElementById("search")?.focus()}
      if((!panel||path==="/waiting")&&(k==="j"||k==="k")){
        const buttons=waiting.map(c=>document.querySelector<HTMLButtonElement>((panel?"dialog ":"main ")+'[data-card="'+c.agent+'"]')).filter((el):el is HTMLButtonElement=>!!el);
        const index=buttons.findIndex(el=>el===document.activeElement);
        buttons[index===-1?(k==="j"?0:buttons.length-1):(index+(k==="j"?1:-1)+buttons.length)%buttons.length]?.focus();
      }
    }
    window.addEventListener("keydown",key);
    return ()=>window.removeEventListener("keydown",key);
  });
  const open=(c:Card)=>navigate("/a/"+c.agent);
  const title=card?card.agent+" · "+card.name:path==="/settings"?"Health and settings":path==="/waiting"?"Waiting":"Agent";
  const error=mutation.error&&<p role="alert" className="warning">{mutation.error.message}</p>;
  return <>
    {inWorkspace?<Workspace path={base} go={navigate} cards={cards} token={data?.token??""} disabled={disabled}
      error={query.error?.message} lost={lost||!!data?.offline} failures={Object.keys(data?.failures??{})}
      protection={!!coverage.error||!!gaps?.length} refresh={refresh}/>:<>
    <header>
      <strong><Columns3 size={18} aria-hidden/>Agent Control Board</strong>
      <nav aria-label="Board views">
        {!preview&&<button onClick={()=>navigate("/")}>Workspace</button>}
        <button aria-pressed={!ticket} onClick={()=>navigate(preview?"/":"/board")}><Columns3 size={15}/>Agents</button>
        <button aria-pressed={ticket} onClick={()=>navigate("/tickets")}><Ticket size={15}/>Tickets</button>
        {!preview&&<button disabled={!data} onClick={()=>navigate("/tasks")}>Work</button>}
        {!preview&&<button aria-pressed={path==="/protection"} disabled={!data} onClick={()=>navigate("/protection")}>Protection</button>}
      </nav>
      <span className="status"><i className={disabled?"":"online"}/>{preview?"Preview":disabled?"Disconnected":"Live"}</span>
      <button aria-label="Health and settings" disabled={preview||!data} onClick={()=>navigate("/settings")}><Settings2 size={17}/></button>
    </header>
    <main>
      <div className="toolbar"><h1>{ticket?"Tickets":"Agents"}</h1>
        <button className="needs" onClick={()=>navigate("/waiting")}><CircleHelp size={16}/>{requests.length} answers · {waiting.length-requests.length} checkout{waiting.length>0&&" · longest "+elapsed(waiting[0].since)}</button>
        {!preview&&<button disabled={disabled} onClick={()=>navigate("/launch")}>Start agent</button>}
        {pending>0&&<button onClick={refresh}>{pending} updates</button>}
        <label className="search"><Search aria-hidden size={15}/><input id="search" type="search" aria-label="Filter cards" placeholder="Filter cards" value={filter} onChange={e=>setFilter(e.target.value)}/><kbd>/</kbd></label>
      </div>
      {query.error&&<p role="alert">{query.error.message} <button onClick={refresh}>Retry</button></p>}
      {(lost||data?.offline)&&<p role="alert">Showing the last update. Changes are paused until the connection returns.</p>}
      {Object.keys(data?.failures??{}).map(part=><p role="alert" key={part}>{part} keeps restarting. Check health and settings.</p>)}
      {coverage.error&&<p role="alert">Protection could not be verified. Check the service.</p>}
      {!!gaps?.length&&<p role="alert">Checkout hooks missing or unverified for {gaps.join(", ")}. Review Protection before running outside actions.</p>}
      {!panel&&error}
      <div onMouseOver={e=>{hover.current=!!(e.target as Element).closest(".agent")}} onMouseOut={e=>{
        if(!(e.relatedTarget instanceof Element&&e.relatedTarget.closest(".agent"))){hover.current=false;if(pending)refresh()}
      }}>
        <BoardView labels={data?.brands} cards={cards} filter={filter} byTicket={ticket} open={open} move={(c,key)=>change("sessions/"+c.session_id,{ticket:key},"PATCH")} disconnected={!preview&&!data}/>
      </div>
      {ticket&&cards.length===0&&<p>No tickets yet.</p>}
      <footer><kbd>J</kbd><kbd>K</kbd> Move through waiting cards <kbd>Enter</kbd> Open <kbd>⌘ K</kbd> Jump to</footer>
    </main></>}
    {panel&&<Panel key={path} title={path==="/protection"?"Checkout protection":path==="/launch"?"Start agent":path==="/tasks"?"Ticket work":path==="/jump"?"Jump to":title} close={()=>navigate(boardPath)}>
      {error}
      {disabled&&<p className="notice">{preview?"Read-only preview":"Changes paused. Reconnect before taking action."}</p>}
      {path==="/protection"?(report?.brands?<Protection report={report} cards={cards} disabled={disabled||!!coverage.error||mutation.isPending} change={change}/>:<p role="status">{coverage.error?.message??"Checking hooks…"}</p>):path==="/launch"&&!preview?<Launch token={data?.token??""} cards={cards} disabled={disabled} open={open}/>:path==="/tasks"?<Work cards={cards} change={change} disabled={disabled||mutation.isPending}/>:path==="/jump"?<Jump cards={cards} go={navigate}/>:path==="/waiting"?<section>
        {!waiting.length&&"All caught up."}
        {waiting.map(c=><button className="wait-row" key={c.no} data-card={c.agent} onClick={()=>open(c)}>
          <span>{c.agent} · {c.name}<small>{c.request?.tool||c.request?.detail.message||c.execution}</small>
          <small>{c.cwd}</small>{c.request?.detail.input!=null&&<code>{JSON.stringify(c.request.detail.input)}</code>}</span>{elapsed(c.since)}
        </button>)}
      </section>:<fieldset disabled={disabled||mutation.isPending}>
        {path==="/settings"?<Preferences change={change}/>:card?<Detail key={card.agent+"-"+(card.request?.id??"idle")} card={card} change={change} preview={preview}/>:<p>{query.isFetching?"Loading…":"Agent unavailable"}</p>}
      </fieldset>}
    </Panel>}
  </>
}
function Jump({cards,go}:{cards:Card[];go:(path:string)=>void}){
  const [search,set]=useState("");
  const destinations=[["Workspace","/"],["Agents","/board"],["Needs you","/inbox"],["Library","/library"],["Tickets","/tickets"],["Waiting","/waiting"],...cards.map(c=>[c.agent+" · "+c.name+" · "+(c.ticket||"Unassigned"),"/a/"+c.agent])];
  const hits=destinations.filter(([name])=>name.toLowerCase().includes(search.toLowerCase()));
  return <section><input aria-label="Find an agent, ticket or screen" autoFocus value={search} onChange={e=>set(e.target.value)} onKeyDown={e=>{if(e.key==="Enter"&&hits.length)go(hits[0][1])}}/>
    {hits.map(([name,p])=><button className="wait-row" key={p} onClick={()=>go(p)}>{name}</button>)}</section>
}
