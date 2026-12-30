import {renderToStaticMarkup} from "react-dom/server";
import {expect,test} from "vitest";
import {examples} from "./examples";
import {QueryClient,QueryClientProvider} from "@tanstack/react-query";
import {Activity,Timeline,Workspace} from "./Workspace";
import {attention,available,group,shortcut,status,type Session,type Turn} from "./workspaceData";

const thread:Session={id:2,title:"Find billing request",agent:40,pinned:false,archived:false,paused:false,updated:"",connected:true,unread:0,running:false,pending:1};
const root=examples.find(c=>c.no===40)!;
const family=examples.filter(c=>c.no===40||c.parent===root.agent).map(c=>({...c,session_id:root.session_id}));

test("subagents stay attached and blockers surface before a queued turn",()=>{
 const cards=[...family,{...root,no:100,agent:"A100",session_id:"other",ticket:root.ticket}];
 expect(group(thread,cards).map(c=>c.no)).toEqual([40,42,43]);
 expect(attention(cards).map(c=>c.no)).toEqual([42]);
 expect(status(thread,cards)).toBe("Needs you");
 expect(available([thread],[40,100],cards).map(c=>c.no)).toEqual([100]);
 expect(status({...thread,paused:true},[root])).toBe("Paused");
 expect(status({...thread,agent:undefined},[])).toBe("Saved locally");
});
test("shortcuts take a complete name and show exactly the stored procedure",()=>{
 const entries=["backend","backend review","support"].map(name=>({name,body:name,builtin:true}));
 expect(shortcut("\\backend review https://example.invalid",entries)?.name).toBe("backend review");
 expect(shortcut("\\backendish",entries)).toBeUndefined();
 expect(shortcut("support",entries)).toBeUndefined();
});
test("support output is plain text, interrupted work is never auto-retried",()=>{
 const turn:Turn={id:12,body:"\\support client",created:"2026-01-01",reply:"<img src='https://example.invalid'>",state:"interrupted"};
 const html=renderToStaticMarkup(<Timeline turns={[turn]} disabled run={()=>{}} reuse={()=>{}}/>);
 expect(html).toContain("&lt;img");
 expect(html).not.toContain("<img");
 expect(html).not.toContain("Execute");
 expect(html).toContain("Use as draft");
 expect(html).not.toContain("Allow");
});
test("activity distinguishes a tool from its parent, including child results",()=>{
 const html=renderToStaticMarkup(<Activity cards={family} events={[{id:1,agent:42,event:"tool.finished",tool:"mcp__demo__search",at:"2026-01-01",files:["src/lib.rs"]}]} open={()=>{}}/>);
 for(const text of ["Main session","Explore","mcp__demo__search","src/lib.rs"])expect(html).toContain(text);
});

test("workspace routes keep prompts local, show outstanding decisions and offer read-only outputs",()=>{
 const show=(path:string)=>{
   const cache=new QueryClient();
   const id=path==="/s/2"?2:undefined;
   cache.setQueryData(["workspace",id,undefined],{sessions:[thread],library:[{name:"support",body:"Draft only",builtin:true}],targets:[],notify:false,
     turns:[{id:2,created:"2026-01-01",body:"\\support client",state:"answered",reply:"curl https://example.invalid"}],activity:[]});
   return renderToStaticMarkup(<QueryClientProvider client={cache}><Workspace path={path} go={()=>{}} refresh={()=>{}}
     token="fixture" cards={family} disabled={false} lost={false} failures={[]} protection={false}/></QueryClientProvider>);
 };
 const welcome=show("/");
 expect(welcome).toContain("Save locally");
 expect(welcome).toContain("Local simulation");
 expect(welcome).not.toContain("Start session");
 expect(show("/inbox")).toContain("A42");
 expect(show("/library")).toContain("Draft only");
 const session=show("/s/2");
 expect(session).toContain("curl https://example.invalid");
 expect(session).toContain("Review A42");
 expect(session).toContain("Outputs");
 expect(session).not.toContain("Allow once");
});
