// T5: replay overlapping child lifetimes, including identical IDs in separate sessions.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

for (const brand of ["claude", "codex"]) {
  test(`T5 ${brand} child lifecycle stays with its parent`, () => {
    const { hooks } = JSON.parse(readFileSync(new URL(`../config/${brand}-hooks.example.json`, import.meta.url)));
    const sessions = new Map([["a", new Map()], ["b", new Map()]]);
    function event({ session_id, agent_id, agent_type, hook_event_name }) {
      assert.ok(hooks[hook_event_name]?.length);
      const children = sessions.get(session_id);
      if (!children || !agent_id) return "unknown";
      if (hook_event_name === "SubagentStart") {
        children.set(agent_id, { type: agent_type, state: "working" });
      } else if (children.has(agent_id)) {
        children.get(agent_id).state = "finished";
      } else return "unknown";
    }
    const first = { session_id: "a", agent_id: "1", agent_type: "prebuilt", hook_event_name: "SubagentStart" };
    event(first);
    event({ ...first, session_id: "b" });
    event({ ...first, agent_id: "2", agent_type: "session-made" });
    event({ ...first, hook_event_name: "SubagentStop" });
    assert.deepEqual([...sessions.get("a").values()], [
      { type: "prebuilt", state: "finished" }, { type: "session-made", state: "working" }
    ]);
    assert.equal(sessions.get("b").get("1").state, "working");
    assert.equal(event({ ...first, session_id: "" }), "unknown");
    assert.equal(event({ ...first, agent_id: "3", hook_event_name: "SubagentStop" }), "unknown");
  });
}
