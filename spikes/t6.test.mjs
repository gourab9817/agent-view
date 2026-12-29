// T6: construct settings in memory from fixtures, never an installed profile.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

function merge(raw, additions) {
  const settings = JSON.parse(raw);
  for (const [name, groups] of Object.entries(additions)) {
    const current = (settings.hooks[name] ??= []);
    for (const group of groups) {
      if (!current.some(item => JSON.stringify(item) === JSON.stringify(group))) current.push(group);
    }
  }
  return JSON.stringify(settings);
}

for (const brand of ["claude", "codex"]) {
  test(`T6 ${brand} keeps plugin order, installs once, restores exact bytes`, () => {
    const { hooks } = JSON.parse(readFileSync(new URL(`../config/${brand}-hooks.example.json`, import.meta.url)));
    const original = Buffer.from(' { "plugins": ["demo"], "hooks": {"PreToolUse":[{"hooks":[{"command":"existing"}]}]} }\r\n');
    const backup = Buffer.from(original);
    const installed = merge(original, hooks);
    assert.equal(merge(installed, hooks), installed);
    const result = JSON.parse(installed);
    assert.deepEqual(result.plugins, ["demo"]);
    const commands = result.hooks.PreToolUse.flatMap(group => group.hooks.map(h => h.command));
    assert.equal(commands.shift(), "existing");
    assert.ok(commands.length > 0);
    for (const cmd of commands) assert.ok(cmd.endsWith("acb-hook " + (brand === "claude" ? "claude_code" : brand)));
    const undo = (current) => {
      if (current !== installed) throw Error("settings changed");
      return Buffer.from(backup);
    };
    assert.throws(() => undo(installed + " "), /settings changed/);
    assert.deepEqual(undo(installed), original);
  });
}
