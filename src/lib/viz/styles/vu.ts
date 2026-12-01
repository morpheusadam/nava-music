import { avg, type Renderer } from '../types';
// Twin analog VU meters with needles (left = lows, right = highs).
function meter(g: CanvasRenderingContext2D, cx: number, cy: number, r: number, v: number, label: string) {
  g.fillStyle = '#f3e7c9'; g.beginPath(); g.arc(cx, cy, r * 1.08, Math.PI, 0); g.closePath(); g.fill();
  g.strokeStyle = '#3a2f20'; g.lineWidth = 1;
  for (let k = 0; k <= 10; k++) {
    const a = Math.PI + 0.25 + (k / 10) * (Math.PI - 0.5);
    g.strokeStyle = k >= 8 ? '#c0392b' : '#3a2f20';
    g.beginPath(); g.moveTo(cx + Math.cos(a) * r * 0.82, cy + Math.sin(a) * r * 0.82); g.lineTo(cx + Math.cos(a) * r * 0.97, cy + Math.sin(a) * r * 0.97); g.stroke();
  }
  const a = Math.PI + 0.25 + Math.min(1, v) * (Math.PI - 0.5);
  g.strokeStyle = '#111'; g.lineWidth = 2; g.beginPath(); g.moveTo(cx, cy); g.lineTo(cx + Math.cos(a) * r * 0.95, cy + Math.sin(a) * r * 0.95); g.stroke();
  g.fillStyle = '#3a2f20'; g.font = `${Math.max(8, r * 0.18)}px system-ui`; g.textAlign = 'center'; g.fillText(label, cx, cy - r * 0.35);
}
export default {
  id: 'vu', name: 'VU meters', cat: 'Retro', dyn: [0.5, 0.06],
  draw({ g, w, h, st }) {
    g.fillStyle = '#1b140d'; g.fillRect(0, 0, w, h);
    const r = Math.min(h * 0.8, w * 0.2), cy = h * 0.5 + r * 0.45;
    meter(g, w * 0.3, cy, r, avg(st, 0, 0.35) * 1.15, 'VU  L');
    meter(g, w * 0.7, cy, r, avg(st, 0.35, 1) * 1.4, 'VU  R');
  },
} satisfies Renderer;
