// Each observer supplies native-to-hook examples beside its own test data.
import {test} from "node:test";
import assert from "node:assert/strict";
import {readFileSync,readdirSync} from "node:fs";
const root=new URL("../crates/adapters/",import.meta.url);
for(const item of readdirSync(new URL("testdata/",root),{withFileTypes:true})){
 if(!item.isDirectory())continue;
 const name=item.name;
 const src=new URL("src/"+name+"/",root);
 if(!readdirSync(src).includes("bridge.mjs"))continue;
 test(name+" forwards only recognized events without prompt contents",async()=>{
   const {normalize}=await import(new URL("bridge.mjs",src));
   const cases=JSON.parse(readFileSync(new URL("testdata/"+name+"/events.json",root),"utf8"));
   for(const row of cases)assert.deepEqual(normalize(row.native,row.input.cwd),row.input);
   assert.equal(normalize({type:"bogus"},"/demo"),null);
   assert.equal(normalize({},"/demo"),null);
 });
}
