<script lang="ts">
  import { CH, type Channel } from "./api";
  import Logo from "./Logo.svelte";
  let { ch, size = "" }: { ch: Channel; size?: string } = $props();
</script>

{#if ch === "all"}
  <span class="ic {size} all"><Logo /></span>
{:else}
  <span class="ic {size}" style="background-image:url({CH[ch].logo})"></span>
{/if}

<style>
  .all :global(img) { width: 100%; height: 100%; }
</style>
