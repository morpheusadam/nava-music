import { avg, type Renderer } from '../types';
// Soft aurora curtains whose height follows low, mid and high bands.
export default {
  id: 'aurora', name: 'Aurora', cat: 'Chill', dyn: [0.35, 0.06],
  draw({ g, w, h, st, t }) {
    g.fillStyle = '#040814'; g.fillRect(0, 0, w, h);
    const bands = [avg(st, 0, 0.2), avg(st, 0.2, 0.55), avg(st, 0.55, 1)];
    const hues = [150, 190, 290];
    g.globalCompositeOperation = 'lighter';
    for (let k = 0; k < 3; k++) {
      const amp = 0.25 + bands[k] * 0.75, gr = g.createLinearGradient(0, 0, 0, h);
      gr.addColorStop(0, `hsla(${hues[k]},90%,60%,0)`); gr.addColorStop(0.5, `hsla(${hues[k]},90%,60%,${0.18 + bands[k] * 0.35})`); gr.addColorStop(1, `hsla(${hues[k]},90%,55%,0)`);
      g.fillStyle = gr; g.beginPath(); g.moveTo(0, h);
      for (let x = 0; x <= w; x += 8) {
        const y = h * (0.55 - amp * 0.35) + Math.sin(x / (90 + k * 40) + t / (1800 + k * 500) + k) * h * 0.18 + Math.sin(x / 33 + t / 900) * 4;
        g.lineTo(x, y);
      }
      g.lineTo(w, h); g.closePath(); g.fill();
    }
    g.globalCompositeOperation = 'source-over';
    g.fillStyle = 'rgba(255,255,255,0.6)';
    for (let i = 0; i < 24; i++) { const x = (i * 97.3) % w, y = (i * 41.7) % (h * 0.5); g.globalAlpha = 0.3 + 0.3 * Math.sin(t / 700 + i); g.fillRect(x, y, 1.2, 1.2); }
    g.globalAlpha = 1;
  },
} satisfies Renderer;
