import assert from "node:assert/strict";
import test from "node:test";
import { createServer } from "vite";

test("comparison shows instructions, unavailable models, errors and results", async () => {
  const server = await createServer({ server: { middlewareMode: true, hmr: false }, optimizeDeps: { noDiscovery: true } });
  try {
    const { render } = await server.ssrLoadModule("svelte/server");
    const { app } = await server.ssrLoadModule("/src/lib/store.svelte.ts");
    const { default: Compare } = await server.ssrLoadModule("/src/pages/Compare.svelte");
    const view = () => render(Compare).body;
    app.info = { channels: ["doubao", "wetypeoffline", "all"] };
    app.s = { channel: "doubao" };
    assert.match(view(), /点击麦克风/);
    assert.match(view(), /离线模型未下载/);
    app.compareError = "麦克风打开失败";
    assert.match(view(), /麦克风打开失败/);
    app.compareError = "";
    app.compare = { recording: true, rows: [{ channel: "doubao", state: "listen", text: "测试中" }] };
    assert.match(view(), /测试中/);
    app.compare = { recording: false, rows: [{ channel: "doubao", state: "final", text: "测试完成", ms: 320 }] };
    assert.match(view(), /测试完成/);
    assert.match(view(), /0\.32s/);
  } finally {
    await server.close();
  }
});
