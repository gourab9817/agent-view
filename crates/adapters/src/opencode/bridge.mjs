// Opt-in local observer for the OpenCode server plugin APIs. Never forward message content.
import childProcess from "node:child_process";
import {isAbsolute} from "node:path";

const kinds=new Map([
  ["session.created","SessionStart"],["session.deleted","SessionEnd"],
  ["session.execution.started","UserPromptSubmit"],["session.execution.succeeded","Stop"],
  ["session.execution.interrupted","Interrupt"],["session.execution.failed","Error"],
  ["session.idle","Stop"],["session.error","Error"]
]);
export function normalize(event,cwd){
  if(typeof cwd!=="string"||!isAbsolute(cwd))return null;
  const data=event?.properties??event?.data??event;
  const info=data?.info??data?.session;
  const session=data?.sessionID??event?.sessionID??info?.id;
  if(typeof session!=="string"||!session||session.length>256)return null;
  if([event.directory,data.directory,info?.directory].some(dir=>dir!=null&&dir!==cwd))return null;
  const kind=event.type==="session.status"&&data.status?.type==="busy"?
    "UserPromptSubmit":kinds.get(event.type);
  if(!kind)return null;
  return {session_id:session,cwd,hook_event_name:kind};
}

function forward(event,cwd){
  const hook=process.env.ACB_HOOK;
  const home=process.env.ACB_HOME;
  if(!hook||!isAbsolute(hook)||!home||!isAbsolute(home)||!cwd||cwd!==process.env.ACB_OPENCODE_ROOT)return;
  const input=normalize(event,cwd);
  if(!input)return;
  return new Promise(resolve=>{
    const child=childProcess.spawn(hook,["opencode"],{shell:false,stdio:["pipe","ignore","ignore"],
      env:{ACB_HOME:home,TERM_PROGRAM:process.env.TERM_PROGRAM},
      timeout:2000});
    child.once("error",resolve);
    child.once("close",resolve);
    child.stdin.on("error",()=>{});
    child.stdin.end(JSON.stringify(input));
  });
}

export default {
  id:"acb-observer",
  async server({directory}){
    return {event:async({event})=>{try{await forward(event,directory)}catch{/* Observation must not interrupt a session. */}}};
  },
  async setup(ctx){
    const controller=new AbortController();
    const types=[...kinds.keys()].filter(t=>t.startsWith("session.execution.")||t==="session.created"||t==="session.deleted");
    void (async()=>{
      for await(const event of ctx.event.subscribe({types,signal:controller.signal})){
        await forward(event,ctx.location.directory);
      }
    })().catch(()=>{});
    return ()=>controller.abort();
  }
};
