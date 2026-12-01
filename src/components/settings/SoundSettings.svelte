<script lang="ts">
  import { app } from '../../lib/state.svelte';
  import { EQ_FREQS, EQ_LABELS, EQ_PRESETS, patchSound, setEqBand, setEqPreset } from '../../lib/audiofx';
  import FxPanel from '../FxPanel.svelte';

  const s = $derived(app.settings!.sound);
  let tab = $state<'extra' | 'fx'>('extra');
  const num = (e: Event) => Number((e.target as HTMLInputElement).value);
</script>

<div class="seg tabs" role="tablist">
  <button role="tab" aria-selected={tab === 'extra'} class:on={tab === 'extra'} onclick={() => (tab = 'extra')}>Extra Sound</button>
  <button role="tab" aria-selected={tab === 'fx'} class:on={tab === 'fx'} onclick={() => (tab = 'fx')}>Effects</button>
</div>

{#if tab === 'extra'}
  <label class="row-toggle">
    <span><b>Extra Sound</b><small>Master switch. When off, the audio goes straight to the speakers with none of the processing below (zero extra CPU).</small></span>
    <input type="checkbox" class="switch" checked={s.extra} onchange={(e) => patchSound({ extra: (e.target as HTMLInputElement).checked })} />
  </label>

  <div class="group" class:dim={!s.extra}>
    <div class="block">
      <b>Volume boost <span class="val">{Math.round(s.boost * 100)}%</span></b>
      <small>Lets the volume slider go up to 300 %. A compressor and a limiter keep it clean. Also: Ctrl+Up / Ctrl+Down.</small>
      <input type="range" min="1" max="3" step="0.05" value={s.boost} oninput={(e) => patchSound({ boost: num(e) })} />
    </div>
    <label class="row-toggle">
      <span><b>Loudness normalization</b><small>Measures each song for its first seconds and evens out quiet and loud tracks. The result is remembered per song.</small></span>
      <input type="checkbox" class="switch" checked={s.normalize} onchange={(e) => patchSound({ normalize: (e.target as HTMLInputElement).checked })} />
    </label>
    <label class="row-toggle">
      <span><b>Night mode</b><small>Heavy compression: quiet parts come up, loud parts stay down. Good for late listening.</small></span>
      <input type="checkbox" class="switch" checked={s.night} onchange={(e) => patchSound({ night: (e.target as HTMLInputElement).checked })} />
    </label>

    <div class="sliders">
      <label class="sl"><span>Bass boost</span><input type="range" min="0" max="12" step="0.5" value={s.bass} oninput={(e) => patchSound({ bass: num(e) })} /><em>{s.bass.toFixed(1)} dB</em></label>
      <label class="sl"><span>Clarity</span><input type="range" min="0" max="10" step="0.5" value={s.clarity} oninput={(e) => patchSound({ clarity: num(e) })} /><em>{s.clarity.toFixed(1)} dB</em></label>
      <label class="sl"><span>Stereo width</span><input type="range" min="0" max="2" step="0.05" value={s.width} oninput={(e) => patchSound({ width: num(e) })} /><em>{s.width === 1 ? 'Normal' : s.width === 0 ? 'Mono' : Math.round(s.width * 100) + '%'}</em></label>
    </div>

    <div class="block">
      <b>Equalizer (10 bands)</b>
      <div class="presets">
        {#each Object.keys(EQ_PRESETS) as n (n)}
          <button class="pill" class:on={s.eqPreset === n} onclick={() => setEqPreset(n)}>{n}</button>
        {/each}
        {#if s.eqPreset === 'Custom'}<button class="pill on" disabled>Custom</button>{/if}
      </div>
      <div class="eq">
        {#each EQ_FREQS as f, i (f)}
          <div class="band">
            <span class="db">{s.eq[i] > 0 ? '+' : ''}{s.eq[i].toFixed(0)}</span>
            <div class="vs"><input type="range" min="-12" max="12" step="0.5" value={s.eq[i]} oninput={(e) => setEqBand(i, num(e))} aria-label="{EQ_LABELS[i]} Hz" /></div>
            <span class="hz">{EQ_LABELS[i]}</span>
          </div>
        {/each}
      </div>
    </div>
  </div>
{:else}
  <p class="muted small intro">Live effects on the same audio chain. Quick access: the sparkle button on the player bar, or the E key.</p>
  <FxPanel embedded />
{/if}

<label class="row-toggle">
  <span><b>Remember per track</b><small>Saves the EQ and effect settings for each song and brings them back when it plays again.</small></span>
  <input type="checkbox" class="switch" checked={s.perTrack} onchange={(e) => patchSound({ perTrack: (e.target as HTMLInputElement).checked })} />
</label>

<style>
  .seg { display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 8px; }
  .seg button { padding: 7px 16px; border-radius: 999px; font-size: 13px; background: var(--surface-2); border: 1px solid var(--border); color: var(--muted); }
  .seg button.on { border-color: var(--accent); color: var(--text); background: var(--accent-soft); }
  .group { display: grid; gap: 4px; transition: opacity 0.15s; }
  .group.dim { opacity: 0.5; }
  .val { color: var(--accent); margin-left: 8px; font-variant-numeric: tabular-nums; }
  .block input[type='range'], .sl input { accent-color: var(--accent); width: 100%; margin: 6px 0 0; }
  .sliders { display: grid; gap: 10px; padding: 8px 0; }
  .sl { display: grid; grid-template-columns: 110px 1fr 70px; align-items: center; gap: 12px; font-size: 13.5px; }
  .sl input { margin: 0; }
  .sl em { font-style: normal; color: var(--muted); text-align: right; font-variant-numeric: tabular-nums; font-size: 12.5px; }
  .presets { display: flex; flex-wrap: wrap; gap: 8px; margin: 6px 0 4px; }
  .pill { padding: 6px 14px; border-radius: 999px; font-size: 13px; background: var(--surface-2); border: 1px solid var(--border); color: var(--muted); }
  .pill.on { border-color: var(--accent); color: var(--text); background: var(--accent-soft); }
  .eq { display: grid; grid-template-columns: repeat(10, minmax(0, 1fr)); gap: 4px; margin-top: 10px; max-width: 640px; }
  .band { display: grid; justify-items: center; gap: 6px; }
  .vs { position: relative; width: 28px; height: 130px; }
  .vs input { position: absolute; left: 50%; top: 50%; width: 120px; margin: 0; transform: translate(-50%, -50%) rotate(-90deg); accent-color: var(--accent); }
  .db { font-size: 11px; color: var(--muted); font-variant-numeric: tabular-nums; height: 14px; }
  .hz { font-size: 11px; color: var(--subtle); }
  .intro { margin: 4px 0 8px; }
</style>
