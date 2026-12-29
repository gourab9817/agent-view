// T2: drive the documented deadline with synthetic time. No external tools run.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

for (const brand of ["claude", "codex"]) {
  const { hooks } = JSON.parse(readFileSync(new URL(`../config/${brand}-hooks.example.json`, import.meta.url)));
  for (const tool of ["mcp__test__comment", "Bash"]) {
    test(`T2 ${brand} ${tool} deadlines and missing hook`, () => {
      const entry = hooks.PreToolUse.find(({ matcher }) => !matcher || new RegExp(matcher).test(tool));
      const { timeout, onFailure } = entry.hooks[0];
      assert.ok(540 < timeout);
      const attempt = ({ elapsed = 0, running = true, installed = true }) => {
        if (!installed || elapsed >= timeout) return onFailure === "block" ? "deny" : "unprotected";
        return !running || elapsed >= 540 ? "deny" : "held";
      };
      assert.equal(attempt({ elapsed: 539 }), "held");
      assert.equal(attempt({ elapsed: 540 }), "deny");
      assert.equal(attempt({ running: false }), "deny");
      const expected = brand === "claude" && tool.startsWith("mcp__") ? "deny" : "unprotected";
      assert.equal(attempt({ installed: false }), expected);
      assert.equal(attempt({ elapsed: 900 }), expected);
    });
  }
}
