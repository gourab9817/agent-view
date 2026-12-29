// Pass only synthetic standard input. No CLI sessions, profiles or running service are needed.
import {spawnSync} from "node:child_process";
import {mkdtempSync,rmSync,existsSync,readdirSync,readFileSync} from "node:fs";
import {resolve} from "node:path";
import assert from "node:assert/strict";
const home=mkdtempSync(resolve("target/hook-"));
try{
 const times=[];
 for(let i=0;i<500;i++){
   const input=JSON.stringify({cwd:home,session_id:"test",hook_event_name:"PostToolUse",tool_name:"Bash",tool_input:{token:"fixture-only"}});
   const then=performance.now();
   const run=spawnSync("target/release/acb-hook",["codex"],{env:{ACB_HOME:home},input,encoding:"utf8",timeout:2000});
   times.push(performance.now()-then);
   assert.equal(run.status,0);assert.equal(run.stdout,"");assert.equal(run.stderr,"");
 }
 const dir=home+"/spool";
 const files=existsSync(dir)?readdirSync(dir):[];
 for(const name of files)assert.ok(!readFileSync(dir+"/"+name,"utf8").includes("fixture-only"));
 const p95=times.sort((a,b)=>a-b)[474];
 console.log("500 synthetic hook launches, p95 ms",p95.toFixed(2),"spooled",files.length);
 assert.ok(p95<=50);
 if(files.length===0)console.log("No verified ancestor. Only silent rejection was measured.");
 else assert.equal(files.length,500);
}finally{rmSync(home,{recursive:true,force:true})}
