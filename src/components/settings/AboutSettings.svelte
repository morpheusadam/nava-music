<script lang="ts">
  import { onMount } from 'svelte';
  import { getVersion } from '@tauri-apps/api/app';
  import qrcode from 'qrcode-generator';
  import { Send, Globe, CodeXml, RefreshCw, ScrollText, Heart, Coffee, Gift, Wallet, Link, Copy, Check, ChevronRight, X, UserRound } from '@lucide/svelte';
  import { api } from '../../lib/api';
  import { app } from '../../lib/state.svelte';
  import { sponsors, TELEGRAM, type DonateEntry } from '../../lib/sponsors.svelte';
  import logo from '../../assets/logo.png';
  import petCredits from '../../../third_party/pets/CREDITS.md?raw';
  import serviceCredits from '../../../third_party/CREDITS-services.md?raw';

  const GITHUB = 'https://github.com/morpheusadam';
  const REPO = 'https://github.com/morpheusadam/nava-music';
  const RELEASES = `${REPO}/releases`;
  const SITE = 'https://bineret.com';

  let version = $state(app.boot?.version ?? '');
  onMount(() => { getVersion().then((v) => (version = v)).catch(() => {}); });
  const channel = import.meta.env.DEV ? 'Dev build' : 'Release';
  const built = __BUILD_DATE__;

  const links = [
    { label: 'GitHub', sub: 'github.com/morpheusadam', url: GITHUB, icon: 'gh' },
    { label: 'Project repo', sub: 'Source code, issues and releases', url: REPO, icon: CodeXml },
    { label: 'Website', sub: 'bineret.com', url: SITE, icon: Globe },
    { label: 'Telegram', sub: 't.me/Bineretweb', url: TELEGRAM, icon: Send },
  ] as const;

  const DICON: Record<string, typeof Heart> = { heart: Heart, coffee: Coffee, gift: Gift, wallet: Wallet, link: Link };
  const donate = $derived(sponsors.donate());
  const buttons = $derived(donate.filter((d) => d.url));
  const wallets = $derived(donate.filter((d) => d.address && !d.url));
  const s = $derived(app.settings!);

  let copied = $state('');
  async function copy(d: DonateEntry) {
    try { await navigator.clipboard.writeText(d.address); copied = d.address; setTimeout(() => (copied = ''), 1800); }
    catch { app.toast('Could not copy', 'error'); }
  }
  /** QR drawn locally as SVG rects (no network, no innerHTML). */
  function qr(text: string): { n: number; d: string } {
    const q = qrcode(0, 'M');
    q.addData(text);
    q.make();
    const n = q.getModuleCount();
    let d = '';
    for (let r = 0; r < n; r++) for (let c = 0; c < n; c++) if (q.isDark(r, c)) d += `M${c} ${r}h1v1h-1z`;
    return { n, d };
  }

  let credits = $state(false);
  const open = (u: string) => void api.openUrl(u);
</script>

<section class="hero">
  <img src={logo} alt="" width="76" height="76" />
  <div class="id">
    <h3>Nava</h3>
    <p class="ver"><span class="pill">v{version || '?'}</span><span class="muted">{channel} · built {built}</span></p>
    <p class="muted small">YouTube Music, your local files and your own server in one player.</p>
    <p class="by"><UserRound size={14} /> Made by <b>Morpheus Adam</b></p>
  </div>
</section>

