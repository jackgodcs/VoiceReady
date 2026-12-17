<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow, PhysicalPosition, PhysicalSize } from "@tauri-apps/api/window";
  import { emitTo } from "@tauri-apps/api/event";
  import { on } from "./lib/api";
  import { captionBackground, preferences, labels, type Line } from "./lib/studio";

  let options = $state(preferences);
  let rows = $state<Line[]>([]);
  let positioning = $state(false);
  onMount(() => {
    const window = getCurrentWindow();
    void (async () => {
      await on<{ rows: Line[]; options: typeof preferences; positioning: boolean }>("caption-data", data => {
        options = data.options;
        rows = data.rows;
        positioning = data.positioning;
      });
      await emitTo("studio", "caption-ready");
      const saved = JSON.parse(localStorage.getItem("caption-bounds") || "{}");
      if (saved.width) await window.setSize(new PhysicalSize(saved.width, saved.height));
      if (saved.x != null) await window.setPosition(new PhysicalPosition(saved.x, saved.y));
      await window.onMoved(({payload}) => {
        Object.assign(saved,{ x: payload.x, y: payload.y });
        localStorage.setItem("caption-bounds",JSON.stringify(saved));
      });
      await window.onResized(({payload}) => {
        Object.assign(saved,{ width: payload.width, height: payload.height });
        localStorage.setItem("caption-bounds",JSON.stringify(saved));
      });
    })();
  });
</script>

{#if positioning || rows.length}
<section class:positioning style:font-size="{options.font}px" style:background={captionBackground(options)} style:color={options.foreground}>
  <button class="drag" aria-label="拖动字幕窗口" title="按住鼠标左键拖动字幕" onmousedown={event => {
    if (event.button === 0) void getCurrentWindow().startDragging();
  }}></button>
  <div style:max-height="{options.lines * 1.45}em">
    {#each rows as row}
      <p>{#if options.speakers}<small class:mic={row.speaker === "mic"}>{labels[row.speaker]}</small>{/if}{row.text}</p>
    {:else}<p>拖动字幕到合适的位置</p>{/each}
  </div>
  {#if positioning}
    <button class="done" onclick={() => emitTo("studio", "caption-positioned")}>完成调整</button>
  {:else}
    <button class="close" aria-label="隐藏字幕" onclick={() => emitTo("studio","studio-action","captions")}>×</button>
  {/if}
</section>
{/if}

<style>
  section { height: 100vh; border-radius: 14px; padding: 10px 28px; color: white; display: grid; align-items: center; cursor: move; }
  div { overflow: hidden; display: flex; flex-direction: column; justify-content: flex-end; pointer-events: none; }
  p { flex: none; line-height: 1.45; text-align: center; overflow-wrap: anywhere; text-shadow: 0 1px 4px #000; }
  small { font-size: .62em; color: #90d8ff; margin-right: .7em; }
  small.mic { color: #7ce9bb; }
  button { position: absolute; background: none; border: none; cursor: pointer; }
  .drag { inset: 0; width: 100%; height: 100%; cursor: grab; }
  .drag:active { cursor: grabbing; }
  .positioning { box-shadow: inset 0 0 0 2px #8b80ff; }
  .positioning .drag { background: rgba(100, 90, 220, .08); }
  .done { right: 10px; top: 8px; background: #5544cf; color: white; border-radius: 6px; padding: 5px 10px; font-size: 13px; }
  .close { right: 7px; top: 4px; opacity: 0; font-size: 20px; }
  section:hover .close { opacity: .8; }
</style>
