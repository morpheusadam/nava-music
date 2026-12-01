import type { Renderer } from '../types';
// Green CRT oscilloscope with grid and phosphor glow.
export default {
  id: 'oscilloscope', name: 'Oscilloscope', cat: 'Retro', trail: true,
  draw({ g, w, h, wave, small }) {
    g.fillStyle = 'rgba(2,12,6,0.45)'; g.fillRect(0, 0, w, h);
    g.strokeStyle = 'rgba(60,255,140,0.10)'; g.lineWidth = 1;
    for (let x = 0; x < w; x += w / 10) { g.beginPath(); g.moveTo(x, 0); g.lineTo(x, h); g.stroke(); }
    for (let y = 0; y < h; y += h / 4) { g.beginPath(); g.moveTo(0, y); g.lineTo(w, y); g.stroke(); }
    const d = wave();
    g.strokeStyle = '#6dffa8'; g.lineWidth = 1.8; g.shadowColor = '#3cff8c'; g.shadowBlur = small ? 0 : 10;
    g.beginPath();
    for (let i = 0; i < d.length; i += 2) { const x = (i / d.length) * w, y = h / 2 + ((d[i] - 128) / 128) * h * 0.45; i ? g.lineTo(x, y) : g.moveTo(x, y); }
    g.stroke(); g.shadowBlur = 0;
  },
} satisfies Renderer;
