import { avg, type Renderer } from '../types';
// Layered waves; swell height from bass, ripples from highs.
export default {
  id: 'ocean', name: 'Ocean', cat: 'Chill', dyn: [0.4, 0.07],
  draw({ g, w, h, st, t }) {
    const gr = g.createLinearGradient(0, 0, 0, h); gr.addColorStop(0, '#071a2c'); gr.addColorStop(1, '#02060c');
    g.fillStyle = gr; g.fillRect(0, 0, w, h);
    const lo = avg(st, 0, 0.2), hi = avg(st, 0.5, 1);
    for (let L = 0; L < 4; L++) {
      const base = h * (0.35 + L * 0.17), amp = h * (0.06 + lo * 0.16) * (1 - L * 0.15);
      g.fillStyle = `hsla(${195 + L * 6},70%,${38 - L * 7}%,${0.55 + L * 0.12})`;
      g.beginPath(); g.moveTo(0, h);
      for (let x = 0; x <= w; x += 6) g.lineTo(x, base + Math.sin(x / (120 - L * 18) + t / (1400 - L * 200) + L) * amp + Math.sin(x / 17 + t / 300) * hi * 4);
      g.lineTo(w, h); g.closePath(); g.fill();
    }
  },
} satisfies Renderer;
