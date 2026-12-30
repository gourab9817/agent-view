// Serve only the compiled assets and a synthetic API on a random loopback port.
import {readFileSync,readdirSync} from "node:fs";
import {createServer} from "node:http";
import {createRequire} from "node:module";
import assert from "node:assert/strict";
import {once} from "node:events";
const require=createRequire(new URL("../web/package.json",import.meta.url));
const {chromium}=require("@playwright/test");
const assets=new Map(readdirSync("web/dist/assets").map(f=>["/assets/"+f,readFileSync("web/dist/assets/"+f)]));
const index=readFileSync("web/dist/index.html");
const sample={name:"Test runner",origin:"session",kind:"terminal",children:[],repo:"tools",ticket:"ABC-42",cwd:"/test",execution:"working",needs_you:[],tools:[],column:"working",since:new Date().toISOString(),can:{answer:"no",open_terminal:"no"}};
const cards=Array.from({length:200},(_,i)=>({...sample,no:i+1,agent:"A"+(i+1),brand:i%2?"codex":"claude_code"}));
function ask(id){
 Object.assign(cards[0],{column:"waiting_for_response",execution:"waiting",can:{answer:"yes"},request:{id,kind:"permission",tool:"Bash",source:"signal",detail:{input:{command:"git push --force"}}}});
}
ask(1);
let stream;
const writes=[];
const work={tasks:[],criteria:[],tickets:[],chains:[],handoffs:[],usage:[],rules:[],results:[],drafts:[],versions:[],comparison:[],activity:[]};
const brands={claude_code:"Claude Code",codex:"Codex"};
const observers=readdirSync("crates/adapters/testdata",{withFileTypes:true}).filter(d=>d.isDirectory()).map(d=>d.name);
for(const brand of observers){
 brands[brand]=readFileSync("crates/adapters/src/"+brand+"/brand.txt","utf8").split("\n")[0];
}
const server=createServer(async(req,res)=>{
 if(req.url==="/v1/stream"){
   stream=res;
   res.writeHead(200,{"Content-Type":"text/event-stream"});
   res.write("event: reload\ndata: {}\n\n");
 }else if(req.url.startsWith("/v1/")){
   if(req.method==="POST"){
     let b="";for await(const chunk of req)b+=chunk;
     writes.push([req.url,JSON.parse(b),req.headers["x-acb-token"]]);
   }
   res.writeHead(200,{"Content-Type":"application/json"});
   if(req.url.startsWith("/v1/workspace")){
     res.end(JSON.stringify({sessions:[],turns:[],activity:[],targets:[],library:[],notify:false}));
     return;
   }
   if(req.url==="/v1/launch"){
     res.end(JSON.stringify(req.method==="GET"?{enabled:true,folders:["/test"],presets:{claude_code:["review"],codex:["qa"]}}:{launch_id:"fixture-1"}));
     return;
   }
   res.end(JSON.stringify(req.url.startsWith("/v1/work?")?work:req.url==="/v1/board"?{cards,brands,offline:false,token:"test",failures:{}}:{versions:[],events:[]}));
 }else{
   res.writeHead(200,{"Content-Type":assets.has(req.url)?req.url.endsWith(".css")?"text/css":"text/javascript":"text/html"});
   res.end(assets.get(req.url)??index);
 }
});
server.listen(0,"127.0.0.1");await once(server,"listening");
const url="http://127.0.0.1:"+server.address().port;
let browser;
try{
 browser=await chromium.launch({channel:"chrome",headless:true,args:["--disable-background-networking","--disable-sync"]});
 const page=await browser.newPage({viewport:{width:1440,height:940}});
 page.setDefaultTimeout(5000);
 const errors=[];
 page.on("pageerror",e=>errors.push(e.message));
 await page.route("**/*",r=>new URL(r.request().url()).origin===url?r.continue():r.abort());
 await page.goto(url+"/dev/cards");
 await page.locator('[data-card="A41"]').waitFor();
 await page.screenshot({path:"target/board.png"});
 await page.addScriptTag({path:require.resolve("axe-core/axe.min.js")});
 for(const colorScheme of ["light","dark"]){
   await page.emulateMedia({colorScheme});
   const issues=await page.evaluate(async()=> (await window.axe.run()).violations.filter(v=>["serious","critical"].includes(v.impact)).map(v=>[v.id,v.nodes[0].target]));
   assert.deepEqual(issues,[]);
 }
 await page.setViewportSize({width:375,height:812});
 assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
 await page.setViewportSize({width:1440,height:940});
 await page.goto(url);
 await page.getByRole("heading",{name:"What are you working on?"}).waitFor();
 await page.getByRole("button",{name:"Draft a request",exact:false}).click();
 assert.equal(await page.getByLabel("Prompt",{exact:true}).inputValue(),"\\support ");
 await page.getByRole("button",{name:"Board",exact:true}).click();
 await page.locator('[data-card="A200"]').waitFor({state:"attached"});
 assert.equal(await page.locator("[data-card]").count(),200);
 await page.keyboard.press("j");await page.keyboard.press("Enter");
 const review=page.getByText("I reviewed the command");
 await review.waitFor();
 assert.equal(await page.locator("#allow").count(),0);
 await review.click();
 await page.locator("#allow").waitFor();
 const start=performance.now();
 ask(2);stream.write("event: reload\ndata: {}\n\n");
 await review.waitFor();
 assert.ok(performance.now()-start<2000);
 assert.deepEqual(writes,[]);
 assert.equal(await page.locator("#allow").count(),0);
 await page.keyboard.press("d");
 await page.keyboard.type("Keep the branch");
 assert.equal(await page.locator("dialog[open]").count(),1);
 assert.equal(await page.locator(".request").count(),1);
 await page.locator("dialog[open] .request form").getByRole("button",{name:"Deny",exact:true}).click();
 await page.getByRole("dialog",{name:"Waiting"}).waitFor();
 assert.deepEqual(writes,[["/v1/requests/2/answer",{answer:"deny",message:"Keep the branch"},"test"]]);
 await page.keyboard.press("Escape");await page.keyboard.press("g");await page.keyboard.press("t");
 await page.getByRole("heading",{name:"Tickets",exact:true}).waitFor();
 await page.locator('[data-card="A200"]').scrollIntoViewIfNeeded();
 work.drafts.push({agent:"A200",id:1,action:"github.pr_comment",state:"held",body:"Before",destination:"Demo",fingerprint:"v1"});
 cards[199].needs_you=["checkout"];
 cards[199].column="waiting_for_checkout";
 stream.write("event: reload\ndata: {}\n\n");
 await page.locator('[data-card="A200"]').click();
 await page.getByLabel("Proposed revision").fill("After");
 await Promise.all([page.waitForResponse(r=>r.url().endsWith("/work/draft.edit")),page.getByRole("button",{name:"Save revision"}).click()]);
 assert.deepEqual(writes.at(-1),["/v1/work/draft.edit",{id:1,fingerprint:"v1",body:"After"},"test"]);
 await page.keyboard.press("Escape");
 await page.getByRole("button",{name:"Work",exact:true}).click();
 const panel=page.getByRole("dialog",{name:"Ticket work"});
 await panel.getByLabel("Ticket",{exact:true}).fill("ABC-123");
 await panel.getByLabel("Title").fill("Local simulation");
 await Promise.all([page.waitForResponse(r=>r.url().endsWith("/work/task.add")),panel.getByText("Add task",{exact:true}).click()]);
 assert.equal(writes.at(-1)[0],"/v1/work/task.add");
 assert.equal(writes.at(-1)[1].ticket,"ABC-123");
 for(const view of ["Criteria","Runs","Results","Drafts","Rules","Search","Compare","Catch up"])await panel.getByRole("navigation").getByRole("button",{name:view,exact:true}).click();
 await panel.getByText("Changes since (UTC)").waitFor();
 await page.keyboard.press("Escape");
 await page.getByRole("button",{name:"Start agent"}).click();
 const launch=page.getByRole("dialog",{name:"Start agent"});
 await launch.getByLabel("Agent brand").selectOption("codex");
 assert.equal(await launch.getByLabel("Codex profile").inputValue(),"qa");
 await launch.getByLabel("Initial prompt").fill("Check the queue");
 await launch.getByRole("button",{name:"Open new window"}).click();
 await launch.getByText(/Waiting for the new session/).waitFor();
 assert.deepEqual(writes.at(-1),["/v1/launch",{brand:"codex",preset:"qa",folder:"/test",terminal:"Terminal",prompt:"Check the queue"},"test"]);
 cards.push({...sample,no:201,agent:"A201",brand:"codex",launch_id:"fixture-1",name:"qa"});
 stream.write("event: reload\ndata: {}\n\n");
 await launch.getByRole("button",{name:"Open A201"}).click();
 await page.getByRole("dialog",{name:"A201 · qa"}).waitFor();
 await page.keyboard.press("Escape");
 await page.getByRole("button",{name:"Agents",exact:true}).click();
 for(const brand of observers){
   const n=cards.length+1;
   cards.push({...sample,brand,brand_name:brands[brand],no:n,agent:"A"+n});
   stream.write("event: reload\ndata: {}\n\n");
   const row=page.locator("section.group-row").filter({hasText:brands[brand]});
   await row.locator('[data-card="A'+n+'"]').waitFor({state:"attached"});
 }
 assert.deepEqual(errors,[]);
 console.log("Passed light/dark axe, mobile width, 200 cards, keyboard, SSE <2s, stale review reset and denial.");
}finally{
 await browser?.close();
 server.closeAllConnections();server.close();
}
