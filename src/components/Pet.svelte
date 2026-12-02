<script lang="ts" module>
  import { PETS } from '../lib/petsprites';
  // Neko sprite map and idle / sleep / scratch behaviour ported from oneko.js
  // (https://github.com/adryd325/oneko.js, MIT, Copyright (c) 2022 adryd). See third_party/pets/CREDITS.md.
  export const NEKO: Record<string, [number, number][]> = {
    idle: [[-3, -3]],
    alert: [[-7, -3]],
    scratchSelf: [[-5, 0], [-6, 0], [-7, 0]],
    tired: [[-3, -2]],
    sleeping: [[-2, 0], [-2, -1]],
    E: [[-3, 0], [-3, -1]],
    W: [[-4, -2], [-4, -3]],
  };
  export const PET_KINDS: { id: string; name: string; neko: boolean; filter: string }[] = [
    ...PETS.map((p) => ({ id: p.id, name: p.name, neko: false, filter: 'none' })),
    { id: 'neko', name: 'Neko cat', neko: true, filter: 'none' },
    { id: 'ginger', name: 'Ginger cat', neko: true, filter: 'sepia(1) saturate(5) hue-rotate(-18deg) brightness(0.95)' },
    { id: 'shadow', name: 'Shadow cat', neko: true, filter: 'invert(0.88)' },
    { id: 'mint', name: 'Mint cat', neko: true, filter: 'sepia(1) saturate(4) hue-rotate(105deg)' },
  ];
  /** Live mood for the Settings debug line. */
  export const petMood = $state({ mood: 'idle', bpm: 0, why: '' });
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { fade } from 'svelte/transition';
  import sheet from '../assets/pets/oneko.gif';
  import { app, player } from '../lib/state.svelte';
  import { artistsText } from '../lib/api';
  import { frame, SPRITE_W, SPRITE_H, type Eyes, type Feet } from '../lib/petsprites';
  import { features } from '../lib/viz';
  import { MoodGate, BeatTracker, audioScores, keywordScores, lyricsScores, blend, moodLyrics, MOOD_EMOJI, type Mood, type Scores } from '../lib/mood';
  import { sponsors, type SponsorSlot } from '../lib/sponsors.svelte';

  let { compact = false }: { compact?: boolean } = $props();
  const cfg = $derived(app.settings?.pet);
  const low = $derived(!!app.settings?.performance?.lowResource);
  const kind = $derived(PET_KINDS.find((k) => k.id === cfg?.kind) ?? PET_KINDS[0]);
  const scale = $derived(Math.min(3, Math.max(0.75, cfg?.size ?? 1)) * (compact ? 0.75 : 1));
  const reactive = $derived(cfg?.moodReactive !== false && !low);
  const PX = 2; // one sprite pixel = 2 css px at size 1
  const w = $derived(kind.neko ? 32 * scale : SPRITE_W * PX * scale);
  const h = $derived(kind.neko ? 32 * scale : SPRITE_H * PX * scale);

  let box = $state<HTMLDivElement>();
  let x = $state(80);
  let flip = $state(false);
  let nk = $state<[number, number]>(NEKO.idle[0]);
  let eyes = $state<Eyes>('open'), feet = $state<Feet>('both'), tear = $state(false);
  let sit = $state(false), sleeping = $state(false), hop = $state(0), bubble = $state(''), sign = $state<SponsorSlot | null>(null);
  let mood = $state<Mood | 'idle'>('idle');
  let particles = $state<{ id: number; ch: string; dx: number }[]>([]);
  let pid = 0;

  let mouseX = -1, near = false;
  let frameNo = 0, still = 0, wanderAt = 0, target = -1, pausedAt = 0, scratch = 0, lastBubble = 0, lastSign = 0;

  const gate = new MoodGate(0.07, 10);
  const beats = new BeatTracker();
  let energy = 0, bright = 0.5, bassy = 0.3, haveAudio = false;
  let keys: Scores = keywordScores('');
  let lyr: Scores | null = null, lyrFor = '', trackId = '';

  const SPEED: Record<string, number> = { energetic: 1.8, happy: 1.2, angry: 1.4, romantic: 0.8, mysterious: 0.8, calm: 0.6, sad: 0.5, idle: 1 };

  function emit(ch: string, n = 1) {
    if (low) return;
    for (let i = 0; i < n; i++) {
      const id = ++pid;
      particles = [...particles.slice(-6), { id, ch, dx: Math.round((Math.random() - 0.5) * 24) }];
      setTimeout(() => (particles = particles.filter((p) => p.id !== id)), 1600);
    }
  }
  function say(t: string, ms = 2200) { bubble = t; setTimeout(() => { if (bubble === t) bubble = ''; }, ms); }
  function jump(big = false) { hop = big ? 2 : 1; setTimeout(() => (hop = 0), big ? 420 : 220); }

  function onTrack() {
    const c = player.current;
    if (!c) return;
    trackId = c.videoId ?? "";
    keys = keywordScores(`${c.title} ${artistsText(c)} ${c.album?.name ?? ''}`);
    lyr = null; lyrFor = '';
    beats.reset();
    const k = Object.entries(keys).sort((a, b) => b[1] - a[1])[0];
    if (k && k[1] >= 0.5) gate.force(k[0] as Mood); // a clear title keyword wins right away
    jump(true); still = 0; sleeping = false;
    setTimeout(() => { if (player.current?.videoId === trackId) say(MOOD_EMOJI[gate.current]); }, 3500);
  }

  function moodTick() {
    if (!reactive) { mood = player.playing ? 'happy' : 'idle'; petMood.mood = reactive ? mood : 'off'; return; }
    if (!player.playing) { mood = 'idle'; petMood.mood = sleeping ? 'sleep' : 'idle'; return; }
    if (!lyr || lyrFor !== trackId) { const t = moodLyrics(trackId); if (t) { lyr = lyricsScores(t); lyrFor = trackId; } }
    const a = haveAudio ? audioScores({ energy, bright, bpm: beats.bpm, bassy }) : null;
    mood = gate.update(blend(a, keys, lyr));
    petMood.mood = mood; petMood.bpm = beats.bpm;
    petMood.why = `${haveAudio ? `energy ${energy.toFixed(2)} · bright ${bright.toFixed(2)}` : 'no audio tap (title words only)'}${lyr ? ' · lyrics' : ''}`;
  }

  function audioTick(now: number) {
    const f = features();
    if (!f) { haveAudio = false; return; }
    haveAudio = true;
    energy = energy * 0.94 + Math.min(1, f.rms * 2.2) * 0.06;
    bright = bright * 0.94 + f.bright * 0.06;
    bassy = bassy * 0.94 + (f.rms > 0 ? Math.min(1, f.bass / (f.rms * 2.5)) : 0) * 0.06;
    if (beats.push(f.bass, now) && !sit) {
      if (mood === 'energetic' || mood === 'angry') jump(true);
      else if (mood === 'happy' || mood === 'romantic') jump(false);
    }
  }

  function setNeko(name: string, f: number) { const s = NEKO[name]; nk = s[f % s.length]; }

  function tick() {
    if (!box) return;
    const now = performance.now();
    frameNo++;
    if (reactive && player.playing) audioTick(now);
    if (frameNo % 3 === 0) moodTick();
    if (low) { eyes = player.playing ? 'open' : 'closed'; sleeping = !player.playing; setNeko(player.playing ? 'idle' : 'sleeping', 0); return; }

    const max = Math.max(0, box.clientWidth - w);
    const m = mood;
    if (!player.playing) { if (!pausedAt) pausedAt = now; } else pausedAt = 0;
    const longPause = !!pausedAt && now - pausedAt > 60_000;

    if (cfg?.chaseMouse && near && mouseX >= 0) target = Math.min(max, Math.max(0, mouseX - w / 2));
    else if (player.playing && now > wanderAt) {
      target = Math.random() * max;
      const calmish = m === 'calm' || m === 'sad';
      wanderAt = now + (calmish ? 14000 : m === 'energetic' ? 2500 : 6000) + Math.random() * 8000;
    } else if (!player.playing && !near) target = -1;

    const dist = target < 0 ? 0 : target - x;
    const speed = (near ? 10 : 5) * scale * (SPEED[m] ?? 1);
    if (Math.abs(dist) > 4 * scale) {
      if (sleeping) { sleeping = false; jump(); say('❗', 900); return; }
      still = 0; sit = false; tear = false;
      x = Math.min(max, Math.max(0, x + Math.sign(dist) * Math.min(Math.abs(dist), speed)));
      flip = dist < 0;
      feet = frameNo % 2 ? 'a' : 'b';
      eyes = m === 'happy' || m === 'energetic' ? 'happy' : 'open';
      setNeko(dist > 0 ? 'E' : 'W', frameNo);
      return;
    }
    still++;
    feet = 'both';
    sleeping = longPause || (sleeping && !player.playing);
    sit = sleeping || m === 'calm' || m === 'sad' || !player.playing;
    tear = m === 'sad' && player.playing;
    eyes = sleeping ? 'closed' : m === 'happy' || m === 'romantic' || m === 'energetic' ? 'happy' : m === 'calm' && frameNo % 40 < 6 ? 'closed' : frameNo % 47 === 0 ? 'closed' : 'open';

    if (sleeping) setNeko(still < 8 ? 'tired' : 'sleeping', Math.floor(frameNo / 4));
    else if (scratch > 0) { setNeko('scratchSelf', scratch); scratch--; }
    else { setNeko('idle', 0); if (player.playing && still > 18 && Math.random() < 0.01) scratch = 9; }

    if (frameNo % 14 === 0) {
      if (sleeping) emit('z');
      else if (player.playing) {
        if (m === 'romantic') emit('♥');
        else if (m === 'happy') emit('♪');
        else if (m === 'energetic' && frameNo % 28 === 0) emit('⚡');
        else if (m === 'angry') emit('🔥');
        else if (m === 'mysterious' && frameNo % 28 === 0) emit('✦');
        else if (m === 'calm' && frameNo % 42 === 0) emit('z');
      }
    }
    if (player.playing && now - lastBubble > 60_000 + Math.random() * 60_000) { lastBubble = now; say(MOOD_EMOJI[m]); }
    if (!sign && now - lastSign > 3_600_000 && player.playing && still > 30) {
      lastSign = now;
      const s = sponsors.pick('pet');
      if (s) { sign = s; sponsors.seen(s); setTimeout(() => (sign = null), 20_000); }
    }
  }

  function onMove(e: MouseEvent) {
    if (!box) return;
    const r = box.getBoundingClientRect();
    near = e.clientY > r.bottom - 200 && e.clientY < r.bottom + 100 && e.clientX >= r.left && e.clientX <= r.right;
    mouseX = e.clientX - r.left;
  }
  function pet() { jump(true); emit('♥', 2); still = 0; sleeping = false; setNeko('alert', 0); }

  let seenTrack = '';
  $effect(() => { const id = player.current?.videoId ?? ''; if (id && id !== seenTrack) { seenTrack = id; onTrack(); } });
  let likedNow = false;
  $effect(() => {
    const id = player.current?.videoId; const on = !!(id && player.liked[id]);
    if (on && !likedNow && seenTrack === id) { jump(true); emit('♥', 3); say('❤️'); }
    likedNow = on;
  });

  onMount(() => {
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (box) x = Math.random() * Math.max(0, box.clientWidth - 64);
    let t: ReturnType<typeof setInterval> | null = null;
    // The loop runs only while the window is visible; hidden/minimized = no timer at all.
    const start = () => { if (!t && !document.hidden && !reduced) t = setInterval(tick, 100); };
    const stop = () => { if (t) { clearInterval(t); t = null; } };
    const vis = () => (document.hidden ? stop() : start());
    document.addEventListener('visibilitychange', vis);
    start();
    if (reduced) tick();
    return () => { stop(); document.removeEventListener('visibilitychange', vis); };
  });

  const src = $derived(kind.neko ? '' : frame(kind.id, { eyes, feet, tear }));
  const tint = $derived(
    kind.filter !== 'none' ? kind.filter
    : mood === 'angry' ? 'drop-shadow(0 0 3px rgba(255,80,60,.8)) saturate(1.3)'
    : mood === 'mysterious' ? 'brightness(.8) hue-rotate(-20deg) drop-shadow(0 0 3px rgba(150,110,255,.7))'
    : mood === 'sad' ? 'saturate(.6) brightness(.92)' : 'none');
  const beatMs = $derived(player.playing && petMood.bpm ? Math.round(60000 / petMood.bpm) : 0);
