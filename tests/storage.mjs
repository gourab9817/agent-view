// Exercise release binaries against a private container, including outage and restore.
import {spawn,execFileSync} from "node:child_process";
import {randomUUID} from "node:crypto";
import {readFileSync,writeFileSync,mkdtempSync,mkdirSync,readdirSync,renameSync,rmSync,existsSync} from "node:fs";
import {resolve} from "node:path";
import {setTimeout as wait} from "node:timers/promises";
import assert from "node:assert/strict";
import {once} from "node:events";
import {createServer} from "node:net";

async function unused(){
 const socket=createServer().listen(0,"127.0.0.1");await once(socket,"listening");
 const port=socket.address().port;socket.close();return port;
}
const home=mkdtempSync(resolve("target/acb-run-"));
const port=String(await unused()),http=await unused();
const env={...process.env,ACB_HOME:home,ACB_DB_PORT:port};
const bin=resolve(process.env.ACB_BIN??"target/release/acb");
const acb=(...args)=>execFileSync(bin,args,{env,encoding:"utf8",timeout:90000});
const pg=(tool,db,...args)=>execFileSync(tool,["-h","127.0.0.1","-p",port,"-U","acb",...args,db],{env:{...env,PGPASSWORD:readFileSync(home+"/.env","utf8").trim().split("=")[1]},encoding:"utf8",timeout:15000}).trim();
const query=(q,db="acb")=>pg("psql",db,"-XAtq","-v","ON_ERROR_STOP=1","-c",q);
const url="http://127.0.0.1:"+http;
async function until(fn){
 for(let n=0;n<240;n++){if(await fn())return;await wait(250)}
 throw Error("Timed out waiting for "+fn);
}
let service;
try{
 writeFileSync(home+"/config.toml",'[http]\nport='+http+'\n[notify]\nafter_seconds=86400\n');
 acb("up");acb("up");
 const boot=async()=>{
   service=spawn(bin,["boot"],{env,stdio:["ignore","ignore","inherit"]});
   await until(async()=>existsSync(home+"/run/acb.sock") &&
     await fetch(url+"/v1/board").then(r=>r.status===401).catch(()=>false));
 };
 await boot();
 await until(()=>existsSync(home+"/samples.json"));
 const report=JSON.parse(acb("report"));
 assert.ok(report.samples>=1 && report.peak_service_mib>0 && report.peak_db_mib>0);
 assert.deepEqual(report.manual_daily_counts,[]);
 console.log("Verified local memory samples for the service and private database");
 if(!process.argv.includes("--service-only")){
   const marker=query("select count(*) from _sqlx_migrations");
   service.kill("SIGKILL");await once(service,"exit");
   await boot();
   assert.equal(query("select count(*) from _sqlx_migrations"),marker);
   console.log("Abrupt exit and restart with the same migrations passed");
 }
 assert.equal((await fetch(url+"/v1/board")).status,401);
 assert.equal((await fetch(url+"/v1/login",{method:"POST",headers:{Origin:"https://invalid.test","Content-Type":"application/json"},body:"{}"})).status,403);
 if(!process.argv.includes("--service-only")){
 const started=Date.now();
 acb("down");
 const keys=[];
 for(let i=0;i<1000;i++){
  const id=randomUUID(); keys.push(id);
  const record=JSON.stringify({event_key:id,at:Date.now(),brand:i%2?"claude_code":"codex",input:{session_id:"test-"+(i%2),cwd:home,hook_event_name:"PostToolUse",tool_input:{token:"fake-sensitive-value"}}});
  const file=home+"/spool/"+String(i).padStart(5,"0")+"-"+id;
  writeFileSync(file+".tmp",record);renameSync(file+".tmp",file+".json");
  if(i%50===49)await wait(3000);
 }
 console.log("Spool written during outage, ms",Date.now()-started);
 assert.equal(readdirSync(home+"/spool").length,1000);
 const failed=JSON.parse(readFileSync(home+"/run/health.json","utf8"));
 assert.ok(failed.spool>=3);
 console.log("Supervisor reports failed loader. API still responds.");
 assert.equal((await fetch(url+"/v1/board")).status,401);
 acb("up");
 await until(()=>readdirSync(home+"/spool").length===0);
 assert.deepEqual(query("select event_key from agentdb.events").split("\n").sort(),keys.sort());
 assert.equal(query("select count(*) from agentdb.events where payload::text like '%fake-sensitive-value%'"),"0");
 console.log("1,000 event IDs match, masked before insert");
 acb("backup");
 pg("createdb","restore_test");
 const file=readdirSync(home+"/backups").filter(f=>f.endsWith(".dump")).sort().at(-1);
 pg("pg_restore",home+"/backups/"+file,"--exit-on-error","-d","restore_test");
 assert.deepEqual(query("select event_key from agentdb.events","restore_test").split("\n").sort(),keys.sort());
 console.log("Fresh restore verified");
 }
 service.kill("SIGINT");await once(service,"exit");
 writeFileSync(home+"/simulation-only","");
 execFileSync("cargo",["test","--locked","-p","acb","simulation::local_round_trip","--","--ignored"],{env:{...env,SQLX_OFFLINE:"true"},stdio:"inherit",timeout:120000});
 assert.equal(query("select count(*) from agentdb.transcript_entries where raw like '%syntheticsecret%'"),"0");
 assert.equal(query("select count(*) from agentdb.context_versions"),"2");
}finally{
 if(service && service.exitCode===null && service.signalCode===null){service.kill("SIGINT");await once(service,"exit")}
 if(existsSync(home+"/instance"))acb("down");
 rmSync(home,{recursive:true,force:true});
}
