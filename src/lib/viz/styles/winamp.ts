import { drawWinamp } from '../../viz';
import type { Renderer } from '../types';
export default { id: 'winamp', name: 'Retro Winamp', cat: 'Retro', per: 16, dyn: [0.8, 0.14], draw: (f) => drawWinamp(f.g, f.st, f.w, f.h) } satisfies Renderer;
