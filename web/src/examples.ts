// Synthetic preview at /dev/cards. Never sent to the API.
import type { Card, Column } from "./board";
function sample(no:number,name:string,column:Column,ticket:string,action:string,extra:Partial<Card>={}):Card {
  const since = new Date(Date.now() - (no*31777)%1200000).toISOString();
  return {no,name,agent:"A"+no,brand:no<47?"claude_code":"codex",session_id:"sample"+no,
    origin:"prebuilt",kind:"terminal",children:[],ticket,repo:"billing-api",branch:ticket+"-sessions",
    model:no<47?"Claude":"Codex",cwd:"~/projects/billing-api",action,execution:column==="stalled"?"disconnected":"working",
    needs_you:[],column,since,tools:[],not_seen:false,can:{answer:"no",open_terminal:"no"},...extra};
}
const ask=(id:number,cmd:string)=>({id,kind:"permission",source:"signal" as const,tool:"Bash",asked_at:new Date().toISOString(),detail:{input:{command:cmd}}});
export const examples:Card[]=[
 sample(41,"backend-coder","waiting_for_response","ABC-123","Bash",{execution:"waiting",request:ask(1,"npm run migrate -- --env test")}),
 sample(38,"pr-reviewer","waiting_for_checkout","ABC-118","Pull request comment",{repo:"web-portal",execution:"finished",not_seen:true}),
 sample(40,"Main session","working","ABC-123","Editing session_store.rs",{children:["A42","A43"]}),
 sample(42,"Explore","waiting_for_response","ABC-123","Read",{parent:"A40",request:ask(2,"cat Cargo.toml")}),
 sample(43,"requirements","done","ABC-123","Done",{parent:"A40",execution:"finished"}),
 sample(44,"qa-runner","in_review","ABC-120","Running 48 tests",{stage:"review"}),
 sample(46,"schema-review","working","ABC-122","Checking indexes",{kind:"background"}),
 sample(47,"Main session","waiting_for_response","ABC-131","",{repo:"docs-site",execution:"waiting",request:{...ask(3,""),source:"text",kind:"question",detail:{message:"Which date format should the page use?"}}}),
 sample(50,"frontend-coder","working","ABC-123","Updating session history",{repo:"web-portal"}),
 sample(51,"log-search","stalled","","Research",{stalled_reason:"Terminal closed"}),
 sample(52,"build","queued","ABC-119","Waiting for tests",{execution:"queued"}),
 sample(53,"reviewer","done","ABC-115","Reviewed",{execution:"finished"}),
];
