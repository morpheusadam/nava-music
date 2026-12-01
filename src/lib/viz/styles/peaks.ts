import { rgba, type Renderer } from '../types';
// Only the falling peak caps, like a minimal LED meter.
export default {
  id: 'peaks', name: 'Peak caps', cat: 'Classic', per: 12,
  draw({ g, w, h, st, acc }) {
    const n = st.bands.length, bw = w / n;
    for (let i = 0; i < n; i++) {
      const y = h - 4 - st.peaks[i] * (h - 8);
      g.fillStyle = rgba(acc, 0.25); g.fillRect(i * bw + 2, y + 4, bw - 4, h - y - 4);
      g.fillStyle = '#fff'; g.fillRect(i * bw + 1, y, bw - 2, 3);
    }
  },
} satisfies Renderer;
