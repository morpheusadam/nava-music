import { rgba, type Renderer } from '../types';
// Calligraphy ribbon: a nastaliq-style brush stroke whose width follows the waveform.
export default {
  id: 'ribbon', name: 'Calligraphy ribbon', cat: 'Persian', trail: true,
  draw({ g, w, h, wave, st, t, acc }) {
    g.fillStyle = 'rgba(245,236,214,0.22)'; g.fillRect(0, 0, w, h);
    g.fillStyle = 'rgba(25,18,12,0.06)'; g.fillRect(0, 0, w, h);
    const d = wave(), N = 90, top: [number, number][] = [], bot: [number, number][] = [];
    for (let k = 0; k <= N; k++) {
      const x = (k / N) * w, s = (d[Math.floor((k / N) * (d.length - 1))] - 128) / 128;
      const y = h / 2 + Math.sin(k / 9 + t / 1500) * h * 0.18 + s * h * 0.2;
      const wd = (1.5 + Math.abs(Math.sin(k / 6 + t / 900)) * (3 + st.level * 14)) * Math.sin((k / N) * Math.PI);
      top.push([x - wd * 0.7, y - wd]); bot.push([x + wd * 0.7, y + wd]);
    }
    g.beginPath(); g.moveTo(top[0][0], top[0][1]);
    for (const p of top) g.lineTo(p[0], p[1]);
    for (let k = bot.length - 1; k >= 0; k--) g.lineTo(bot[k][0], bot[k][1]);
    g.closePath(); g.fillStyle = rgba([30, 20, 14], 0.92); g.fill();
    g.strokeStyle = rgba(acc, 0.7); g.lineWidth = 1; g.stroke();
  },
} satisfies Renderer;
