// T4: prove persistence and exercise the actual database tests.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { withDatabase } from "./database.mjs";

await withDatabase(async ({ home, env, name, sql, ready, docker }) => {
  const data = sql("SHOW data_directory");
  assert.ok(data.startsWith("/var/lib/postgresql/"));
  assert.ok(existsSync(data.replace("/var/lib/postgresql", home + "/postgres") + "/PG_VERSION"));
  console.log("T4", sql("SHOW server_version"), "bind mount verified, 30 connections");
  sql("CREATE TABLE marker AS SELECT 42 AS n");
  const started = sql("SELECT pg_postmaster_start_time()");
  if (process.argv.includes("--restart-rancher")) {
    console.log("Restarting Rancher Desktop");
    execFileSync("rdctl", ["shutdown", "--wait"], { timeout: 120000 });
    execFileSync("rdctl", ["start"], { timeout: 180000 });
  } else {
    console.log("Restarting test container only");
    docker("restart", name);
  }
  await ready();
  assert.notEqual(started, sql("SELECT pg_postmaster_start_time()"));
  assert.equal(sql("SELECT n FROM marker"), "42");
  console.log("Restart verified, marker survived");
  execFileSync("bash", ["../db/tests/run.sh"], { env, stdio: "inherit", timeout: 240000 });
});
