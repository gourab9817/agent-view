// T10: local mock receiver for the proposed two-line message protocol.
import assert from "node:assert/strict";
import { once } from "node:events";
import { mkdtempSync, rmSync } from "node:fs";
import { createConnection, createServer } from "node:net";
import { join } from "node:path";
import test from "node:test";

test("T10 simulated sessions may retry, never approve, and respect open questions", async t => {
  const dir = mkdtempSync("/tmp/acb-channel-");
  const socket = join(dir, "mock.sock");
  const received = [];
  const server = createServer(client => {
    let data = "";
    client.setEncoding("utf8");
    client.on("data", chunk => { data += chunk; });
    client.on("end", () => {
      const [auth, prompt] = data.trim().split("\n").map(line => JSON.parse(line));
      if (auth.type === "auth" && auth.token === "fixture") received.push(prompt);
    });
  });
  t.after(() => { server.close(); rmSync(dir, { recursive: true }); });
  server.listen(socket);
  await once(server, "listening");
  async function retry(id, question, token) {
    if (question) return;
    const client = createConnection(socket);
    const closed = once(client, "close");
    client.end([
      JSON.stringify({ type: "auth", token }),
      JSON.stringify({ type: "user", message: { role: "user", content: `Draft ${id} may be tried again.` } })
    ].join("\n") + "\n");
    await closed;
  }
  await retry("D0", true, "fixture");
  await retry("D0", false, "invalid");
  assert.equal(received.length, 0);
  for (const id of ["D1", "D2", "D3"]) await retry(id, false, "fixture");
  assert.deepEqual(received, ["D1", "D2", "D3"].map(id => ({
    type: "user", message: { role: "user", content: `Draft ${id} may be tried again.` }
  })));
});
