import { mem, type Renderer } from '../types';
// Matrix digital rain; columns speed up with their band.
const GL = 'ｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄ0123456789نوا';
export default {
  id: 'matrix', name: 'Matrix rain', cat: 'Terminal', per: 12, dyn: [0.7, 0.16],
  draw({ g, w, h, st, small }) {
    const fs = small ? 7 : 12, cols = Math.ceil(w / fs);
    const drops = mem(st, 'mx', () => [] as number[]);
    while (drops.length < cols) drops.push(Math.random() * -20);
    g.fillStyle = '#020a04'; g.fillRect(0, 0, w, h);
    g.font = `${fs}px ui-monospace,Consolas,monospace`; g.textBaseline = 'top';
    const n = st.bands.length;
    for (let c = 0; c < cols; c++) {
      const v = st.bands[Math.floor((c / cols) * n)] || 0;
      drops[c] += 0.12 + v * 0.9;
      const head = drops[c];
      if (head * fs > h + 6 * fs) drops[c] = Math.random() * -8;
      const len = 4 + Math.floor(v * 10);
      for (let k = 0; k < len; k++) {
        const y = Math.floor(head - k) * fs;
        if (y < -fs || y > h) continue;
        const ch = GL[(c * 7 + Math.floor(head - k) * 13) % GL.length];
        g.fillStyle = k === 0 ? '#d8ffe0' : `rgba(40,255,110,${(1 - k / len) * (0.35 + v * 0.65)})`;
        g.fillText(ch, c * fs, y);
      }
    }
  },
} satisfies Renderer;
