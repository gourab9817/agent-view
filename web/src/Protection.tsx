// Historical hook observations are evidence for individual actions only.
import {useState} from "react";
import type {Card} from "./board";
import type {Change} from "./Panels";

type Evidence={no:number;brand:string;action:string;level:"blocked"|"seen";at:string};
type Brand={id:string;label:string;controls:boolean};
export interface ProtectionData {
  hooks:Record<string,string>;
  brands:Brand[];
  evidence:Evidence[];
  actions:string[];
  exemptions:{id:number;owner_no:number;action:string}[];
  wait_seconds:number;
  messages:boolean;
  typing:boolean;
}
export function level(hook:string,controls:boolean,events:Evidence[]){
  if(events.some(e=>e.level==="seen"))return "Only seen";
  if(!controls||hook==="missing"||hook==="changed")return "Not detected";
  if(hook==="configured"&&events.length)return "Blocked";
  return "Not tested";
}
export function Protection({report,cards,disabled,change}:{report:ProtectionData;cards:Card[];disabled:boolean;change:Change}){
  const [selected,select]=useState("");
  const agents=cards.filter(c=>c.can.checkout!=="no"&&c.execution!=="disconnected");
  const agent=agents.find(c=>String(c.no)===selected);
  const [action,setAction]=useState("");
  return <div className="work protection">
    <p>Blocked means the board held a matching call. Hook trust and indirect scripts still need separate checks. Only seen means a tool result arrived without a matching release.</p>
    <p>Connected wait {report.wait_seconds}s · Messages {report.messages?"on":"off"} · Terminal typing {report.typing?"on":"off"}</p>
    <h3>Checkout exemptions</h3>
    <p>One selected card can skip review for one action. Compound commands and calls without an ID still require review.</p>
    <fieldset disabled={disabled}>
      <form onSubmit={e=>{e.preventDefault();if(agent&&action)change("work/exemption.add",{id:agent.no,action});setAction("")}}>
        <label>Agent<select required value={selected} onChange={e=>select(e.target.value)}>
          <option value="">Choose one agent</option>
          {agents.map(c=><option key={c.no} value={c.no}>{c.agent} · {c.name} · {c.brand_name??c.brand}</option>)}
        </select></label>
        <label>Action<select required value={action} onChange={e=>setAction(e.target.value)}>
          <option value="">Choose one action</option>
          {report.actions.filter(v=>v!=="unknown.outside").map(v=><option key={v}>{v}</option>)}
        </select></label>
        <button disabled={!agent||!action}>Exempt {agent?.agent??"agent"} from {action||"one action"}</button>
      </form>
      {!report.exemptions.length&&<p>No active exemptions.</p>}
      {report.exemptions.map(r=><article key={r.id}>A{r.owner_no} · {r.action}
        <button onClick={()=>change("work/exemption.remove",{id:r.id})}>Revoke exemption</button></article>)}
    </fieldset>
    {report.brands.map(b=><section key={b.id}>
      <h3>{b.label}</h3>
      <p>{b.controls?"PreToolUse hook · "+report.hooks[b.id]:"Observation only"}</p>
      <table><thead><tr><th scope="col">Action</th><th scope="col">Evidence</th></tr></thead>
      <tbody>{report.actions.map(a=>{
        const events=report.evidence.filter(e=>e.brand===b.id&&e.action===a);
        const status=level(report.hooks[b.id],b.controls,events);
        return <tr key={a}><th scope="row">{a}</th><td>
          <strong>{status}</strong>
          {events.map(e=><small key={e.no}>A{e.no} · {e.level==="blocked"?"held":"seen"} · {new Date(e.at).toLocaleString()}</small>)}
        </td></tr>
      })}</tbody></table>
    </section>)}
  </div>
}
