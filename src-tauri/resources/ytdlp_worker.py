# Nava yt-dlp warm worker: imports yt_dlp once and keeps one YoutubeDL per (proxy, cookies, format)
# so the player JS, challenge solutions and HTTP connections stay warm between tracks.
# Protocol: one JSON request per stdin line, one JSON reply per stdout line (matched by "id").
# Cookies arrive in the request and live only in memory (never written to disk). Nothing is logged.
import hashlib
import http.cookiejar
import json
import os
import sys
import threading
import time

import yt_dlp

# Windows: a thread blocked reading the stdin pipe makes child processes (deno) hang at spawn because they
# inherit that handle. Keep private copies of the pipes and give fds 0/1 to NUL for every child.
_in = os.fdopen(os.dup(0), 'r', encoding='utf-8')
_stdout = os.fdopen(os.dup(1), 'w', encoding='utf-8')
_nul = os.open(os.devnull, os.O_RDWR)
os.dup2(_nul, 0)
os.dup2(_nul, 1)
sys.stdout = open(os.devnull, 'w')
if os.name == 'nt':  # subprocess reads the Win32 std handles, not fds 0/1
    import ctypes
    import msvcrt
    ctypes.windll.kernel32.SetStdHandle(-10, msvcrt.get_osfhandle(_nul))
    ctypes.windll.kernel32.SetStdHandle(-11, msvcrt.get_osfhandle(_nul))
_out = threading.Lock()
_active = {}  # request id -> start time
_active_lock = threading.Lock()
_last = [time.time()]
IDLE_EXIT = 1800  # quit after 30 idle minutes (Nava re-warms it on window focus / the next request)
HUNG = 75  # a request this old is abandoned (Nava gives up after 14 s): restart instead of spinning forever
_pool = {}
_pool_lock = threading.Lock()
# Player JS and its parsed functions are shared by every YoutubeDL instance (each lane / cookie set / format
# has its own instance), so a new instance does not download and parse the player again.
_shared_code = {}
_shared_player = {}


class _Quiet:
    def debug(self, msg):
        pass

    info = warning = debug

    def error(self, msg):
        pass


def _send(obj):
    line = json.dumps(obj)
    with _out:
        _stdout.write(line + '\n')
        _stdout.flush()


def _ydl(req):
    ck = req.get('cookies') or ''
    ea = json.dumps(req.get('extractor_args') or {}, sort_keys=True)
    key = (req.get('proxy') or '', hashlib.sha1(ck.encode()).hexdigest() if ck else '', req.get('format') or '', ea)
    with _pool_lock:
        free = _pool.setdefault(key, [])
        if free:
            return key, free.pop()
    opts = {
        'quiet': True, 'no_warnings': True, 'noprogress': True, 'logger': _Quiet(),
        'format': req.get('format') or 'bestaudio/best', 'noplaylist': True, 'skip_download': True,
        'socket_timeout': 10,
    }
    if req.get('proxy'):
        opts['proxy'] = req['proxy']
    # Audio only, straight from the player response: no DASH / HLS manifest requests (Nava only plays http formats).
    ea_opts = json.loads(json.dumps(req.get('extractor_args') or {}))
    yt = ea_opts.setdefault('youtube', {})
    yt.setdefault('skip', ['dash', 'hls'])
    opts['extractor_args'] = ea_opts
    rt = {}
    for k, v in (req.get('runtimes') or {}).items():
        rt[k] = {'path': v}
    if rt:
        opts['js_runtimes'] = rt
    y = yt_dlp.YoutubeDL(opts)
    try:
        ie = y.get_info_extractor('Youtube')
        ie._code_cache = _shared_code
        ie._player_cache = _shared_player
    except Exception:  # noqa: BLE001 (older / newer yt-dlp: just stay per instance)
        pass
    if ck:
        exp = int(time.time()) + 30 * 86400
        for part in ck.split(';'):
            if '=' not in part:
                continue
            n, v = part.strip().split('=', 1)
            y.cookiejar.set_cookie(http.cookiejar.Cookie(
                0, n, v, None, False, '.youtube.com', True, True, '/', True, True, exp, False, None, None, {}))
    return key, y


def _release(key, y):
    with _pool_lock:
        free = _pool.setdefault(key, [])
        if len(free) < 3:  # keep a few warm instances per (proxy, cookies, format)
            free.append(y)


def _watchdog():
    while True:
        time.sleep(5)
        now = time.time()
        with _active_lock:
            hung = any(now - t > HUNG for t in _active.values())
            busy = list(_active)
        if hung:
            for r in busy:
                _send({'id': r, 'ok': False, 'error': 'worker restarted (stuck extraction)'})
            os._exit(3)
        if not busy and now - _last[0] > IDLE_EXIT:
            os._exit(0)


def _handle(req):
    rid = req.get('id')
    with _active_lock:
        _active[rid] = time.time()
        _last[0] = time.time()
    try:
        key, y = _ydl(req)
        try:
            info = y.extract_info('https://music.youtube.com/watch?v=' + req['video'], download=False)
        finally:
            _release(key, y)
        f = info
        if info.get('requested_formats'):
            f = info['requested_formats'][0]
        _send({'id': rid, 'ok': True, 'url': f.get('url'), 'ext': f.get('ext'), 'format_id': f.get('format_id'),
               'filesize': f.get('filesize') or f.get('filesize_approx'), 'headers': f.get('http_headers') or {}})
    except Exception as e:  # noqa: BLE001
        msg = str(e).strip().splitlines()
        _send({'id': rid, 'ok': False, 'error': msg[-1] if msg else type(e).__name__})
    finally:
        with _active_lock:
            _active.pop(rid, None)
            _last[0] = time.time()


def main():
    _send({'id': 0, 'ok': True, 'ready': yt_dlp.version.__version__})
    threading.Thread(target=_watchdog, daemon=True).start()
    for line in _in:
        line = line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
        except ValueError:
            continue
        threading.Thread(target=_handle, args=(req,), daemon=True).start()


if __name__ == '__main__':
    main()
