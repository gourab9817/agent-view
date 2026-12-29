// T1: race a terminal and a hook reply using a monotonic fake clock.
import test from "node:test";
import assert from "node:assert/strict";

function prompt() {
  let outcome;
  return (source, decision, seconds) => {
    if (outcome) return "already_answered";
    if (source === "hook" && seconds >= 540) return "terminal";
    outcome = { source, decision };
    return outcome;
  };
}

for (const first of ["terminal", "hook"]) {
  test(`T1 ${first} wins, late approval ignored`, () => {
    const answer = prompt();
    assert.deepEqual(answer(first, "deny", 539), { source: first, decision: "deny" });
    assert.equal(answer(first === "terminal" ? "hook" : "terminal", "allow", 539), "already_answered");
  });
}
test("T1 timeout hands control back without approving", () => {
  const answer = prompt();
  assert.equal(answer("hook", "allow", 540), "terminal");
  assert.equal(answer("terminal", "deny", 600).decision, "deny");
});
