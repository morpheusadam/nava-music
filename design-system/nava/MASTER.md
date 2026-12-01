# Design System Master File

> **LOGIC:** When building a specific page, first check `design-system/pages/[page-name].md`.
> If that file exists, its rules **override** this Master file.
> If not, strictly follow the rules below.

---

**Project:** Nava
**Generated:** 2026-12-01 18:19:33
**Category:** Music Streaming
**Design Dials:** Variance 6/10 (Balanced / Modern) | Motion 6/10 (Standard) | Density 6/10 (Standard)

---

## Global Rules

### Color Palette

Matches `ref/hesam-target-design.png` (updated 2026-12-01). Tokens live in `src/app.css :root`; the accent is a user setting (`ACCENTS` in `src/lib/state.svelte.ts`, `applyAccent()` sets `--accent`, `--accent-soft`, `--on-accent`).

| Role | Hex | CSS Variable |
|------|-----|--------------|
| Background (main) | `#16171B` | `--bg` |
| Sidebar / player bar | `#0E0F12` | `--sidebar-bg` |
| Surface (cards, panels) | `#1E1F24` | `--surface` |
| Surface 2 (rows, inputs) | `#26272D` | `--surface-2` |
| Elevated (menus) | `#2E2F36` | `--elevated` |
| Border | `rgba(255,255,255,.07)` / strong `.13` | `--border` / `--border-strong` |
| Text | `#F3F4F6` | `--text` |
| Muted text | `#A3A6B0` | `--muted` |
| Subtle text | `#70737D` | `--subtle` |
| Accent (default Mint) | `#2EE6A6` | `--accent` |
| Accent soft (active bg) | `rgba(46,230,166,.14)` | `--accent-soft` |
| On accent | `#04140D` (mint) / `#FFFFFF` (pink) | `--on-accent` |
| Success / cached | `#2EE6A6` | `--turquoise` |
| Star / smart | `#FFB547` | `--saffron` |
| Danger | `#FF5A5F` | `--danger` |

Accent options: **Mint (default)**, Pomegranate pink `#FF3D6E` (the old default), Turquoise, Saffron, Violet. Never hard-code white text on the accent: use `--on-accent`.

### Typography

- **Display font:** Outfit 500-800 (bold geometric, SIL OFL, bundled via `@fontsource/outfit`) as `--font-display`: page titles, hero title, section titles, card titles.
- **Body font:** Inter 400-700 as `--font`.
- **Persian fallback:** Vazirmatn 400/600 (in both stacks); use `dir="auto"` on user/YouTube text.
- Hero title 32-56px / 800 / line-height 1.02; page title 30px / 700; section title 19px / 600; body 13.5-14px; labels 11px uppercase 700 letter-spacing .1em.
- All fonts are bundled (no Google Fonts requests at runtime).

### Spacing Variables

*Density: 6/10 — Standard*

| Token | Value | Usage |
|-------|-------|-------|
| `--space-xs` | `4px` / `0.25rem` | Tight gaps |
| `--space-sm` | `8px` / `0.5rem` | Icon gaps, inline spacing |
| `--space-md` | `16px` / `1rem` | Standard padding |
| `--space-lg` | `24px` / `1.5rem` | Section padding |
| `--space-xl` | `32px` / `2rem` | Large gaps |
| `--space-2xl` | `48px` / `3rem` | Section margins |
| `--space-3xl` | `64px` / `4rem` | Hero padding |

### Shadow Depths

| Level | Value | Usage |
|-------|-------|-------|
| `--shadow-sm` | `0 1px 2px rgba(0,0,0,0.05)` | Subtle lift |
| `--shadow-md` | `0 4px 6px rgba(0,0,0,0.1)` | Cards, buttons |
| `--shadow-lg` | `0 10px 15px rgba(0,0,0,0.1)` | Modals, dropdowns |
| `--shadow-xl` | `0 20px 25px rgba(0,0,0,0.15)` | Hero images, featured cards |

---

## Component Specs

### Buttons

```css
/* Primary Button */
.btn-primary {
  background: #22C55E;
  color: #0F172A;
  padding: 12px 24px;
  border-radius: 8px;
  font-weight: 600;
  transition: all 200ms ease;
  cursor: pointer;
}

.btn-primary:hover {
  opacity: 0.9;
  transform: translateY(-1px);
}

/* Secondary Button */
.btn-secondary {
  background: transparent;
  color: #F8FAFC;
  border: 2px solid #1E1B4B;
  padding: 12px 24px;
  border-radius: 8px;
  font-weight: 600;
  transition: all 200ms ease;
  cursor: pointer;
}
```

### Cards

```css
.card {
  background: #0F0F23;
  border-radius: 12px;
  padding: 24px;
  box-shadow: var(--shadow-md);
  transition: all 200ms ease;
  cursor: pointer;
}

.card:hover {
  box-shadow: var(--shadow-lg);
  transform: translateY(-2px);
}
```

### Inputs

