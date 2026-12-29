// T3: select one synthetic pane. Never address a real terminal.
import test from "node:test";
import assert from "node:assert/strict";

function deliver(panes, tty, text, send) {
  const matches = panes.filter(pane => pane.tty === tty);
  if (!tty || matches.length !== 1 || matches[0].question || /\p{Cc}/u.test(text)) return false;
  send(matches[0], text);
  return true;
}
for (const app of ["Ghostty", "Terminal"]) {
  test(`T3 ${app} delivers only to a unique, idle target`, () => {
    const panes = Array.from({ length: 10 }, (_, i) => ({ app, tty: "/dev/ttys00" + i }));
    const seen = [];
    const send = (...args) => seen.push(args);
    const target = panes[6];
    assert.equal(deliver(panes, target.tty, "test", send), true);
    assert.equal(deliver(panes, "", "test", send), false);
    assert.equal(deliver([...panes, target], target.tty, "test", send), false);
    assert.equal(deliver(panes, target.tty, "test\r", send), false);
    target.question = true;
    assert.equal(deliver(panes, target.tty, "test", send), false);
    assert.deepEqual(seen, [[target, "test"]]);
  });
}
