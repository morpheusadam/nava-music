import { drawWave } from '../../viz';
import type { Renderer } from '../types';
export default { id: 'wave', name: 'Wave', cat: 'Classic', draw: (f) => drawWave(f.g, f.w, f.h, f.acc, f.st) } satisfies Renderer;
