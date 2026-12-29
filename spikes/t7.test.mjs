// T7: snapshot complete transcript lines before simulated compaction.
import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

function snapshot(file) {
  if (!file) return { complete: false, count: 0 };
  const lines = readFileSync(file, "utf8").split("\n");
  const tail = lines.pop();
  return { complete: tail === "", count: lines.map(line => JSON.parse(line)).length };
}

for (const brand of ["claude", "codex"]) {
  test(`T7 ${brand} captures before truncation, flags missing or partial data`, t => {
    const { hooks } = JSON.parse(readFileSync(new URL(`../config/${brand}-hooks.example.json`, import.meta.url)));
    assert.ok(hooks.PreCompact[0].hooks[0].timeout > 5);
    const dir = mkdtempSync(join(tmpdir(), "acb-transcript-"));
    t.after(() => rmSync(dir, { recursive: true }));
    const file = join(dir, "fake.jsonl");
    writeFileSync(file, '{"role":"user"}\n{"role":"assistant"}\n');
    const before = snapshot(file);
    writeFileSync(file, '{"role":"summary"}\n{"pending":');
    assert.deepEqual(before, { complete: true, count: 2 });
    assert.deepEqual(snapshot(file), { complete: false, count: 1 });
    assert.equal(snapshot(null).complete, false);
  });
}