</script>

<svelte:window onmousemove={onMove} />

<div class="petbox" bind:this={box} aria-hidden="true" in:fade|global={{ duration: 350 }} out:fade|global={{ duration: 700 }}>
  <div class="wrap" style:left="{x}px" style:width="{w}px">
    {#if mood === 'sad' && player.playing && !low}<span class="cloud">🌧️</span>{/if}
    {#if bubble}<span class="bubble">{bubble}</span>{/if}
    {#if sign}
      <button class="sign" style:border-color={sign.accent || null} onclick={() => sign && sponsors.open(sign)} title={sign.subtitle || sign.title}>
        <small>Sponsored</small>{sign.title}
      </button>
    {/if}
    {#each particles as p (p.id)}<span class="pt" style:--dx="{p.dx}px">{p.ch}</span>{/each}
    {#if kind.neko}
      <button
        class="pet neko" class:hop1={hop === 1} class:hop2={hop === 2} class:shake={mood === 'angry' && player.playing && !low} tabindex="-1" title="Pet me"
        style:width="{w}px" style:height="{h}px" style:filter={tint}
        style:background-image="url('{sheet}')" style:background-size="{256 * scale}px {128 * scale}px"
        style:background-position="{nk[0] * 32 * scale}px {nk[1] * 32 * scale}px"
        onclick={pet}
      ></button>
    {:else}
      <button
        class="pet" class:sit class:hop1={hop === 1} class:hop2={hop === 2} class:flip class:shake={mood === 'angry' && player.playing && !low}
        class:dance={!low && !sit && beatMs > 0 && (mood === 'happy' || mood === 'energetic')}
        style:--beat="{beatMs}ms" tabindex="-1" title="Pet me"
        style:width="{w}px" style:height="{h}px" style:filter={tint} style:background-image="url('{src}')"
        onclick={pet}
      ></button>
    {/if}
  </div>
</div>

<style>
  .petbox { position: absolute; left: 0; right: 0; bottom: 0; height: 0; z-index: 15; pointer-events: none; }
  .wrap { position: absolute; bottom: -2px; transition: left 0.1s linear; display: flex; justify-content: center; }
  .pet { display: block; image-rendering: pixelated; background-repeat: no-repeat; background-size: 100% 100%; pointer-events: auto; cursor: pointer; padding: 0; border: 0; background-color: transparent; transform-origin: 50% 100%; transition: transform 0.18s var(--ease); }
  .pet.neko { background-size: auto; }
  .pet.flip { transform: scaleX(-1); }
  .pet.sit { transform: scaleY(0.9); }
  .pet.sit.flip { transform: scaleX(-1) scaleY(0.9); }
  .pet.hop1 { animation: hop1 0.22s ease-out; }
  .pet.hop2 { animation: hop2 0.42s var(--ease); }
  .pet.dance:not(.hop1):not(.hop2) { animation: dance var(--beat) ease-in-out infinite alternate; }
  .pet.shake { animation: shake 0.18s linear infinite; }
  .cloud { position: absolute; bottom: calc(100% + 2px); font-size: 15px; animation: drift 3s ease-in-out infinite alternate; }
  .bubble { position: absolute; bottom: calc(100% + 6px); background: var(--elevated); border: 1px solid var(--border); border-radius: 10px; padding: 2px 6px; font-size: 13px; line-height: 1.2; animation: pop 0.25s var(--ease); white-space: nowrap; }
  .sign { position: absolute; bottom: calc(100% + 4px); pointer-events: auto; max-width: 180px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; background: var(--surface-2); border: 1px solid var(--border); border-radius: 6px; padding: 2px 7px; font-size: 11px; color: var(--text); cursor: pointer; display: grid; text-align: center; }
  .sign small { font-size: 8.5px; color: var(--subtle); text-transform: uppercase; letter-spacing: 0.06em; }
  .pt { position: absolute; bottom: 60%; font-size: 12px; color: var(--accent); animation: rise 1.6s ease-out forwards; pointer-events: none; }
  @keyframes hop1 { 50% { transform: translateY(-5px); } }
  @keyframes hop2 { 35% { transform: translateY(-14px) scaleY(1.05); } 70% { transform: translateY(0) scaleY(0.92); } }
  @keyframes dance { from { transform: translateY(0) rotate(-4deg); } to { transform: translateY(-3px) rotate(4deg); } }
  @keyframes shake { 25% { transform: translateX(-1px); } 75% { transform: translateX(1px); } }
  @keyframes drift { from { transform: translateX(-3px); } to { transform: translateX(3px); } }
  @keyframes pop { from { transform: scale(0.6); opacity: 0; } }
  @keyframes rise { from { opacity: 1; transform: translate(0, 0); } to { opacity: 0; transform: translate(var(--dx), -34px); } }
  @media (prefers-reduced-motion: reduce) { .wrap { transition: none; } .pet { animation: none !important; } }
</style>
