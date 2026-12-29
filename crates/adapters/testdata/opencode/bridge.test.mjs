import test from "node:test";
import assert from "node:assert/strict";
import {normalize} from "../../src/opencode/bridge.mjs";
test("observer ignores foreign directories, permission hooks and unbound sessions",()=>{
 const properties={sessionID:"s",info:{directory:"/another"}};
 assert.equal(normalize({type:"session.idle",properties},"/demo"),null);
 assert.equal(normalize({type:"permission.asked",sessionID:"s"},"/demo"),null);
 assert.equal(normalize({type:"session.created",id:"event-id"},"/demo"),null);
 assert.equal(normalize({type:"session.error",sessionID:"s"},"relative"),null);
});

import childProcess from "node:child_process";
import {EventEmitter} from "node:events";
import plugin from "../../src/opencode/bridge.mjs";

test("both plugin entrypoints deliver only lifecycle metadata to the selected hook",async t=>{
 const received=[];
 const settings={ACB_HOME:"/fixture/board",ACB_HOOK:"/fixture/acb-hook",ACB_OPENCODE_ROOT:"/demo"};
 for(const [key,value] of Object.entries(settings)){
   const original=process.env[key];
   process.env[key]=value;
   t.after(()=>{if(original===undefined)delete process.env[key];else process.env[key]=original});
 }
 t.mock.method(childProcess,"spawn",(file,args,opts)=>{
   const child=new EventEmitter();
   child.stdin=new EventEmitter();
   child.stdin.end=raw=>{
     received.push({file,args,shell:opts.shell,input:JSON.parse(raw)});
     child.emit("close",0);
   };
   return child;
 });
 const v1=await plugin.server({directory:"/demo"});
 const event={type:"session.idle",properties:{sessionID:"one",prompt:"private"}};
 await v1.event({event});
 const other=await plugin.server({directory:"/another"});
 await other.event({event});
 let signal;
 const cleanup=await plugin.setup({location:{directory:"/demo"},event:{
   async *subscribe(options){
     signal=options.signal;
     yield {type:"session.execution.succeeded",data:{sessionID:"one",prompt:"private"}};
   }
 }});
 await new Promise(resolve=>setImmediate(resolve));
 cleanup();
 assert.equal(signal.aborted,true);
 assert.equal(received.length,2);
 for(const call of received)assert.deepEqual(call,{file:settings.ACB_HOOK,args:["opencode"],shell:false,
   input:{session_id:"one",cwd:"/demo",hook_event_name:"Stop"}});
});
