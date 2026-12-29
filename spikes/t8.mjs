// T8: kill the spool loader after its commit and before acknowledging the batch.
import assert from "node:assert/strict";
import { execFileSync, fork } from "node:child_process";
import { randomUUID } from "node:crypto";
import { once } from "node:events";
import { existsSync, readFileSync, unlinkSync, writeFileSync } from "node:fs";
import { withDatabase } from "./database.mjs";

if (process.send) {
  const file = process.argv[2];
  const keys = readFileSync(file, "utf8").trim().split("\n");
  const input = `BEGIN;
    CREATE TEMP TABLE batch (id uuid);
    COPY batch FROM STDIN;
${keys.join("\n")}
\\.
    SELECT agentdb.record_event(id, (SELECT id FROM agentdb.agents WHERE short_no=1),
      'spike', 'working', '{}', now()) FROM batch;
    COMMIT;`;
  execFileSync("psql", ["-X", process.env.DATABASE_URL, "-q", "-v", "ON_ERROR_STOP=1"], { input });
  if (process.argv[3] === "pause") {
    process.send("committed");
    process.on("message", () => {});
  } else {
    unlinkSync(file);
  }
} else {
  await withDatabase(async ({ home, name, env, docker, sql, ready }) => {
    sql("BEGIN;\n" + readFileSync("../db/migrations/00001_init.up.sql", "utf8") + "\nCOMMIT;");
    sql(readFileSync("../db/tests/seed.sql", "utf8"));
    const spool = home + "/batch";
    const keys = Array.from({ length: 1000 }, () => randomUUID());
    docker("stop", name);
    assert.throws(() => sql("SELECT 1"));
    writeFileSync(spool, keys.join("\n") + "\n", { flush: true, mode: 0o600 });
    docker("start", name);
    await ready();

    const loader = fork(import.meta.filename, [spool, "pause"], { env, timeout: 30000 });
    const exited = once(loader, "exit");
    const [state] = await Promise.race([once(loader, "message"), exited]);
    assert.equal(state, "committed");
    loader.kill("SIGKILL");
    assert.equal((await exited)[1], "SIGKILL");
    assert.ok(existsSync(spool));
    const replay = fork(import.meta.filename, [spool, "replay"], { env, timeout: 30000 });
    assert.equal((await once(replay, "exit"))[0], 0);
    assert.ok(!existsSync(spool));
    const rows = sql("SELECT event_key FROM agentdb.events").split("\n");
    assert.deepEqual(rows.sort(), keys.sort());
    console.log("T8 PostgreSQL outage, SIGKILL after commit, replay: 1000 exact keys, no loss or duplicates");
  });
}
