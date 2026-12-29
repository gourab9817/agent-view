// Disposable Compose project. Never accept an existing DATABASE_URL or container.
import { execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { resolve } from "node:path";
import { setTimeout as wait } from "node:timers/promises";
import assert from "node:assert/strict";

export async function withDatabase(run) {
  process.chdir(import.meta.dirname);
  process.env.PATH = homedir() + "/.rd/bin:" + process.env.PATH;
  const name = "acb-spike-" + randomBytes(6).toString("hex");
  const options = { encoding: "utf8", timeout: 120_000 };
  const docker = (...args) => execFileSync("docker", ["--context", "rancher-desktop", ...args], options).trim();
  assert.equal(docker("context", "inspect", "rancher-desktop", "--format", "{{.Endpoints.docker.Host}}"), "unix://" + homedir() + "/.rd/docker.sock");
  mkdirSync("out", { recursive: true, mode: 0o700 });
  const home = mkdtempSync(resolve("out", "pg-"));
  const override = home + "/override.yaml";
  writeFileSync(override, `services:
  db:
    container_name: ${name}
    environment:
      POSTGRES_DB: acb_test
    ports: !override
      - "127.0.0.1::5432"
`);
  const password = randomBytes(24).toString("hex");
  const compose = (...args) => execFileSync("docker", [
    "--context", "rancher-desktop", "compose", "--env-file", "/dev/null",
    "-p", name, "-f", "../deploy/compose.yaml", "-f", override, ...args
  ], { ...options, env: { ...process.env, ACB_HOME: home, ACB_DB_PASSWORD: password } }).trim();
  try {
    compose("up", "--pull", "never", "-d", "--wait", "--wait-timeout", "60");
    const env = {
      PATH: process.env.PATH, HOME: homedir(), TMPDIR: home,
      PGPASSWORD: password, PGCONNECT_TIMEOUT: "2", PSQLRC: "/dev/null",
    };
    const sql = (query) => execFileSync("psql", ["-X", env.DATABASE_URL, "-v", "ON_ERROR_STOP=1", "-Atq"],
      { ...options, env, input: query, stdio: ["pipe", "pipe", "pipe"] }).trim();
    const ready = async () => {
      for (let i = 0; i < 90; i++) {
        try {
          // A Docker stop/start can assign a new ephemeral host port.
          const endpoint = compose("port", "db", "5432");
          assert.match(endpoint, /^127\.0\.0\.1:\d+$/);
          env.DATABASE_URL = "postgres://acb@" + endpoint + "/acb_test";
          if (sql("SELECT 1") === "1") return;
        } catch (error) {
          if (i === 89) throw error;
        }
        await wait(1000);
      }
      throw Error("Disposable PostgreSQL did not become ready");
    };
    await ready();
    assert.match(sql("SHOW server_version"), /^18\./);
    assert.equal(sql("SHOW max_connections"), "30");
    await run({ home, env, name, sql, ready, docker });
  } finally {
    compose("down", "--timeout", "15");
    rmSync(home, { recursive: true, force: true });
  }
}
