<script lang="ts">
  import { onMount } from 'svelte';
  import { Copy } from '@lucide/svelte';
  import { api, type AiInfo } from '../../lib/api';
  import { app } from '../../lib/state.svelte';

  const s = $derived(app.settings!);
  const ai = $derived(s.ai ?? { provider: 'gemini', model: '', mcp: false });
  let info = $state<AiInfo | null>(null);
  onMount(() => { api.aiInfo().then((i) => (info = i)).catch(() => {}); });

  const save = (p: Partial<typeof ai>) => app.saveSettings({ ai: { ...$state.snapshot(ai), ...p } });
  const snippet = $derived(info ? JSON.stringify({ mcpServers: { nava: { command: info.mcpCommand, args: ['--mcp'] } } }) : '');
  async function copy(t: string) {
    try { await navigator.clipboard.writeText(t); app.toast('Copied', 'success'); } catch { app.toast('Could not copy', 'error'); }
  }
</script>

<div class="field"><span>Provider</span>
  <select class="input" value={ai.provider} onchange={(e) => save({ provider: (e.target as HTMLSelectElement).value })}>
    {#each info?.providers ?? [{ id: ai.provider, name: ai.provider, available: true }] as p (p.id)}
      <option value={p.id} disabled={!p.available}>{p.name}{p.available ? '' : ' (later)'}</option>
    {/each}
  </select>
</div>
<div class="field"><span>Model</span>
  <select class="input" value={ai.model} onchange={(e) => save({ model: (e.target as HTMLSelectElement).value })}>
    <option value="">Auto</option>
    {#each info?.models ?? [] as m (m)}<option value={m}>{m}</option>{/each}
  </select>
</div>
<p class="muted small">Gemini API keys are set in the Lyrics section.</p>

<label class="chk"><input type="checkbox" class="switch" checked={ai.mcp} onchange={(e) => save({ mcp: (e.target as HTMLInputElement).checked })} /> Let other AI apps (Claude Desktop, Claude Code, Cursor) control Nava</label>
{#if info}
  <p class="muted small">Add this to the other app's MCP config. The command handles the access token for you.</p>
  <div class="snip"><code>{snippet}</code><button class="icon-btn sm" aria-label="Copy config" title="Copy" onclick={() => copy(snippet)}><Copy size={14} /></button></div>
  <p class="muted small">HTTP endpoint (needs the token, so prefer the command above):</p>
  <div class="snip"><code>{info.mcpUrl}</code><button class="icon-btn sm" aria-label="Copy URL" title="Copy" onclick={() => copy(info!.mcpUrl)}><Copy size={14} /></button></div>
{/if}

<style>
  .field { display: flex; align-items: center; gap: 10px; margin: 8px 0 10px; font-size: 13.5px; }
  .field span { min-width: 70px; }
  .field select { min-width: 220px; }
  .small { font-size: 13px; }
  .chk { display: flex; gap: 8px; align-items: center; font-size: 13px; margin-top: 12px; color: var(--muted); }
  .snip { display: flex; align-items: flex-start; gap: 8px; padding: 10px 12px; border-radius: 10px; background: var(--surface-2); }
  .snip code { flex: 1; font-size: 12px; word-break: break-all; user-select: all; }
</style>