```css
.input {
  padding: 12px 16px;
  border: 1px solid #E2E8F0;
  border-radius: 8px;
  font-size: 16px;
  transition: border-color 200ms ease;
}

.input:focus {
  border-color: #1E1B4B;
  outline: none;
  box-shadow: 0 0 0 3px #1E1B4B20;
}
```

### Modals

```css
.modal-overlay {
  background: rgba(0, 0, 0, 0.5);
  backdrop-filter: blur(4px);
}

.modal {
  background: white;
  border-radius: 16px;
  padding: 32px;
  box-shadow: var(--shadow-xl);
  max-width: 500px;
  width: 90%;
}
```

---

## Style Guidelines

**Style:** Dark charcoal + mint, flat surfaces, large rounded cards (12-18px), no glow, no gradients on chrome.

### App layout (ref/hesam-target-design.png)

- **Top bar** (52px, `--bg`): brand block the width of the sidebar (logo + "Nava" in Outfit 800) · back/forward round buttons · wide search (max 560px, 38px, radius 10) · right: proxy pill, Web mode, Downloads (badge), bell (Smart-cleanup notice), Settings, avatar · window controls.
- **Sidebar** (`--sidebar-bg`, 232px / 68px collapsed): sections **Browse music** (Discover, Genres & moods, Top charts, Radio), **Your music** (Favourites, Liked, Last listened, Local files, Downloaded, Server), **Your playlists** ("+ New playlist" in accent, then local, smart and YouTube playlists). Active item = accent icon + accent text + 3px accent bar on the left edge. Collapse button at the bottom.
- **Home:** Feature banner (chip with the shelf name, huge Outfit title, muted subtitle, accent PLAY pill, round save + share buttons, large cover on the right fading into the surface) · **Discover more** (3 wide image cards: Top charts, Genres & moods, Radio) · genre/mood chips · **Made for you** wide cards with stacked covers (smart playlists) · YouTube Music shelves. Everything comes from real data; never placeholder text.
- **Player bar** (76px, `--sidebar-bg`): cover 48px + title/artist + like/star on the left; prev / outlined round play-pause (38px, 2px border) / next with a thin 3px progress line (5px on hover) in the centre; shuffle, repeat, separator, volume, visualizer, lyrics, queue on the right.
- **Settings:** left category nav with icons (Account, Network, Playback, Lyrics, Library, Servers, Downloads & cache, Appearance, Pet, About) + search box that filters categories by keyword; each category = title + one-line help + grouped cards; every change saves instantly with a "Saved" toast; "Reset section" restores defaults (with confirm).
- **Chips:** radius 8px, `--surface`; selected = accent background + `--on-accent`.

### Page Pattern

Desktop app pages: page title (Outfit) > primary actions > content grid/list. Cards 168px+ grid; wide cards 290px+.

---

## Motion

**Stagger List** (Standard) — Trigger: load or scroll | Duration: 300-450ms | Easing: `back.out(1.4)`

```js
gsap.from('.grid-item', { opacity: 0, scale: 0.92, y: 16, duration: 0.4, stagger: { each: 0.06, from: 'start', grid: 'auto' }, ease: 'back.out(1.4)' });
```

**Framework notes:** grid: 'auto' lets GSAP infer rows/columns from a CSS grid layout for a natural wave stagger; Use matchMedia('(prefers-reduced-motion: reduce)') to skip non-essential motion and render the final state immediately

- ✅ Combine with from: 'center' for a bento-grid layout to draw the eye inward first
- ❌ Don't use back.out on dense data tables; the overshoot reads as sloppy on informational UI
- ⚡ Group DOM writes; avoid interleaving layout reads (getBoundingClientRect) between staggered tweens

---

## Anti-Patterns (Do NOT Use)

- ❌ Cluttered layout
- ❌ Poor audio player UX

### Additional Forbidden Patterns

- ❌ **Emojis as icons** — Use SVG icons (Heroicons, Lucide, Simple Icons)
- ❌ **Missing cursor:pointer** — All clickable elements must have cursor:pointer
- ❌ **Layout-shifting hovers** — Avoid scale transforms that shift layout
- ❌ **Low contrast text** — Maintain 4.5:1 minimum contrast ratio
- ❌ **Instant state changes** — Always use transitions (150-300ms)
- ❌ **Invisible focus states** — Focus states must be visible for a11y

---

## Pre-Delivery Checklist

Before delivering any UI code, verify:

- [ ] No emojis used as icons (use SVG instead)
- [ ] All icons from consistent icon set (Heroicons/Lucide)
- [ ] `cursor-pointer` on all clickable elements
- [ ] Hover states with smooth transitions (150-300ms)
- [ ] Light mode: text contrast 4.5:1 minimum
- [ ] Focus states visible for keyboard navigation
- [ ] `prefers-reduced-motion` respected
- [ ] Responsive: 375px, 768px, 1024px, 1440px
- [ ] No content hidden behind fixed navbars
- [ ] No horizontal scroll on mobile
