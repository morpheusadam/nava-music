<script lang="ts">
  import { onMount } from 'svelte';
  import { X, Trash2, Save, Settings2 } from '@lucide/svelte';
  import { app } from '../lib/state.svelte';
  import { FX_DEFS, FX_PRESETS, OUTPUT_PRESETS, fxOf, patchSound, setFx, applyFxPreset, applyOutputMode, saveFxPreset, deleteFxPreset, resetFx, type ParamDef } from '../lib/audiofx';

  let { embedded = false }: { embedded?: boolean } = $props();

  const snd = $derived(app.settings!.sound);
  let panel = $state<HTMLElement>();
  let newName = $state('');
  const activeCount = $derived(FX_DEFS.filter((d) => snd.fx?.[d.id]?.on).length);

  onMount(() => {
    if (embedded) return;
    // Click outside closes the popover (the FX button toggles it by itself).
    const away = (e: PointerEvent) => {
      const t = e.target as HTMLElement | null;
      if (panel && t && !panel.contains(t) && !t.closest('[data-fx-btn]')) app.fxOpen = false;
    };
    window.addEventListener('pointerdown', away, true);
    return () => window.removeEventListener('pointerdown', away, true);
  });

  function fmt(d: ParamDef, v: number) {
    if (d.opts) return d.opts[Math.round(v)] ?? String(v);
    const n = d.step >= 1 ? v.toFixed(0) : d.step >= 0.1 ? v.toFixed(1) : v.toFixed(2);
    return n + (d.unit ? ' ' + d.unit : '');
  }
  function savePreset() { if (newName.trim()) { saveFxPreset(newName); newName = ''; } }
</script>

