import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import { App } from "./App";

test("disconnected board shows both sources without claiming live data", () => {
  const html = renderToStaticMarkup(<App />);
  expect(html).toContain("Claude Code");
  expect(html).toContain("Codex");
  expect(html).toContain("Disconnected");
  expect(html).not.toMatch(/Allow once|Approve|Live sessions/);
});
