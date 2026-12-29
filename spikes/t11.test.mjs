// T11: simulate background discovery and build an attach argument list without launching a CLI.
import assert from "node:assert/strict";
import test from "node:test";

function attach(list, id) {
  if (!/^[a-zA-Z0-9][a-zA-Z0-9-]*$/.test(id)) return null;
  const matches = JSON.parse(list).filter(item => item.id === id);
  if (matches.length !== 1 || !["working", "blocked", "stopped"].includes(matches[0].state)) return null;
  return ["claude", "attach", id];
}
test("T11 only an unambiguous session can be attached", () => {
  for (const state of ["working", "blocked", "stopped"]) {
    const item = { id: "bg-1", state };
    assert.deepEqual(attach(JSON.stringify([item]), item.id), ["claude", "attach", item.id]);
    assert.equal(attach(JSON.stringify([item, item]), item.id), null);
  }
  for (const id of ["--help", "", "id;exit"]) {
    assert.equal(attach(JSON.stringify([{ id, state: "working" }]), id), null);
  }
  assert.equal(attach("[]", "bg-1"), null);
  assert.equal(attach('[{"id":"bg-1","state":"unknown"}]', "bg-1"), null);
});
