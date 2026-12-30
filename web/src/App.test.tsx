import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import { level,Protection } from "./Protection";
import { Drafts } from "./Work";
import { BoardView } from "./BoardView";
import { groups, risky, elapsed } from "./board";
import { examples } from "./examples";

test("disconnected view keeps both sections and hides controls",()=>{
  const html=renderToStaticMarkup(<BoardView cards={[]} filter="" byTicket={false} open={()=>{}} move={()=>{}} />);
  expect(html).toContain("Claude Code"); expect(html).toContain("Codex");
  expect(html).not.toContain("Allow once");
});
test("waiting child lifts its family and matches search",()=>{
 const {rows}=groups(examples,false,"A42");
 expect(rows.get("Claude Code")?.[0]?.column).toBe("waiting_for_response");
 expect(groups(examples,true,"").rows.get("ABC-123")?.length).toBeGreaterThan(1);
});
test("risky commands require review",()=>{
 for(const cmd of ["rm -r x","git push --force","deploy api"]){
 expect(risky({id:1,kind:"permission",source:"signal",detail:{input:{command:cmd}},asked_at:""})).toBe(true)}
 expect(elapsed("1970-01-01T00:00:00Z",61000)).toBe("1m 1s");
});

test("a registered observer has its own section and ticket group",()=>{
 const card={...examples[0],parent:undefined,brand:"fixture",brand_name:"Local observer",ticket:"ABC-42"};
 expect(groups([card],false,"observer").rows.get("Local observer")?.[0]?.agent).toBe(card.agent);
 expect(groups([card],true,"").rows.get("ABC-42")?.length).toBe(1);
});

test("intercepted drafts show the exact retry instead of editing the tool input",()=>{
 const draft={agent:"A1",id:1,action:"git.commit",destination:"/demo · main",state:"held",body:"git commit -m demo",fingerprint:"v1"};
 const show=(hook_tool?:string)=>renderToStaticMarkup(<Drafts drafts={[{...draft,hook_tool}]} change={()=>{}}/>);
 expect(show()).toContain("Save revision");
 const html=show("Bash");
 expect(html).toContain("git commit -m demo");
 expect(html).toContain("retry the exact tool call");
 expect(html).toContain("Approve displayed revision");
 expect(html).not.toContain("Save revision");
});

test("protection distinguishes missing hooks, observations and card exemptions",()=>{
 const blocked={no:42,brand:"codex",level:"blocked" as const,action:"git.commit",at:"2026-01-01"};
 expect(level("configured",true,[blocked])).toBe("Blocked");
 expect(level("configured",true,[blocked,{...blocked,level:"seen"}])).toBe("Only seen");
 expect(level("missing",true,[blocked])).toBe("Not detected");
 expect(level("configured",true,[])).toBe("Not tested");
 const report={hooks:{codex:"configured"},brands:[{id:"codex",label:"Codex",controls:true}],
   evidence:[blocked],actions:["git.commit","git.push"],exemptions:[{id:1,owner_no:42,action:"git.push"}],
   wait_seconds:90,messages:false,typing:false};
 const html=renderToStaticMarkup(<Protection report={report} cards={examples} disabled change={()=>{}}/>);
 expect(html).toContain("Blocked");
 expect(html).toContain("Not tested");
 expect(html).toContain("Revoke exemption");
 expect(html).toContain("fieldset disabled");
});
