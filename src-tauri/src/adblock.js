// Nava web-mode ad blocker: prunes ad payloads, blocks ad requests,
// clicks skip buttons instantly and fast-forwards/mutes unskippable ads.
(() => {
  if (window.__navaAdblock) return;
  window.__navaAdblock = true;

  const AD_RE = /(doubleclick\.net|googlesyndication\.com|googleadservices\.com|adservice\.google|google-analytics\.com|\/pagead\/|\/ptracking|\/api\/stats\/ads|\/api\/stats\/qoe\?.*adformat|\/get_midroll_|\/pcs\/activeview|\/youtubei\/v1\/log_event|ad_break)/i;
  const AD_KEYS = ['adPlacements', 'playerAds', 'adSlots', 'adBreakHeartbeatParams', 'adSafetyReason'];

  const prune = (o) => {
    try {
      if (!o || typeof o !== 'object') return o;
      for (const k of AD_KEYS) if (k in o) delete o[k];
      if (o.playerResponse && typeof o.playerResponse === 'object') prune(o.playerResponse);
    } catch (_) {}
    return o;
  };

  const origParse = JSON.parse;
  JSON.parse = function () {
    return prune(origParse.apply(this, arguments));
  };

  const origFetch = window.fetch;
  window.fetch = function (input, init) {
    const url = typeof input === 'string' ? input : (input && input.url) || '';
    if (AD_RE.test(url)) return Promise.resolve(new Response('', { status: 204 }));
    const p = origFetch.apply(this, arguments);
    if (!/\/youtubei\/v1\/(player|next)/.test(url)) return p;
    return p.then(async (r) => {
      try {
        const txt = await r.clone().text();
        const data = prune(origParse(txt));
        return new Response(JSON.stringify(data), { status: r.status, statusText: r.statusText, headers: r.headers });
      } catch (_) {
        return r;
      }
    });
  };

  const xo = XMLHttpRequest.prototype.open;
  const xs = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.open = function (m, u) {
    this.__navaBlock = AD_RE.test(String(u));
    return xo.apply(this, arguments);
  };
  XMLHttpRequest.prototype.send = function () {
    if (this.__navaBlock) {
      try { this.abort(); } catch (_) {}
      return;
    }
    return xs.apply(this, arguments);
  };

  let skipped = 0;
  const SKIP_SEL = [
    '.ytp-ad-skip-button', '.ytp-ad-skip-button-modern', '.ytp-skip-ad-button',
    '.ytp-ad-skip-button-slot button', 'button.ytp-ad-skip-button-container',
    '.videoAdUiSkipButton', '[id^="skip-button"] button', 'button[class*="skip-ad"]'
  ].join(',');
  const OVERLAY_SEL = [
    '.ytp-ad-overlay-container', '.ytp-ad-overlay-slot', 'ytmusic-mealbar-promo-renderer',
    'ytmusic-statement-banner-renderer', '.ytp-ad-image-overlay', '#player-ads', 'ytd-ad-slot-renderer'
  ].join(',');

  const tick = () => {
    try {
      document.querySelectorAll(SKIP_SEL).forEach((b) => { b.click(); skipped++; });
      const player = document.querySelector('.html5-video-player, #movie_player');
      const ad = !!player && (player.classList.contains('ad-showing') || player.classList.contains('ad-interrupting'));
      const v = document.querySelector('video');
      if (v) {
        if (ad) {
          if (!v.dataset.navaAd) { v.dataset.navaAd = '1'; v.dataset.navaWasMuted = v.muted ? '1' : '0'; skipped++; }
          v.muted = true;
          if (isFinite(v.duration) && v.duration > 0 && v.currentTime < v.duration - 0.2) v.currentTime = v.duration - 0.1;
          try { v.playbackRate = 16; } catch (_) {}
        } else if (v.dataset.navaAd) {
          v.muted = v.dataset.navaWasMuted === '1';
          try { v.playbackRate = 1; } catch (_) {}
          delete v.dataset.navaAd;
        }
      }
      document.querySelectorAll(OVERLAY_SEL).forEach((e) => e.remove());
      window.__navaSkippedAds = skipped;
    } catch (_) {}
  };

  let queued = false;
  const schedule = () => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => { queued = false; tick(); });
  };
  setInterval(tick, 250);
  const start = () => {
    try {
      new MutationObserver(schedule).observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ['class'] });
    } catch (_) {}
  };
  if (document.documentElement) start(); else document.addEventListener('DOMContentLoaded', start);
})();
