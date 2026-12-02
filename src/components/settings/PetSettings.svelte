<script lang="ts">
  import { app } from '../../lib/state.svelte';
  import type { PetSettings } from '../../lib/api';
  import { PET_KINDS, petMood } from '../Pet.svelte';
  import { frame } from '../../lib/petsprites';
  import { MOOD_EMOJI } from '../../lib/mood';
  import sheet from '../../assets/pets/oneko.gif';

  const p = $derived(app.settings!.pet);
  function set(patch: Partial<PetSettings>) { app.saveSettings({ pet: { ...$state.snapshot(p), ...patch } as PetSettings }); }
</script>

<label class="row-toggle">
  <span><b>Show the pet</b><small>A little pixel friend walks on top of the player bar, follows your mouse there and naps when the music stops. Click it to pet it.</small></span>
  <input type="checkbox" class="switch" checked={p.enabled} onchange={(e) => set({ enabled: (e.target as HTMLInputElement).checked })} />
</label>
<label class="row-toggle">
  <span><b>Smart mode</b><small>The pet is not always there: it drops by when a song starts, when you like a song or when you come back after a break, stays a minute or two, then leaves for 3-15 minutes (longer while you are typing a lot).</small></span>
  <input type="checkbox" class="switch" checked={!!p.smart} onchange={(e) => set({ smart: (e.target as HTMLInputElement).checked })} />
</label>
<div class="block">
  <b>Pet</b>
  <div class="kinds">
    {#each PET_KINDS as k (k.id)}
      <button class="kind" class:on={p.kind === k.id} onclick={() => set({ kind: k.id })} aria-pressed={p.kind === k.id}>
        {#if k.neko}<span class="spr neko" style:background-image="url('{sheet}')" style:filter={k.filter}></span>
        {:else}<span class="spr" style:background-image="url('{frame(k.id, { eyes: 'happy', feet: 'both' })}')"></span>{/if}
        {k.name}
      </button>
    {/each}
  </div>
</div>
<div class="block">
  <b>Size</b>
  <div class="seg">
    {#each [[1, 'Small'], [1.5, 'Medium'], [2, 'Large']] as [v, l] (v)}<button class:on={p.size === v} onclick={() => set({ size: v as number })}>{l}</button>{/each}
  </div>
</div>
<label class="row-toggle">
  <span><b>React to the music's mood</b><small>Happy songs make it dance to the beat, sad ones bring a rain cloud, calm music makes it sleepy, love songs float hearts. It listens to the sound, the song title and the lyrics (all on your PC).</small></span>
  <input type="checkbox" class="switch" checked={p.moodReactive !== false} onchange={(e) => set({ moodReactive: (e.target as HTMLInputElement).checked })} />
</label>
<label class="row-toggle">
  <span><b>Chase the mouse</b><small>Runs after the pointer when it is near the player bar.</small></span>
  <input type="checkbox" class="switch" checked={p.chaseMouse} onchange={(e) => set({ chaseMouse: (e.target as HTMLInputElement).checked })} />
</label>
<label class="row-toggle">
  <span><b>Show the detected mood</b><small>A debug line below with what the pet thinks the music feels like.</small></span>
  <input type="checkbox" class="switch" checked={!!p.debug} onchange={(e) => set({ debug: (e.target as HTMLInputElement).checked })} />
</label>
{#if p.debug}
  <p class="debug">Mood: <b>{MOOD_EMOJI[petMood.mood as keyof typeof MOOD_EMOJI] ?? ''} {petMood.mood}</b>{petMood.bpm ? ` · ~${petMood.bpm} bpm` : ''}{petMood.why ? ` · ${petMood.why}` : ''}{app.settings?.performance?.lowResource ? ' · Low resource mode: static pet' : ''}</p>
{/if}
<small class="subtle">Shiba, Kitsune, Tanuki, Red panda, Bunny, Penguin, Hamster, Mochi slime and Chibi dragon are original Nava pixel art (CC0). Neko cat: oneko.js by adryd (MIT). Credits in third_party/pets/CREDITS.md.</small>

<style>
  .kinds { display: flex; gap: 8px; flex-wrap: wrap; margin-top: 6px; }
  .kind { display: inline-flex; align-items: center; gap: 8px; padding: 6px 12px 6px 6px; border-radius: 12px; background: var(--surface-2); border: 1px solid var(--border); font-size: 13px; color: var(--muted); }
  .kind.on { border-color: var(--accent); color: var(--text); background: var(--accent-soft); }
  .spr { width: 40px; height: 32px; image-rendering: pixelated; background-size: 100% 100%; background-repeat: no-repeat; }
  .spr.neko { width: 32px; background-size: auto; background-position: -96px -96px; }
  .seg { display: flex; gap: 8px; flex-wrap: wrap; margin-top: 6px; }
  .seg button { padding: 7px 14px; border-radius: 999px; font-size: 13px; background: var(--surface-2); border: 1px solid var(--border); color: var(--muted); }
  .seg button.on { border-color: var(--accent); color: var(--text); background: var(--accent-soft); }
  .debug { font-size: 12.5px; color: var(--muted); background: var(--surface-2); border-radius: 10px; padding: 8px 12px; margin: 4px 0 8px; font-family: ui-monospace, Consolas, monospace; }
</style>
