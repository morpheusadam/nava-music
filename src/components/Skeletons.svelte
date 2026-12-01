<script lang="ts">
  let { kind = 'list', count = 8 }: { kind?: 'list' | 'cards' | 'header'; count?: number } = $props();
</script>

{#if kind === 'cards'}
  <div class="cards">
    {#each Array(count) as _, i (i)}
      <div><div class="skeleton sq"></div><div class="skeleton line"></div><div class="skeleton line short"></div></div>
    {/each}
  </div>
{:else if kind === 'header'}
  <div class="hdr"><div class="skeleton big"></div><div class="col"><div class="skeleton line w40"></div><div class="skeleton line w60 tall"></div><div class="skeleton line w30"></div></div></div>
{:else}
  <div class="list">
    {#each Array(count) as _, i (i)}
      <div class="row"><div class="skeleton thumb"></div><div class="col"><div class="skeleton line w40"></div><div class="skeleton line w25"></div></div></div>
    {/each}
  </div>
{/if}

<style>
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(164px, 1fr)); gap: 18px; }
  .sq { aspect-ratio: 1; border-radius: 10px; margin-bottom: 10px; }
  .line { height: 12px; border-radius: 6px; margin-bottom: 8px; }
  .line.short { width: 60%; }
  .line.tall { height: 30px; }
  .w25 { width: 25%; } .w30 { width: 30%; } .w40 { width: 40%; } .w60 { width: 60%; }
  .list { display: grid; gap: 10px; }
  .row { display: flex; gap: 14px; align-items: center; padding: 4px 10px; }
  .thumb { width: 44px; height: 44px; border-radius: 6px; flex: none; }
  .col { flex: 1; display: grid; gap: 4px; }
  .hdr { display: flex; gap: 28px; align-items: flex-end; margin-bottom: 28px; }
  .big { width: 220px; height: 220px; border-radius: 14px; flex: none; }
</style>
