<script lang="ts" module>
  import type { Item, ChatMsg } from '../lib/api';
  // Chat history lives at module level so it survives view switches.
  interface Msg extends ChatMsg { tracks?: Item[]; actions?: string[]; error?: boolean }
  const chat = $state<{ msgs: Msg[]; meta: string }>({ msgs: [], meta: '' });
</script>

<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { Bot, Send, Trash2, Music2 } from '@lucide/svelte';
  import { api, errText, artistsText, type AiInfo } from '../lib/api';
  import { app, player } from '../lib/state.svelte';

  let input = $state('');
  let busy = $state(false);
  let info = $state<AiInfo | null>(null);
  let listEl = $state<HTMLElement>();

  const SUGGEST = ['Play something calm for studying', 'یه پلی‌لیست آهنگ‌های شاد ایرانی بساز', 'What did I listen to most this week?', 'Add 10 songs like this one to the queue'];

  onMount(() => { api.aiInfo().then((i) => (info = i)).catch(() => {}); scroll(); });
  async function scroll() { await tick(); listEl?.scrollTo({ top: listEl.scrollHeight }); }

  async function send(text = input) {
    const t = text.trim();
    if (!t || busy) return;
    input = '';
    chat.msgs.push({ role: 'user', text: t });
    busy = true; scroll();
    try {
      const messages = chat.msgs.filter((m) => !m.error).slice(-20).map((m) => ({ role: m.role, text: m.text }));
      const r = await api.aiChat(messages);
      chat.msgs.push({ role: 'assistant', text: r.text, tracks: r.tracks, actions: r.actions });
      chat.meta = [r.provider, r.model].filter(Boolean).join(' / ');
    } catch (e) {
      chat.msgs.push({ role: 'assistant', text: errText(e), error: true });
    } finally { busy = false; scroll(); }
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); send(); }
  }
  function clear() { chat.msgs.length = 0; chat.meta = ''; }
  const playFrom = (tracks: Item[], i: number) => player.playList($state.snapshot(tracks) as Item[], i, 'assistant');
</script>

<div class="page assistant">
  <header class="top">
    <h1 class="page-title"><Bot size={24} /> Assistant</h1>
    <div class="right">
      {#if chat.meta}<span class="muted small">{chat.meta}</span>{/if}
      {#if chat.msgs.length}<button class="btn sm" onclick={clear}><Trash2 size={14} /> Clear</button>{/if}
    </div>
  </header>

  {#if info && !info.hasKeys}
    <div class="notice">
      <span>No Gemini API key yet. Add one in Settings, Lyrics section, to use the assistant.</span>
      <button class="btn sm primary" onclick={() => app.go({ name: 'settings', section: 'lyrics' })}>Open Settings</button>
    </div>
  {/if}

  <div class="list" bind:this={listEl}>
    {#if !chat.msgs.length}
      <div class="empty">
        <div class="glyph"><Bot size={22} /></div>
        <h3>Ask me about your music</h3>
        <p>I can play songs, build playlists and answer questions about what you listen to.</p>
        <div class="sugs">{#each SUGGEST as s (s)}<button class="chip" onclick={() => send(s)}>{s}</button>{/each}</div>
      </div>
    {/if}
    {#each chat.msgs as m, mi (mi)}
      <div class="row" class:me={m.role === 'user'}>
        <div class="bubble" class:me={m.role === 'user'} class:err={m.error} dir="auto">{m.text}</div>
        {#if m.actions?.length}<div class="chips">{#each m.actions as a, ai (ai)}<span class="achip">{a}</span>{/each}</div>{/if}
        {#if m.tracks?.length}
          <div class="tracks">
            {#each m.tracks as t, i (i)}
              <button class="tcard" onclick={() => playFrom(m.tracks!, i)} title="Play from here">
                {#if t.thumbnail}<img src={t.thumbnail} alt="" loading="lazy" />{:else}<span class="ph"><Music2 size={16} /></span>{/if}
                <span class="tt"><b class="ellipsis">{t.title}</b><span class="muted ellipsis">{artistsText(t)}</span></span>
              </button>
            {/each}
          </div>
        {/if}
      </div>
    {/each}
    {#if busy}<div class="row"><div class="bubble dots"><span></span><span></span><span></span></div></div>{/if}
  </div>

  <form class="composer" onsubmit={(e) => { e.preventDefault(); send(); }}>
    <textarea class="input" rows="1" placeholder="Message the assistant (Enter to send, Shift+Enter for a new line)" dir="auto" bind:value={input} onkeydown={onKey} disabled={busy}></textarea>
    <button class="btn primary" type="submit" disabled={busy || !input.trim()} aria-label="Send"><Send size={16} /></button>
  </form>
</div>

<style>
  .assistant { display: flex; flex-direction: column; height: calc(100vh - 220px); min-height: 420px; }
  .top { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .top .page-title { display: flex; align-items: center; gap: 10px; margin: 0; }
  .right { display: flex; align-items: center; gap: 10px; }
  .small { font-size: 12px; }
  .btn.sm { padding: 5px 12px; font-size: 12px; display: inline-flex; align-items: center; gap: 6px; }
  .notice { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin: 12px 0 0; padding: 10px 14px; border-radius: 10px; background: var(--accent-soft); font-size: 13px; }
  .list { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 14px; padding: 16px 4px; }
  .row { display: flex; flex-direction: column; gap: 8px; align-items: flex-start; }
  .row.me { align-items: flex-end; }
  .bubble { max-width: min(680px, 85%); padding: 10px 14px; border-radius: 16px; background: var(--surface); border: 1px solid var(--border); font-size: 14px; line-height: 1.55; white-space: pre-wrap; overflow-wrap: anywhere; }
  .bubble.me { background: var(--accent-soft); border-color: var(--accent); }
  .bubble.err { border-color: var(--danger); color: var(--danger); }
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .achip { font-size: 11.5px; padding: 3px 9px; border-radius: 999px; background: var(--surface-2); color: var(--muted); border: 1px solid var(--border); }
  .tracks { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 8px; width: min(900px, 100%); }
  .tcard { display: flex; align-items: center; gap: 10px; padding: 6px; border-radius: 10px; background: var(--surface); border: 1px solid var(--border); text-align: start; min-width: 0; }
  .tcard:hover { border-color: var(--accent); }
  .tcard img, .ph { width: 40px; height: 40px; border-radius: 6px; object-fit: cover; flex: none; background: var(--surface-2); display: grid; place-items: center; color: var(--subtle); }
  .tt { display: grid; min-width: 0; font-size: 12.5px; }
  .ellipsis { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sugs { display: flex; flex-wrap: wrap; gap: 8px; justify-content: center; margin-top: 12px; }
  .chip { padding: 7px 14px; border-radius: 999px; font-size: 13px; background: var(--surface-2); border: 1px solid var(--border); color: var(--muted); }
  .chip:hover { border-color: var(--accent); color: var(--text); }
  .composer { display: flex; gap: 8px; align-items: flex-end; padding-top: 8px; }
  .composer textarea { flex: 1; resize: none; min-height: 40px; max-height: 140px; field-sizing: content; }
  .dots { display: flex; gap: 5px; padding: 14px; }
  .dots span { width: 7px; height: 7px; border-radius: 50%; background: var(--muted); animation: blink 1.2s infinite; }
  .dots span:nth-child(2) { animation-delay: 0.2s; }
  .dots span:nth-child(3) { animation-delay: 0.4s; }
  @keyframes blink { 0%, 80%, 100% { opacity: 0.25; } 40% { opacity: 1; } }
</style>
