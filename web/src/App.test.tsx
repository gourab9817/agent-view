import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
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