<div class="fx" class:pop={!embedded} bind:this={panel} role={embedded ? undefined : 'dialog'} aria-label="Sound effects">
  <header class="top">
    <label class="master">
      <input type="checkbox" class="switch" checked={snd.fxOn} onchange={(e) => patchSound({ fxOn: (e.target as HTMLInputElement).checked })} aria-label="Effects on or off" />
      <b>{snd.fxOn ? 'FX on' : 'FX off'}</b>
      {#if activeCount}<span class="muted small">{activeCount} active</span>{/if}
    </label>
    <span class="grow"></span>
    {#if !embedded}
      <button class="icon-btn sm" aria-label="All sound settings" title="All sound settings" onclick={() => { app.fxOpen = false; app.go({ name: 'settings', section: 'sound' }); }}><Settings2 size={16} /></button>
      <button class="icon-btn sm" aria-label="Close" onclick={() => (app.fxOpen = false)}><X size={16} /></button>
    {/if}
  </header>

  <div class="body" class:dim={!snd.fxOn}>
    <div class="lbl">Presets</div>
    <div class="chips">
      {#each Object.keys(FX_PRESETS) as n (n)}
        <button class="chip" class:on={snd.fxPreset === n} onclick={() => applyFxPreset(n)}>{n}</button>
      {/each}
      {#each snd.presets as p (p.name)}
        <span class="chip own" class:on={snd.fxPreset === p.name}>
          <button class="chip-in" onclick={() => applyFxPreset(p.name)}>{p.name}</button>
          <button class="chip-x" aria-label="Delete preset {p.name}" title="Delete preset" onclick={() => deleteFxPreset(p.name)}><Trash2 size={12} /></button>
        </span>
      {/each}
    </div>
    <div class="lbl">Output</div>
    <div class="chips">
      {#each Object.keys(OUTPUT_PRESETS) as n (n)}
        <button class="chip" onclick={() => applyOutputMode(n)} title={n === 'Headphones' ? 'Crossfeed on, widener off' : 'Crossfeed off, light widener'}>{n}</button>
      {/each}
      <button class="chip" onclick={() => resetFx()} title="Turn every effect off">Reset all</button>
    </div>
    <div class="save">
      <input class="input" placeholder="Save current effects as preset..." bind:value={newName} maxlength="40" onkeydown={(e) => { e.stopPropagation(); if (e.key === 'Enter') savePreset(); }} />
      <button class="btn sm" onclick={savePreset} disabled={!newName.trim()}><Save size={14} /> Save</button>
    </div>

    <div class="lbl">Effects</div>
    <ul class="list">
      {#each FX_DEFS as d (d.id)}
        {@const f = fxOf(snd, d.id)}
        <li class="fxrow" class:on={f.on}>
          <label class="head">
            <input type="checkbox" class="switch" checked={!!f.on} onchange={(e) => setFx(d.id, { on: (e.target as HTMLInputElement).checked })} />
            <span class="nm"><b>{d.name}</b><small>{d.hint}</small></span>
          </label>
          {#if f.on && d.params.length}
            <div class="params">
              {#each d.params as p (p.key)}
                {@const v = Number(f[p.key] ?? p.def)}
                {#if p.opts}
                  <div class="opt">
                    <span class="pl">{p.label}</span>
                    {#each p.opts as o, k (o)}<button class="chip sm" class:on={Math.round(v) === k} onclick={() => setFx(d.id, { [p.key]: k })}>{o}</button>{/each}
                  </div>
                {:else}
                  <label class="sl">
                    <span class="pl">{p.label}</span>
                    <input type="range" min={p.min} max={p.max} step={p.step} value={v} oninput={(e) => setFx(d.id, { [p.key]: Number((e.target as HTMLInputElement).value) })} />
                    <span class="pv">{fmt(p, v)}</span>
                  </label>
                {/if}
              {/each}
            </div>
          {/if}
        </li>
      {/each}
    </ul>
    <p class="note muted small">Speed and pitch effects change the playback rate. Effects apply instantly, without restarting the song.</p>
  </div>
</div>

<style>
  .fx { display: flex; flex-direction: column; min-height: 0; }
  .fx.pop {
    position: fixed; z-index: 70; right: 12px; bottom: calc(var(--playerbar) + 10px); width: 380px; max-height: min(74vh, 640px);
    background: var(--surface); border: 1px solid var(--border-strong); border-radius: 16px; box-shadow: 0 18px 48px rgba(0, 0, 0, 0.55);
    animation: fade-in 0.15s var(--ease);
  }
  .top { display: flex; align-items: center; gap: 8px; padding: 12px 14px; }
  .fx.pop .top { border-bottom: 1px solid var(--border); }
  .master { display: inline-flex; align-items: center; gap: 10px; cursor: pointer; }
  .grow { flex: 1; }
  .body { padding: 6px 14px 14px; overflow-y: auto; display: grid; gap: 8px; align-content: start; transition: opacity 0.15s; }
  .fx:not(.pop) .body { padding: 6px 0 0; }
  .body.dim .list, .body.dim .chips { opacity: 0.55; }
  .lbl { font-size: 11px; text-transform: uppercase; letter-spacing: 0.06em; color: var(--subtle); margin-top: 6px; }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip { padding: 5px 12px; font-size: 12.5px; }
  .chip.own { display: inline-flex; align-items: center; padding: 0; }
  .chip-in { padding: 5px 4px 5px 12px; color: inherit; font: inherit; }
  .chip-x { padding: 5px 8px 5px 4px; color: var(--subtle); display: grid; place-items: center; }
  .chip-x:hover { color: var(--text); }
  .save { display: flex; gap: 8px; align-items: center; }
  .save .input { flex: 1; min-width: 0; }
  .list { list-style: none; margin: 0; padding: 0; display: grid; gap: 4px; }
  .fxrow { border: 1px solid transparent; border-radius: 12px; padding: 6px 8px; }
  .fxrow.on { background: var(--accent-soft); border-color: var(--border); }
  .head { display: flex; align-items: center; gap: 10px; cursor: pointer; }
  .nm { display: grid; min-width: 0; }
  .nm b { font-size: 13px; font-weight: 600; }
  .nm small { font-size: 11.5px; color: var(--subtle); }
  .params { display: grid; gap: 4px; padding: 6px 2px 4px 46px; }
  .sl { display: grid; grid-template-columns: 74px 1fr 64px; align-items: center; gap: 8px; }
  .sl input { width: 100%; accent-color: var(--accent); margin: 0; }
  .opt { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .pl { font-size: 12px; color: var(--muted); }
  .pv { font-size: 11.5px; color: var(--text); text-align: right; font-variant-numeric: tabular-nums; }
  .note { margin: 4px 0 0; }
  .chip.sm { padding: 3px 10px; font-size: 12px; }
</style>
