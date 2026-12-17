import assert from "node:assert/strict";
import test from "node:test";
import { createServer } from "vite";

test("caption timeout follows settings and only new text restarts it", async context => {
  const server = await createServer({ server: { middlewareMode: true, hmr: false }, optimizeDeps: { noDiscovery: true } });
  try {
    const { liveCaptions, preferences, captionBackground } = await server.ssrLoadModule("/src/lib/studio.ts");
    const options = { ...preferences };
    assert.equal(options.hideSeconds, 2);
    assert.equal(captionBackground({ ...options, opacity: 0 }), "#0c0d1700");
    assert.equal(captionBackground({ ...options, background: "#112233", opacity: 100 }), "#112233ff");
    context.mock.timers.enable({ apis: ["setTimeout"] });
    let shown = [];
    const captions = liveCaptions(options, rows => shown = rows);
    const line = { speaker: "mic", start: 0, text: "你好" };
    captions.push(line);
    context.mock.timers.tick(1999);
    captions.push({ ...line, text: "" });
    captions.push({ ...line, id: 1 });
    assert.equal(shown.length, 1);
    context.mock.timers.tick(1);
    assert.equal(shown.length, 0);
    options.hideSeconds = 3.5;
    captions.push({ ...line, start: 5000 });
    context.mock.timers.tick(3000);
    captions.push({ ...line, start: 5000, text: "你好世界" });
    context.mock.timers.tick(3499);
    assert.deepEqual(shown.map(row => row.text), ["你好世界"]);
    context.mock.timers.tick(1);
    assert.equal(shown.length, 0);
  } finally {
    context.mock.timers.reset();
    await server.close();
  }
});

test("speech from two sources stays ordered when final events arrive late", async () => {
  const server = await createServer({ server: { middlewareMode: true, hmr: false }, optimizeDeps: { noDiscovery: true } });
  try {
    const { timeline, updateDraft, clock } = await server.ssrLoadModule("/src/lib/studio.ts");
    const first = { speaker: "mic", start: 100, text: "你好" };
    const second = { speaker: "system", start: 200, text: "回答" };
    const third = { speaker: "mic", start: 1400, text: "继续" };
    let drafts = updateDraft([first, second], { ...first, text: "你好世界" });
    assert.equal(drafts.length, 2);
    drafts = updateDraft(drafts, third);
    drafts = updateDraft(drafts, { ...first, text: "" });
    assert.deepEqual(timeline([first], drafts).map(line => line.text), ["你好", "回答", "继续"]);
    assert.equal(clock(360005000), "100:00:05");
  } finally {
    await server.close();
  }
});
