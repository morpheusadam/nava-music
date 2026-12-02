// Smart pet mode: the pet is not always there. It shows up at natural moments (a song starts, a song is liked,
// the user comes back after being idle), stays a minute or two, then leaves for 3-15 minutes (longer when the
// user is typing / clicking a lot). Only a few cheap window listeners; no timers except the stay/away timeout.
import { untrack } from 'svelte';
import { app, player } from './state.svelte';

const min = (n: number) => n * 60_000;
const rand = (a: number, b: number) => a + Math.random() * (b - a);

class SmartPet {
  /** The pet is currently around (only matters while Smart mode is on). */
  here = $state(false);
  private awayUntil = 0;
  private stayT: ReturnType<typeof setTimeout> | undefined;
  private lastInput = Date.now();
  private lastAt = 0;
  private busy = 0;

  get smart() { return !!app.settings?.pet?.smart; }
  /** Whether a pet should be drawn at all. */
  get visible() { const p = app.settings?.pet; return !!p?.enabled && (!p.smart || this.here); }

  input() {
    const now = Date.now();
    if (now - this.lastAt < 120) return;
    const idle = now - this.lastInput;
    this.busy = Math.max(0, this.busy - (now - this.lastAt) / 1000 * 3) + 1;
    this.lastAt = now; this.lastInput = now;
    if (idle > min(2)) this.arrive('back');
  }

  arrive(why: 'song' | 'fav' | 'back') {
    if (!this.smart || this.here) return;
    const now = Date.now();
    if (this.busy > 40) return;                       // the user is busy: do not distract
    if (now < this.awayUntil && !(why === 'fav' && now > this.awayUntil - min(2))) return;
    if (why === 'song' && Math.random() < 0.4) return; // not on every song
    this.here = true;
    clearTimeout(this.stayT);
    this.stayT = setTimeout(() => this.leave(), rand(60_000, 150_000));
  }

  leave() {
    clearTimeout(this.stayT);
    this.here = false;
    this.awayUntil = Date.now() + rand(min(3), min(15)) * (this.busy > 20 ? 1.5 : 1);
  }

  reset() { clearTimeout(this.stayT); this.here = false; this.awayUntil = 0; }
}

export const smartPet = new SmartPet();

export function initSmartPet() {
  const on = () => smartPet.input();
  window.addEventListener('pointerdown', on, { passive: true });
  window.addEventListener('keydown', on, { passive: true });
  window.addEventListener('pointermove', on, { passive: true });
  $effect.root(() => {
    let lastId = '', likedNow = false;
    $effect(() => {
      const smart = smartPet.smart;
      const id = player.current?.videoId ?? '';
      const liked = !!(id && (player.liked[id] || player.fav[id]));
      untrack(() => {
        if (!smart) { smartPet.reset(); lastId = id; likedNow = liked; return; }
        if (id && id !== lastId) smartPet.arrive('song');
        else if (liked && !likedNow) smartPet.arrive('fav');
        lastId = id; likedNow = liked;
      });
    });
  });
}
