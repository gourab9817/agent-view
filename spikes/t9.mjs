// T9: idle preview using a fresh browser profile and one local tab.
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { createServer } from "node:http";
import { once } from "node:events";
import { setTimeout as wait } from "node:timers/promises";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { withDatabase } from "./database.mjs";

const { chromium } = createRequire(new URL("../web/package.json", import.meta.url))("@playwright/test");

function output(cmd, args) {
  return execFileSync(cmd, args, { encoding: "utf8", timeout: 15000 }).trim();
}
function rss(pids) {
  return output("ps", ["-o", "rss=", "-p", pids.join(",")]).split(/\s+/).reduce((n, k) => n + Number(k), 0) / 1024;
}

await withDatabase(async ({ docker, name }) => {
  const dist = "../web/dist";
  const assets = new Map([["/", ["text/html", readFileSync(dist + "/index.html")]]]);
  for (const file of readdirSync(dist + "/assets")) {
    assets.set("/assets/" + file, [file.endsWith(".css") ? "text/css" : "text/javascript", readFileSync(dist + "/assets/" + file)]);
  }
  const server = createServer((req, res) => {
    const item = assets.get(req.url);
    if (!item) return res.writeHead(404).end();
    res.writeHead(200, { "Content-Type": item[0] }).end(item[1]);
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const url = "http://127.0.0.1:" + server.address().port;
  let browser;
  try {
    browser = await chromium.launch({ channel: "chrome", headless: true, args: ["--disable-background-networking", "--disable-sync"] });
    const page = await browser.newPage();
    await page.route("**/*", route => new URL(route.request().url()).origin === url ? route.continue() : route.abort());
    await page.goto(url);
    await page.getByRole("heading", { name: "Agents", exact: true }).waitFor({ timeout: 5000 });
    assert.equal(await page.getByText("Awaiting connection").count(), 2);
    await page.setViewportSize({ width: 375, height: 812 });
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.screenshot({ path: "out/preview.png" });
    await wait(1500);
    const cdp = await browser.newBrowserCDPSession();
    const { processInfo } = await cdp.send("SystemInfo.getProcessInfo");
    const chrome = rss(processInfo.map(p => p.id));
    const service = rss([process.pid]);
    const rancher = rss(output("pgrep", ["-x", "Rancher Desktop"]).split(/\s+/));
    const mem = output("rdctl", ["shell", "cat", "/proc/meminfo"]);
    const guest = (Number(mem.match(/MemTotal:\s+(\d+)/)[1]) - Number(mem.match(/MemAvailable:\s+(\d+)/)[1])) / 1024;
    const db = docker("stats", "--no-stream", "--format", "{{.MemUsage}}", name);
    console.log("T9 MiB, one idle sample", { service, chrome, rancher, guest, db, approximateTotal: service + chrome + rancher + guest });
  } finally {
    await browser?.close();
    server.close();
  }
});
