import type { Renderer } from '../types';
// ASCII oscilloscope: the waveform drawn with text characters.
const RAMP = ' .:-=+*#%@';
export default {
  id: 'ascii', name: 'ASCII scope', cat: 'Terminal',
  draw({ g, w, h, wave, small }) {
    const fs = small ? 7 : 11, cols = Math.floor(w / (fs * 0.62)), rows = Math.max(3, Math.floor(h / fs));
    const d = wave();
    g.fillStyle = '#05080a'; g.fillRect(0, 0, w, h);
    g.font = `${fs}px ui-monospace,Consolas,monospace`; g.textBaseline = 'top';
    const cw = w / cols;
    for (let c = 0; c < cols; c++) {
      const v = (d[Math.floor((c / cols) * d.length)] - 128) / 128;
      const r = Math.round(((1 - v) / 2) * (rows - 1));
      for (let k = -1; k <= 1; k++) {
        const rr = r + k; if (rr < 0 || rr >= rows) continue;
        g.fillStyle = k === 0 ? '#7dffb0' : 'rgba(125,255,176,0.35)';
        g.fillText(RAMP[k === 0 ? 9 : 4 + Math.min(4, Math.round(Math.abs(v) * 8))] ?? '*', c * cw, rr * fs);
      }
    }
    g.fillStyle = 'rgba(125,255,176,0.12)';
    for (let c = 0; c < cols; c += 2) g.fillText('-', c * cw, Math.floor(rows / 2) * fs);
  },
} satisfies Renderer;
