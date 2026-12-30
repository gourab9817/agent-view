// The terminal acknowledging a new window does not prove the agent started.
import {useEffect, useState} from "react";
import {useMutation, useQuery} from "@tanstack/react-query";
import {api,brands,type Card,type Brand} from "./board";

export interface Options {
  enabled:boolean;
  folders:string[];
  presets:Partial<Record<Brand,string[]>>;
}

export function Launch({cards,token,disabled,open}:{cards:Card[];token:string;disabled:boolean;open:(card:Card)=>void}){
  const options=useQuery({queryKey:["launch"],queryFn:()=>api<Options>("launch")});
  const [selection,select]=useState<Brand>();
  const [late,setLate]=useState(false);
  const start=useMutation({
    mutationFn:(body:Record<string,FormDataEntryValue>)=>api<{launch_id:string}>("launch",token,body),
    retry:false
  });
  const id=start.data?.launch_id;
  useEffect(()=>{
    if(!id)return;
    const timer=setTimeout(()=>setLate(true),60000);
    return ()=>clearTimeout(timer);
  },[id]);
  if(id){
    const card=cards.find(c=>c.launch_id===id);
    return <section aria-live="polite">
      {card?<><h3>{card.name} is on the board</h3><button className="primary" onClick={()=>open(card)}>Open {card.agent}</button></>:
        <p>{late?"No start event received. Check the new window and hook setup before trying again.":"Waiting for the new session to report in…"}</p>}
    </section>;
  }
  if(options.error)return <section role="alert">{options.error.message}</section>;
  const cfg=options.data;
  if(!cfg)return <section>Loading launch options…</section>;
  const available=Object.keys(cfg.presets) as Brand[];
  const brand=selection??available[0];
  if(!cfg.enabled||!cfg.folders.length||!brand)return <section>
    <h3>Launch is off</h3>
    <p>Configure terminal access, trusted folders and agent presets in the board’s config.toml, then restart the service.</p>
  </section>;
  return <section>
    <p>Open a new window. The selected agent will receive your prompt immediately and may use paid tokens.</p>
    <form className="launch" onSubmit={e=>{
      e.preventDefault();
      if(disabled||start.isPending)return;
      start.mutate(Object.fromEntries(new FormData(e.currentTarget)));
    }}>
      <fieldset disabled={disabled||start.isPending}>
        <label>Folder<select name="folder" required>{cfg.folders.map(p=><option key={p}>{p}</option>)}</select></label>
        <label>Agent brand<select name="brand" value={brand} onChange={e=>select(e.target.value as Brand)}>
          {available.map(b=><option key={b} value={b}>{brands[b]}</option>)}</select></label>
        <label>{brand==="codex"?"Codex profile":"Prebuilt agent"}<select name="preset" key={brand} required>
          {cfg.presets[brand]?.map(p=><option key={p}>{p}</option>)}</select></label>
        <label>Terminal app<select name="terminal"><option>Terminal</option><option>Ghostty</option></select></label>
        <label>Initial prompt<textarea name="prompt" rows={5} required maxLength={8000} placeholder="Describe the first task"/></label>
        {start.error&&<p role="alert">{start.error.message}</p>}
        <button className="primary">{start.isPending?"Opening…":"Open new window"}</button>
      </fieldset>
    </form>
  </section>;
}
