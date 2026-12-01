<script lang="ts">
  import { Shuffle, Play, Pause, RefreshCw, HardDriveDownload, Heart, Star, History, Server } from '@lucide/svelte';
  import type { MixSources } from '../lib/api';
  import { app, player } from '../lib/state.svelte';
  import TrackList from '../components/TrackList.svelte';

  const SOURCES = [
    { key: 'downloads', label: 'Downloads', icon: HardDriveDownload, hint: 'Songs saved to your download folder (play offline)' },
    { key: 'liked', label: 'Liked', icon: Heart, hint: 'Your likes, plus YouTube Music likes when signed in' },
    { key: 'favorites', label: 'Favourites', icon: Star, hint: 'Songs you starred in Nava' },
    { key: 'history', label: 'Last listened', icon: History, hint: 'Songs you played to the end' },
    { key: 'server', label: 'Server', icon: Server, hint: 'Random songs from your Navidrome / Subsonic server (skipped when it is offline)' },
  ] as const;

  const mix = $derived<MixSources>(app.settings?.mix ?? { downloads: true, liked: true, favorites: true, history: true, server: true });
  const hasServer = $derived((app.settings?.servers?.length ?? 0) > 0);
  const onCount = $derived(SOURCES.filter((s) => mix[s.key] && (s.key !== 'server' || hasServer)).length);
  const active = $derived(player.source === 'mix' && player.index >= 0);
  const upNext = $derived(active ? player.queue.slice(player.index + 1, player.index + 51) : []);

  function toggle(k: keyof MixSources) { app.saveSettings({ mix: { ...$state.snapshot(mix), [k]: !mix[k] } }); }
  function main() {
    if (active) { if (player.playing) player.audio?.pause(); else player.audio?.play(); return; }
    player.playMix();
  }
</script>

<div class="page">
  <section class="hero">
    <div class="glow" aria-hidden="true"></div>
    <div class="hero-in">
      <div class="badge"><Shuffle size={30} /></div>
      <div class="txt">
        <span class="eyebrow">Your music, shuffled together</span>
        <h1>MIX</h1>
        <p>Downloads, likes, favourites, recent plays and your server in one endless queue. Songs you love come up a little more often, and the same artist never plays twice in a row.</p>
        <div class="actions">
          <button class="play-pill" onclick={main} disabled={player.mixBuilding || !onCount}>
            {#if active && player.playing}<Pause size={18} fill="currentColor" /> PAUSE{:else}<Play size={18} fill="currentColor" /> {player.mixBuilding ? 'MIXING...' : active ? 'RESUME' : 'PLAY MIX'}{/if}
          </button>
          <button class="round" title="Reshuffle: build a new MIX" aria-label="Reshuffle" onclick={() => player.playMix()} disabled={player.mixBuilding || !onCount}><RefreshCw size={18} class={player.mixBuilding ? 'spin' : ''} /></button>
          <span class="subtle small">{onCount} of {SOURCES.length} sources on</span>
        </div>
      </div>
    </div>
  </section>

  <h2 class="sec">Sources</h2>
  <div class="sources">
    {#each SOURCES as s (s.key)}
      {@const Icon = s.icon}
      {@const off = s.key === 'server' && !hasServer}
      <label class="src" class:on={mix[s.key] && !off} class:dim={off}>
        <span class="ic"><Icon size={18} /></span>
        <span class="lbl"><b>{s.label}</b><small>{off ? 'Add a server in Settings > Servers' : s.hint}</small></span>
        <input type="checkbox" class="switch" checked={mix[s.key]} disabled={off} onchange={() => toggle(s.key)} />
      </label>
    {/each}
  </div>

  {#if active}
    <h2 class="sec">Up next in your MIX <span class="subtle small">{player.queue.length - player.index - 1} songs</span></h2>
    <TrackList tracks={upNext} contextQueue={false} />
  {/if}
</div>

<style>
  .hero { position: relative; overflow: hidden; border-radius: 22px; padding: 34px 32px; background: linear-gradient(135deg, var(--surface-2), var(--surface)); border: 1px solid var(--border); margin-bottom: 26px; }
  .glow { position: absolute; inset: -40% -10% auto auto; width: 520px; height: 520px; border-radius: 50%; background: radial-gradient(circle, var(--accent-soft), transparent 65%); pointer-events: none; }
  .hero-in { position: relative; display: flex; gap: 26px; align-items: center; }
  .badge { width: 132px; height: 132px; flex: none; border-radius: 28px; display: grid; place-items: center; color: var(--on-accent); background: conic-gradient(from 210deg, var(--accent), #8b5cf6, #2de2c6, var(--accent)); box-shadow: 0 18px 40px var(--accent-soft); }
  .badge :global(svg) { width: 54px; height: 54px; }
  .eyebrow { font-size: 12px; letter-spacing: 0.12em; text-transform: uppercase; color: var(--muted); font-weight: 700; }
  h1 { font-size: 56px; line-height: 1; margin: 6px 0 10px; letter-spacing: -0.02em; }
  .txt p { margin: 0 0 18px; color: var(--muted); max-width: 620px; font-size: 14px; line-height: 1.55; }
  .actions { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .play-pill { display: inline-flex; align-items: center; gap: 9px; height: 44px; padding: 0 26px; border-radius: 999px; background: var(--accent); color: var(--on-accent); font-weight: 800; font-size: 13.5px; letter-spacing: 0.08em; box-shadow: 0 10px 30px var(--accent-soft); transition: transform 0.15s var(--ease), filter 0.15s; }
  .play-pill:hover:not(:disabled) { filter: brightness(1.08); transform: translateY(-1px); }
  .play-pill:disabled, .round:disabled { opacity: 0.6; cursor: default; }
  .round { width: 44px; height: 44px; border-radius: 50%; display: grid; place-items: center; border: 1px solid var(--border-strong); color: var(--text); background: rgba(255, 255, 255, 0.04); transition: background 0.15s; }
  .round:hover:not(:disabled) { background: rgba(255, 255, 255, 0.09); }
  .round :global(.spin) { animation: spin 0.9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .sec { font-size: 18px; margin: 0 0 12px; display: flex; align-items: baseline; gap: 10px; }
  .sources { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 10px; margin-bottom: 28px; }
  .src { display: flex; align-items: center; gap: 12px; padding: 14px 16px; border-radius: 14px; background: var(--surface); border: 1px solid var(--border); cursor: pointer; transition: border-color 0.15s, background 0.15s; }
  .src.on { border-color: color-mix(in srgb, var(--accent) 45%, var(--border)); background: color-mix(in srgb, var(--accent) 6%, var(--surface)); }
  .src.dim { opacity: 0.6; cursor: default; }
  .ic { width: 36px; height: 36px; border-radius: 10px; display: grid; place-items: center; background: var(--surface-2); color: var(--muted); flex: none; }
  .src.on .ic { background: var(--accent-soft); color: var(--accent); }
  .lbl { display: flex; flex-direction: column; gap: 2px; flex: 1; min-width: 0; }
  .lbl small { color: var(--muted); font-size: 12px; line-height: 1.35; }
  .small { font-size: 13px; }
  @media (max-width: 760px) { .hero-in { flex-direction: column; align-items: flex-start; } .badge { width: 96px; height: 96px; } h1 { font-size: 44px; } }
  @media (prefers-reduced-motion: reduce) { .round :global(.spin) { animation: none; } }
</style>
