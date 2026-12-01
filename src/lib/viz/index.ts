import { CATS, type Renderer } from './types';

const mods = import.meta.glob<{ default: Renderer }>('./styles/*.ts', { eager: true });
export const RENDERERS: Renderer[] = Object.values(mods)
  .map((m) => m.default)
  .sort((a, b) => CATS.indexOf(a.cat) - CATS.indexOf(b.cat) || a.name.localeCompare(b.name));
const byId = new Map(RENDERERS.map((r) => [r.id, r]));
export const renderer = (id: string): Renderer => byId.get(id) ?? byId.get('bars') ?? RENDERERS[0];
export { CATS };
