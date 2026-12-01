import { rgba, type Renderer } from '../types';
// Hacker HUD: hex readout per band plus level bars, in amber.
export default {
  id: 'hud', name: 'Hacker HUD', cat: 'Terminal', per: 34, max: 48, dyn: [0.7, 0.16],
  draw({ g, w, h, st, t, small }) {
    g.fillStyle = '#0b0702'; g.fillRect(0, 0, w, h);
    const n = st.bands.length, bw = w / n, fs = small ? 6 : 10;
    g.font = `${fs}px ui-monospace,Consolas,monospace`; g.textBaseline = 'top';
    for (let i = 0; i < n; i++) {
      const v = st.bands[i], x = i * bw;
      g.fillStyle = rgba([255, 176, 40], 0.85); g.fillText(Math.floor(v * 255).toString(16).padStart(2, '0').toUpperCase(), x + 2, 3);
      const cells = Math.floor((h - fs - 8) / 5);
      for (let c = 0; c < cells; c++) { const on = c / cells < v; g.fillStyle = on ? rgba([255, 176, 40], 0.4 + (c / cells) * 0.6) : 'rgba(255,176,40,0.07)'; g.fillRect(x + 2, h - 3 - (c + 1) * 5, bw - 4, 3); }
    }
    if (!small && Math.floor(t / 500) % 2) { g.fillStyle = '#ffb028'; g.fillText('█', w - 12, 3); }
  },
} satisfies Renderer;
