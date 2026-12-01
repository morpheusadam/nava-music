import { drawMirror } from '../../viz';
import type { Renderer } from '../types';
export default { id: 'mirror', name: 'Mirror', cat: 'Classic', per: 10, max: 96, draw: (f) => drawMirror(f.g, f.st, f.w, f.h, f.acc) } satisfies Renderer;
