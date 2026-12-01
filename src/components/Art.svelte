<script lang="ts">
  import { Music } from '@lucide/svelte';
  import { img } from '../lib/api';

  let { src, size = 48, round = false, radius = 8, alt = '' }: { src?: string | null; size?: number | string; round?: boolean; radius?: number; alt?: string } = $props();
  let failed = $state(false);
  let loaded = $state(false);
  // Reused instances (shelves keyed by index) get a new src: start fresh so an old error does not stick.
  let lastSrc = src;
  $effect.pre(() => { if (src !== lastSrc) { lastSrc = src; failed = false; loaded = false; } });
  const dim = $derived(typeof size === 'number' ? `${size}px` : size);
</script>

<div class="art" style:width={dim} style:height={dim} style:border-radius={round ? '50%' : `${radius}px`}>
  {#if src && !failed}
    <img src={img(src)} {alt} loading="lazy" decoding="async" draggable="false" class:loaded onload={() => (loaded = true)} onerror={() => (failed = true)} />
  {/if}
  {#if !src || failed || !loaded}
    <div class="ph"><Music size={typeof size === 'number' ? Math.max(14, size / 3) : 32} /></div>
  {/if}
</div>

<style>
  .art { position: relative; overflow: hidden; flex: none; background: var(--surface-2); }
  img { width: 100%; height: 100%; object-fit: cover; opacity: 0; transition: opacity 0.25s var(--ease); }
  img.loaded { opacity: 1; }
  .ph { position: absolute; inset: 0; display: grid; place-items: center; color: var(--subtle); }
</style>
