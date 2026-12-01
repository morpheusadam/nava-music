import { api, type DownloadItem } from './api';

class DownloadsStore {
  items = $state<DownloadItem[]>([]);
  loaded = false;

  async load() {
    if (this.loaded) return;
    this.loaded = true;
    try { this.items = await api.downloads(); } catch { /* backend not ready */ }
  }

  upsert(d: DownloadItem) {
    const i = this.items.findIndex((x) => x.id === d.id);
    if (i >= 0) this.items[i] = d; else this.items = [...this.items, d];
  }

  get active() { return this.items.filter((d) => d.status !== 'done' && d.status !== 'error').length; }

  async clear() { this.items = await api.downloadsClear(); }
}

export const downloads = new DownloadsStore();