<section class="card rows">
  {#each links as l (l.url)}
    <button class="row" onclick={() => open(l.url)}>
      <span class="ic">
        {#if l.icon === 'gh'}
          <svg viewBox="0 0 16 16" width="17" height="17" fill="currentColor" aria-hidden="true"><path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0016 8c0-4.42-3.58-8-8-8z"/></svg>
        {:else}{@const I = l.icon}<I size={17} />{/if}
      </span>
      <span class="lbl"><b>{l.label}</b><small>{l.sub}</small></span>
      <ChevronRight size={16} class="chev" />
    </button>
  {/each}
  <button class="row" onclick={() => open(RELEASES)}>
    <span class="ic"><RefreshCw size={17} /></span>
    <span class="lbl"><b>Check for updates</b><small>Opens the releases page on GitHub</small></span>
    <ChevronRight size={16} class="chev" />
  </button>
  <button class="row" onclick={() => (credits = true)}>
    <span class="ic"><ScrollText size={17} /></span>
    <span class="lbl"><b>Licenses and credits</b><small>Fonts, icons, pets and services Nava uses</small></span>
    <ChevronRight size={16} class="chev" />
  </button>
</section>

<section class="card support" id="nava-support">
  <div class="sh"><span class="heart"><Heart size={18} fill="currentColor" /></span><div><b>Support Nava ♥</b><p class="muted small">Nava is free and ad-free. If you enjoy it, a small donation keeps it alive.</p></div></div>
  <div class="dbtns">
    {#each buttons as d (d.url)}
      {@const I = DICON[d.icon] ?? Heart}
      <button class="btn dbtn" onclick={() => open(d.url)}><I size={15} /> {d.label}</button>
    {/each}
    {#if sponsors.supportUrl()}<button class="btn dbtn" onclick={() => sponsors.openSupport()}><Heart size={15} /> Support page</button>{/if}
    {#if !buttons.length && !wallets.length && !sponsors.supportUrl()}
      <button class="btn dbtn" onclick={() => open(TELEGRAM)}><Send size={15} /> Contact on Telegram to support</button>
    {/if}
  </div>
  {#each wallets as w (w.address)}
    {@const code = qr(w.address)}
    <div class="wallet">
      <svg class="qr" viewBox="-2 -2 {code.n + 4} {code.n + 4}" role="img" aria-label="QR code for {w.label}"><rect x="-2" y="-2" width={code.n + 4} height={code.n + 4} fill="#fff" /><path d={code.d} fill="#000" /></svg>
      <div class="wtxt">
        <b>{w.label}</b>
        <code>{w.address}</code>
        <button class="btn small" onclick={() => copy(w)}>{#if copied === w.address}<Check size={14} /> Copied{:else}<Copy size={14} /> Copy address{/if}</button>
      </div>
    </div>
  {/each}
</section>

<section class="card">
  <label class="row-toggle">
    <span><b>Show sponsor cards</b><small>Small, clearly labelled cards from partners. Off until the project enables them; nothing is tracked and nothing is shown in full-screen visuals or lyrics.</small></span>
    <input type="checkbox" class="switch" checked={s.showSponsors !== false} onchange={(e) => app.saveSettings({ showSponsors: (e.target as HTMLInputElement).checked })} />
  </label>
</section>

{#if credits}
  <div class="scrim" role="presentation" onclick={() => (credits = false)} onkeydown={(e) => e.key === 'Escape' && (credits = false)}>
    <div class="dlg" role="dialog" aria-modal="true" aria-label="Licenses and credits" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()}>
      <header><b>Licenses and credits</b><button class="x" aria-label="Close" onclick={() => (credits = false)}><X size={18} /></button></header>
      <div class="body">
        <h4>Libraries and fonts</h4>
        <p>Fonts: Outfit, Inter, Vazirmatn (SIL Open Font License). Icons: Lucide (ISC). QR codes: qrcode-generator (MIT). Lyrics: LRCLIB. App: Tauri, Svelte (MIT / Apache-2.0).</p>
        <pre>{petCredits}</pre>
        <pre>{serviceCredits}</pre>
      </div>
    </div>
  </div>
{/if}

<style>
  .card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 18px 20px; margin-bottom: 14px; }
  .hero { margin-bottom: 14px; display: flex; gap: 20px; align-items: center; padding: 22px; border-radius: 18px; background: linear-gradient(135deg, var(--surface-2), var(--surface)); border: 1px solid var(--border); position: relative; overflow: hidden; }
  .hero::after { content: ''; position: absolute; inset: -60% -20% auto auto; width: 320px; height: 320px; border-radius: 50%; background: radial-gradient(circle, var(--accent-soft), transparent 65%); pointer-events: none; }
  .hero img { width: 76px; height: 76px; border-radius: 20px; flex: none; box-shadow: 0 12px 30px var(--accent-soft); }
  .id { position: relative; display: grid; gap: 5px; min-width: 0; }
  .id h3 { margin: 0; font-size: 28px; letter-spacing: -0.01em; }
  .ver { display: flex; gap: 10px; align-items: center; margin: 0; font-size: 12.5px; flex-wrap: wrap; }
  .pill { padding: 2px 9px; border-radius: 999px; background: var(--accent-soft); color: var(--accent); font-weight: 700; }
  .id p { margin: 0; }
  .by { display: inline-flex; align-items: center; gap: 6px; font-size: 13px; color: var(--muted); }
  .by b { color: var(--text); }
  .rows { padding: 6px; display: grid; gap: 2px; }
  .row { display: flex; align-items: center; gap: 14px; padding: 10px 12px; border-radius: 10px; text-align: start; transition: background 0.15s; min-height: 48px; }
  .row:hover, .row:focus-visible { background: rgba(255, 255, 255, 0.05); }
  .ic { width: 34px; height: 34px; border-radius: 10px; display: grid; place-items: center; background: var(--surface-2); color: var(--accent); flex: none; }
  .lbl { display: flex; flex-direction: column; gap: 1px; flex: 1; min-width: 0; }
  .lbl small { color: var(--muted); font-size: 12px; }
  .row :global(.chev) { color: var(--subtle); flex: none; }
  .support { border-color: color-mix(in srgb, var(--accent) 35%, var(--border)); background: color-mix(in srgb, var(--accent) 5%, var(--surface)); }
  .sh { display: flex; gap: 12px; align-items: flex-start; }
  .sh p { margin: 3px 0 0; }
  .heart { width: 34px; height: 34px; border-radius: 50%; display: grid; place-items: center; background: var(--accent-soft); color: #ff5c8a; flex: none; }
  .dbtns { display: flex; gap: 8px; flex-wrap: wrap; margin-top: 12px; }
  .dbtn { display: inline-flex; align-items: center; gap: 7px; }
  .wallet { display: flex; gap: 14px; align-items: center; margin-top: 14px; padding: 12px; border-radius: 12px; background: var(--surface-2); }
  .qr { width: 112px; height: 112px; border-radius: 8px; flex: none; shape-rendering: crispEdges; }
  .wtxt { display: grid; gap: 6px; min-width: 0; justify-items: start; }
  .wtxt code { font-size: 12px; word-break: break-all; color: var(--muted); }
  .scrim { position: fixed; inset: 0; z-index: 200; background: rgba(0, 0, 0, 0.55); display: grid; place-items: center; padding: 24px; }
  .dlg { width: min(720px, 100%); max-height: 80vh; display: flex; flex-direction: column; border-radius: 16px; background: var(--elevated); border: 1px solid var(--border-strong); box-shadow: 0 24px 60px rgba(0, 0, 0, 0.5); }
  .dlg header { display: flex; justify-content: space-between; align-items: center; padding: 14px 18px; border-bottom: 1px solid var(--border); }
  .x { display: grid; color: var(--muted); }
  .body { overflow: auto; padding: 16px 18px; font-size: 13px; }
  .body h4 { margin: 0 0 6px; }
  .body pre { white-space: pre-wrap; font-family: inherit; color: var(--muted); line-height: 1.5; border-top: 1px solid var(--border); padding-top: 12px; }
</style>
