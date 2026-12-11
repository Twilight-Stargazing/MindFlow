'''MindFlow - sơ đồ tư duy chạy offline (Python + pywebview).

Giao diện nằm hết trong ui/index.html. File này chỉ lo: cửa sổ (nhiều cửa sổ),
mở/lưu file .mmap, tự lưu + lịch sử phiên bản, thư mục đồng bộ, nhập XMind/MindMeister/
FreeMind/OPML, xuất OPML, lưu cài đặt, cảnh báo khi đóng lúc chưa lưu.
'''

import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time
import urllib.request
import webbrowser
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path
import webview
APP = 'MindFlow'
EXT = '.mmap'
FILTER = ('Sơ đồ MindFlow (*.mmap)', 'Tất cả (*.*)')
BASE = Path(getattr(sys, '_MEIPASS', Path(__file__).resolve().parent))
INDEX = str(BASE / 'ui' / 'index.html')
DATA = Path(os.environ.get('APPDATA') or Path.home() / '.config') / APP
SETTINGS = DATA / 'settings.json'
OP_KEYS = ('fx', 'gpu', 'rp', 'low', 'hist')
DEFAULTS = {'theme': 'system', 'bg1': None, 'bg2': None, 'recent': [], 'auto_update': True, 'skip_version': None, 'autosave': True, 'sync_dir': None, 'ram': False, 'op': {k: False for k in OP_KEYS}}
COLOR = re.compile('#[0-9a-fA-F]{6}')
LINK = re.compile('(?:https?://|mailto:)\\S+', re.I)
HIST = DATA / 'history'
KEEP = 30
IMPORT_FILTER = ('XMind, MindMeister, FreeMind, OPML (*.xmind;*.mind;*.mm;*.opml)', 'Tất cả (*.*)')
_lock = threading.Lock()
APIS = []
RUNNING = False

def load_settings():
    s = dict(DEFAULTS, recent=[])
    try:
        s.update({k: v for k, v in json.loads(SETTINGS.read_text(encoding='utf-8')).items() if k in DEFAULTS})
    except (OSError, ValueError, AttributeError):
        pass
    return s

def save_settings(s):
    with _lock:
        DATA.mkdir(parents=True, exist_ok=True)
        SETTINGS.write_text(json.dumps(s, ensure_ascii=False, indent=1), encoding='utf-8')

def wv_args(s):
    '''Cờ WebView2: bộ tĩnh cho app offline + các mục đang bật trong "Tối ưu".
    Phải đặt trước khi cửa sổ đầu tiên được tạo -> đổi mục trong Tối ưu cần mở lại app.'''

    a = ['--disable-background-networking', '--disable-breakpad', '--disable-domain-reliability', '--no-pings']
    op = s.get('op') if isinstance(s.get('op'), dict) else {}
    if s.get('ram'):
        a += [f for k, f in (('gpu', '--disable-gpu'), ('rp', '--renderer-process-limit=1'), ('low', '--enable-low-end-device-mode')) if op.get(k)]
    return ' '.join(a)

def read_doc(path):
    d = json.loads(Path(path).read_text(encoding='utf-8'))
    if not (isinstance(d, dict) and isinstance(d.get('root'), dict)):
        raise ValueError('không phải file sơ đồ MindFlow')
    return d

def write_doc(path, text):
    json.loads(text)
    p = Path(path)
    tmp = p.with_name(p.name + '.tmp')
    tmp.write_text(text, encoding='utf-8')
    os.replace(tmp, p)

def to_opml(doc):
    def walk(n, parent):
        o = ET.SubElement(parent, 'outline', text=str(n.get('t', '')))
        if n.get('note'):
            o.set('_note', str(n['note']))
        for c in n.get('c', []):
            walk(c, o)

    opml = ET.Element('opml', version='2.0')
    ET.SubElement(ET.SubElement(opml, 'head'), 'title').text = str(doc['root'].get('t', ''))
    walk(doc['root'], ET.SubElement(opml, 'body'))
    return '<?xml version="1.0" encoding="UTF-8"?>\n' + ET.tostring(opml, encoding='unicode')

def safe_name(s):
    return re.sub('[\\\\/:*?"<>|\\r\\n]+', ' ', s).strip()[:80] or 'So do'

_TK = ('title', 'text', 'name', 'topic', 'label', 'content')
_CK = ('children', 'ideas', 'nodes', 'topics', 'subtopics', 'items')

def _node(t, kids, note='', link=''):
    o = {'t': (t or '').strip() or 'Nhánh', 'c': kids}
    if note and note.strip():
        o['note'] = note.strip()[:5000]
    if link and LINK.fullmatch(link.strip()):
        o['link'] = link.strip()[:1000]
    return o

def _txt(v):
    if isinstance(v, str):
        return v
    if isinstance(v, dict):
        for k in ('plain', 'content', 'text'):
            if k in v:
                return _txt(v[k])
    return ''

def _from_json(d):
    '''XMind (content.json) và MindMeister (.mind): đi tìm nút gốc rồi đọc đệ quy.'''

    if isinstance(d, list):
        d = d[0] if d else None
    while isinstance(d, dict):
        if any((isinstance(d.get(k), str) for k in _TK)):
            break
        d = next((d[k] for k in ('rootTopic', 'root', 'map', 'mindmap', 'data') if isinstance(d.get(k), (dict, list))), None)
        if not isinstance(d, list):
            continue
        d = d[0] if d else None
    if not isinstance(d, dict):
        raise ValueError('không nhận ra cấu trúc sơ đồ trong file')
    def w(n):
        kids = next((n[k] for k in _CK if n.get(k)), [])
        if isinstance(kids, dict):
            kids = [x for v in kids.values() if isinstance(v, list) for x in v]
        link = next((n[k] for k in ('href', 'link', 'url') if isinstance(n.get(k), str)), '')
        return _node(next((n[k] for k in _TK if isinstance(n.get(k), str)), ''), [w(c) for c in kids if isinstance(c, dict)], _txt(n.get('notes') or n.get('note')), link)

    return w(d)

def _from_xmind_xml(root):
    '''XMind 8 (content.xml).'''

    top = root.find('{*}sheet/{*}topic')
    if top is None:
        raise ValueError('không thấy chủ đề trong file XMind')
    xl = '{http://www.w3.org/1999/xlink}href'
    def w(e):
        note = e.find('{*}notes/{*}plain')
        return _node(e.findtext('{*}title'), [w(c) for c in e.findall('{*}children/{*}topics/{*}topic')], ''.join(note.itertext()) if note is not None else '', e.get(xl, ''))

    return w(top)

def _from_freemind(m):
    top = m.find('node')
    if top is None:
        raise ValueError('không thấy nút nào trong file FreeMind')
    def rich(e, kind):
        r = e.find(f"richcontent[@TYPE='{kind}']")
        if r is not None:
            return ' '.join(''.join(r.itertext()).split())
        return ''

    def w(e):
        return _node(e.get('TEXT') or rich(e, 'NODE'), [w(c) for c in e.findall('node')], rich(e, 'NOTE'), e.get('LINK', ''))

    return w(top)

def _from_opml(r):
    outs = r.findall('body/outline')
    if not outs:
        raise ValueError('file OPML trống')
    def w(e):
        return _node(e.get('text') or e.get('title'), [w(c) for c in e.findall('outline')], e.get('_note') or e.get('note') or '')

    if len(outs) == 1:
        return w(outs[0])
    return _node(r.findtext('head/title') or 'Sơ đồ', [w(o) for o in outs])

def _zip_read(path, exact, any_json=False):
    '''Đọc 1 file bên trong .xmind/.mind (là file zip): ưu tiên tên trong `exact`, không có thì lấy file .json lớn nhất.'''

    with zipfile.ZipFile(path) as z:
        infos = {i.filename.lower(): i for i in z.infolist()}
        pick = next((infos[k] for e in exact for k in infos if k.endswith(e)), None)
        if not pick:
            if any_json:
                pick = max((i for k, i in infos.items() if k.endswith('.json')), key=(lambda i: i.file_size), default=None)
        if not pick:
            raise ValueError('không thấy dữ liệu sơ đồ trong file')
        if pick.file_size > 67108864:
            raise ValueError('file quá lớn')
        return pick.filename, z.read(pick)
    None

def import_doc(path):
    '''Đọc .xmind / .mind / .mm / .opml thành doc MindFlow (chưa có id: giao diện tự đánh). Lỗi thì ném ValueError/OSError.'''

    ext = Path(path).suffix.lower()
    if ext == '.xmind':
        name, raw = _zip_read(path, ('content.json', 'content.xml'))
        tree = _from_json(json.loads(raw.decode('utf-8-sig'))) if name.lower().endswith('.json') else _from_xmind_xml(ET.fromstring(raw))
    elif ext == '.mind':
        raw = _zip_read(path, ('map.json',), True)[1] if zipfile.is_zipfile(path) else Path(path).read_bytes()
        tree = _from_json(json.loads(raw.decode('utf-8-sig')))
    elif ext == '.mm':
        tree = _from_freemind(ET.parse(path).getroot())
    elif ext == '.opml':
        tree = _from_opml(ET.parse(path).getroot())
    else:
        raise ValueError('định dạng này chưa hỗ trợ')
    for i, c in enumerate(tree['c']):
        c['s'] = -1 if i % 2 else 1
    return {'v': 1, 'root': tree, 'dirty': True}

def _hist_dir(path):
    return HIST / hashlib.sha1(os.path.normcase(os.path.abspath(path)).encode('utf-8')).hexdigest()[:10]

def snapshot(path, text, force=False):
    '''Thêm `text` vào lịch sử của `path`. Bỏ qua nếu trùng bản mới nhất; tự động lưu chỉ ghi tối đa 1 bản/phút.
    Lỗi ghi lịch sử không được làm hỏng việc lưu file nên chỉ im lặng bỏ qua.'''

    d = _hist_dir(path)
    try:
        d.mkdir(parents=True, exist_ok=True)
        last = max(d.glob('*.mmap'), default=None)
        if last and last.read_text(encoding='utf-8') == text:
            return
        if last and not force and time.time() - int(last.stem) / 1000000000.0 < 60:
            return
        (d / f'{time.time_ns()}.mmap').write_text(text, encoding='utf-8')
        for old in sorted(d.glob('*.mmap'))[:-KEEP]:
            old.unlink()
    except (OSError, ValueError):
        return

def _snap_disk(path):
    '''Giữ lại nội dung file đang có trên đĩa (khi mở file, hoặc trước khi ghi đè bản đã bị sửa ở nơi khác).'''

    try:
        snapshot(path, Path(path).read_text(encoding='utf-8'), True)
    except OSError:
        pass

def detect_sync_dir():
    '''Tìm thư mục OneDrive / Google Drive đã cài trên máy, trả về <thư mục>\\MindFlow (hoặc None).'''

    h = Path.home()
    cands = [os.environ.get(k) for k in ('OneDriveConsumer', 'OneDrive', 'OneDriveCommercial')]
    cands += [h / 'OneDrive', h / 'Google Drive', h / 'My Drive']
    cands += [f'{c}:\\{n}' for c in 'GHDEFIJKLMNOPQRSTUVWXYZ' for n in ('My Drive', 'Drive của tôi')]
    return next((str(Path(c) / APP) for c in cands if c and os.path.isdir(c)), None)

def _file_info(p):
    try:
        return {'path': str(p), 'name': Path(p).stem, 'dir': str(Path(p).parent), 'mtime': os.path.getmtime(p)}
    except OSError:
        return

def system_dark():
    try:
        import winreg
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, 'Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize') as k:
            return winreg.QueryValueEx(k, 'AppsUseLightTheme')[0] == 0
    except Exception:
        return False

def is_dark(s):
    return s['theme'] == 'dark' or s['theme'] == 'system' and system_dark()

def _bg():
    if is_dark(load_settings()):
        return '#202020'
    return '#F3F3F3'

def titlebar(w, dark):
    '''Thanh tiêu đề tối cho khớp giao diện (Win 10 2004+ và Win 11). Lỗi thì bỏ qua.'''

    try:
        import ctypes
        hwnd = w.native.Handle.ToInt64()
        v = ctypes.c_int(1 if dark else 0)
        ctypes.windll.dwmapi.DwmSetWindowAttribute(ctypes.c_void_p(hwnd), 20, ctypes.byref(v), 4)
    except Exception:
        pass

_ICONS = {}

def window_icon(w):
    '''Đặt icon app lên thanh tiêu đề + taskbar (pywebview không tự lấy icon từ exe). Lỗi thì bỏ qua.'''

    try:
        import ctypes
        u = ctypes.windll.user32
        u.LoadImageW.restype = ctypes.c_void_p
        u.SendMessageW.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_size_t, ctypes.c_void_p]
        if not _ICONS:
            for kind, metric in ((0, 49), (1, 11)):
                n = u.GetSystemMetrics(metric)
                _ICONS[kind] = u.LoadImageW(None, str(BASE / 'app.ico'), 1, n, n, 16)
        hwnd = w.native.Handle.ToInt64()
        for kind, h in _ICONS.items():
            if h:
                u.SendMessageW(hwnd, 128, kind, h)
    except Exception:
        pass

def _msgbox(text, yes_no=False):
    '''Trả về True nếu bấm Yes. Không dùng API của pywebview nên không phụ thuộc phiên bản.'''

    try:
        import ctypes
        flags = 262144 | (292 if yes_no else 48)
        return ctypes.windll.user32.MessageBoxW(0, text, APP, flags) == 6
    except Exception:
        return True

def create_shortcut():
    '''Tạo MindFlow.lnk ngoài màn hình nền, trỏ tới MindFlow.exe đang chạy (PowerShell có sẵn trong Windows).'''

    if not getattr(sys, 'frozen', False):
        return {'ok': False, 'error': 'Chỉ tạo được khi chạy MindFlow.exe (bản đã build/cài), không phải khi chạy bằng python.'}
    ps = "$p=Join-Path ([Environment]::GetFolderPath('Desktop')) ($env:MF_NAME+'.lnk');$s=(New-Object -ComObject WScript.Shell).CreateShortcut($p);$s.TargetPath=$env:MF_EXE;$s.WorkingDirectory=Split-Path $env:MF_EXE;$s.IconLocation=$env:MF_EXE+',0';$s.Save()"
    try:
        r = subprocess.run(['powershell', '-NoProfile', '-NonInteractive', '-Command', ps], env=dict(os.environ, MF_NAME=APP, MF_EXE=sys.executable), capture_output=True, timeout=20, creationflags=134217728)
    except (OSError, subprocess.SubprocessError) as e:
        return {'ok': False, 'error': f'Không tạo được shortcut: {e}'}
    if r.returncode == 0:
        return {'ok': True}
    return {'ok': False, 'error': 'Không tạo được shortcut.'}

def _dlg(kind):
    fd = getattr(webview, 'FileDialog', None)
    if fd:
        return getattr(fd, kind)
    return getattr(webview, kind + '_DIALOG')

def _broadcast(js, skip=None, home_only=False):
    if not RUNNING:
        return
    for w in list(webview.windows):
        if not w is skip:
            if home_only:
                if not any((a._role == 'home' and a._w is w for a in APIS)):
                    continue
        try:
            w.evaluate_js(js)
        except Exception:
            continue

def _remember(path):
    s = load_settings()
    p = str(Path(path))
    s['recent'] = [p] + [r for r in s['recent'] if os.path.normcase(r) != os.path.normcase(p)][:9]
    save_settings(s)
    _broadcast('window.onRecent&&onRecent()', home_only=True)

GITHUB_REPO = 'Twilight-Stargazing/MindFlow'
UA = f'{APP}-updater'
PENDING = None

def _read_version():
    '''Đọc version.txt (cạnh main.py; trong exe thì build phải có --add-data "version.txt;.").'''

    try:
        return (BASE / 'version.txt').read_text(encoding='utf-8-sig').strip().lstrip('vV') or None
    except OSError:
        return

VERSION = _read_version()

def _ver(s):
    """'v1.2' -> (1, 2, 0). Không hiểu được thì trả None."""

    m = re.match('\\s*[vV]?(\\d+(?:\\.\\d+){0,2})', str(s))
    if m:
        return tuple((int(x) for x in (m.group(1).split('.') + ['0', '0'])[:3]))

def check_update():
    '''Hỏi GitHub bản mới nhất. Trả dict nếu có bản MỚI HƠN, None nếu đang là bản mới nhất.
    Lỗi mạng/GitHub thì ném ngoại lệ (người gọi tự quyết định im lặng hay báo).'''

    cur = _ver(VERSION)
    if not cur:
        raise RuntimeError('không đọc được số phiên bản của app')
    req = urllib.request.Request(f'https://api.github.com/repos/{GITHUB_REPO}/releases/latest', headers={'User-Agent': UA, 'Accept': 'application/vnd.github+json'})
    with urllib.request.urlopen(req, timeout=8) as r:
        rel = json.load(r)
    new = _ver(rel.get('tag_name', ''))
    if not new or new <= cur:
        return
    exes = [a for a in rel.get('assets') or [] if str(a.get('name', '')).lower().endswith('.exe')]
    exes.sort(key=(lambda a: 'setup' not in a['name'].lower()))
    if not exes:
        return
    a = exes[0]
    return {'version': '.'.join(map(str, new)), 'major': new[0] > cur[0], 'notes': (rel.get('body') or '').strip(), 'name': a['name'], 'url': a.get('browser_download_url', ''), 'size': a.get('size') or 0}

def install_update(info):
    """Tải bộ cài rồi chạy nó (tự cài đè, mở lại app) và đóng app này. Lỗi thì trả {'ok': False, 'error': ...}."""

    if not info:
        return {'ok': False, 'error': 'Chưa có thông tin bản cập nhật.'}
    if any((a._dirty for a in APIS)):
        return {'ok': False, 'error': 'Hãy lưu các sơ đồ đang mở rồi cập nhật lại.'}
    if not info['url'].lower().startswith(f'https://github.com/{GITHUB_REPO}/releases/download/'.lower()):
        return {'ok': False, 'error': 'Địa chỉ tải không hợp lệ.'}
    folder = DATA / 'update'
    dest = folder / Path(info['name']).name
    try:
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir(parents=True, exist_ok=True)
        req = urllib.request.Request(info['url'], headers={'User-Agent': UA})
        with urllib.request.urlopen(req, timeout=30) as r:
            with open(dest, 'wb') as f:
                shutil.copyfileobj(r, f)
        if info['size'] and dest.stat().st_size != info['size']:
            raise OSError('file tải về bị thiếu, hãy thử lại')
        subprocess.Popen([str(dest), '/SILENT', '/CLOSEAPPLICATIONS', '/RELAUNCH=1'])
    except Exception as e:
        return {'ok': False, 'error': f'Không cập nhật được: {e}'}
    for w in list(webview.windows):
        try:
            w.destroy()
        except Exception:
            continue
    return {'ok': True}

def _skip(version):
    s = load_settings()
    s['skip_version'] = str(version)
    save_settings(s)

TOAST_JS = '\n(function (d) {\n  var old = document.getElementById(\'mf-update\');\n  if (old) old.remove();\n  var box = document.createElement(\'div\');\n  box.id = \'mf-update\';\n  box.style.cssText = \'position:fixed;right:16px;bottom:16px;z-index:2147483647;width:300px;padding:14px 16px;\' +\n    \'border-radius:8px;font:14px/1.4 "Segoe UI",sans-serif;box-shadow:0 6px 24px rgba(0,0,0,.35);border:1px solid \' +\n    (d.dark ? \'#444;background:#2b2b2b;color:#f3f3f3\' : \'#d0d0d0;background:#fff;color:#202020\');\n  var msg = document.createElement(\'div\');\n  msg.textContent = \'Có MindFlow \' + d.version + \' mới.\';\n  msg.style.marginBottom = \'10px\';\n  var row = document.createElement(\'div\');\n  row.style.cssText = \'display:flex;gap:8px;justify-content:flex-end\';\n  function btn(label, primary, fn) {\n    var b = document.createElement(\'button\');\n    b.textContent = label;\n    b.style.cssText = \'padding:5px 14px;border-radius:5px;font:inherit;cursor:pointer;border:1px solid \' +\n      (primary ? \'#0067c0;background:#0067c0;color:#fff\' : (d.dark ? \'#555;background:transparent;color:#f3f3f3\' : \'#bbb;background:transparent;color:#202020\'));\n    b.onclick = fn;\n    row.appendChild(b);\n    return b;\n  }\n  var go = btn(\'Cập nhật ngay\', true, function () {\n    go.disabled = later.disabled = true;\n    msg.textContent = \'Đang tải bản cập nhật…\';\n    window.pywebview.api.start_update().then(function (r) {\n      if (r && !r.ok) { msg.textContent = r.error; go.disabled = later.disabled = false; }\n    });\n  });\n  var later = btn(\'Để sau\', false, function () {\n    window.pywebview.api.dismiss_update(d.version);\n    box.remove();\n  });\n  box.appendChild(msg);\n  box.appendChild(row);\n  document.body.appendChild(box);\n})(__DATA__);\n'

def _update_worker():
    """Chạy nền 1 lần khi mở app: hỏi GitHub, có bản mới thì báo.
    Bản lớn (số đầu tăng: 2.0, 3.0...): luôn hiện cửa sổ hỏi, kể cả khi tắt tự dò.
    Bản nhỏ (1.2, 1.3...): chỉ báo ở góc màn hình khi 'auto_update' đang bật."""

    global PENDING
    time.sleep(4)
    try:
        info = check_update()
    except Exception:
        return
    s = load_settings()
    if not info or info['version'] == s['skip_version']:
        return None
    PENDING = info
    if info['major']:
        notes = info['notes'][:600]
        text = f'Đã có MindFlow {info['version']} (bạn đang dùng {VERSION}).\n\n' + (notes + '\n\n' if notes else '') + 'Cập nhật ngay bây giờ?'
        if _msgbox(text, yes_no=True):
            r = install_update(info)
            if not r['ok']:
                _msgbox(r['error'])
                return
            return
        _skip(info['version'])
        return
    if s['auto_update']:
        ws = list(webview.windows)
        if ws:
            try:
                ws[0].evaluate_js(TOAST_JS.replace('__DATA__', json.dumps({'version': info['version'], 'dark': is_dark(s)})))
            except Exception:
                return

class Api:
    '''Mỗi cửa sổ có 1 Api riêng. Thuộc tính bắt đầu bằng _ để pywebview không đưa sang JS.'''

    def __init__(self, role, doc=None, path=None):
        self._role, self._doc, self._path = role, doc, path
        self._dirty = False
        self._w = None
        self._mtime = self._last = None
        if path:
            self._stamp()

    def _stamp(self, text=None):
        try:
            self._mtime = os.path.getmtime(self._path)
            self._last = Path(self._path).read_text(encoding='utf-8') if text is None else text
        except OSError:
            self._mtime = self._last = None

    def _outside(self):
        '''True nếu file trên đĩa đã bị đổi so với lần app đọc/ghi gần nhất (vd. máy khác sửa qua OneDrive).'''

        try:
            if abs(os.path.getmtime(self._path) - (self._mtime or 0)) <= 1 or not self._mtime:
                return False
        except OSError:
            return False
        return Path(self._path).read_text(encoding='utf-8') != self._last

    def _closing(self):
        dirty = any((a._dirty for a in APIS)) if self._role == 'home' else self._dirty
        if dirty:
            if not _msgbox('Có thay đổi chưa lưu sẽ bị mất. Vẫn đóng?', yes_no=True):
                return False
            return
        return

    def init(self):
        return {'role': self._role, 'doc': self._doc, 'path': self._path, 'settings': load_settings(), 'version': VERSION}

    def set_state(self, dirty, name):
        self._dirty = bool(dirty)
        if self._w:
            if self._role == 'map':
                self._w.set_title(f'{name or 'Sơ đồ mới'}{'*' if dirty else ''} - {APP}')

    def new_map(self, doc):
        _open_map(doc)

    def open_file(self, path=None):
        if not path:
            r = self._w.create_file_dialog(_dlg('OPEN'), file_types=FILTER)
            if not r:
                return {'ok': False}
            path = r[0]
        return _open_path(path)

    def save(self, text, save_as=False):
        try:
            name = json.loads(text)['root'].get('t', '')
            path = self._path
            if save_as or not path:
                r = self._w.create_file_dialog(_dlg('SAVE'), directory=load_settings()['sync_dir'] or '', save_filename=safe_name(name) + EXT, file_types=FILTER)
                if not r:
                    return {'ok': False}
                path = r if isinstance(r, str) else r[0]
                if not path.lower().endswith(EXT):
                    path += EXT
            elif self._outside():
                if not _msgbox('File này vừa bị thay đổi ở nơi khác (có thể từ máy khác qua OneDrive/Google Drive).\n\nGhi đè bằng bản đang mở? Bản kia vẫn được giữ trong Lịch sử phiên bản.', yes_no=True):
                    return {'ok': False}
                _snap_disk(path)
            write_doc(path, text)
        except (OSError, ValueError, KeyError) as e:
            return {'ok': False, 'error': f'Không lưu được: {e}'}
        self._path = path
        self._stamp(text)
        snapshot(path, text, True)
        _remember(path)
        return {'ok': True, 'path': path}

    def autosave(self, text):
        '''Tự lưu vào đúng file đang mở (sơ đồ chưa có file thì bỏ qua). Không ghi đè nếu file bị sửa ở nơi khác.'''

        if not self._path:
            return {'ok': False}
        if self._outside():
            return {'ok': False, 'conflict': True}
        try:
            write_doc(self._path, text)
        except (OSError, ValueError) as e:
            return {'ok': False, 'error': f'Không tự lưu được: {e}'}
        self._stamp(text)
        snapshot(self._path, text)
        return {'ok': True}

    def history(self):
        if not self._path:
            return []
        out = [{'name': f.name, 'time': int(f.stem) / 1000000000.0, 'size': f.stat().st_size} for f in _hist_dir(self._path).glob('*.mmap')]
        return sorted(out, key=(lambda x: -x['time']))

    def restore(self, name):
        try:
            text = (_hist_dir(self._path) / Path(name).name).read_text(encoding='utf-8')
            if not isinstance(json.loads(text).get('root'), dict):
                raise ValueError('bản lưu bị hỏng')
        except (OSError, ValueError, AttributeError, TypeError) as e:
            return {'ok': False, 'error': f'Không khôi phục được: {e}'}
        return {'ok': True, 'text': text}

    def import_file(self):
        r = self._w.create_file_dialog(_dlg('OPEN'), file_types=IMPORT_FILTER)
        if not r:
            return {'ok': False}
        try:
            doc = import_doc(r[0])
        except (OSError, ValueError, KeyError, zipfile.BadZipFile, ET.ParseError, RecursionError) as e:
            return {'ok': False, 'error': f'Không nhập được file: {e}'}
        _open_map(doc)
        return {'ok': True}

    def open_link(self, url):
        if not (isinstance(url, str) and LINK.fullmatch(url)):
            return {'ok': False, 'error': 'Liên kết không hợp lệ.'}
        webbrowser.open(url)
        return {'ok': True}

    def _set_sync(self, p):
        s = load_settings()
        try:
            if p:
                Path(p).mkdir(parents=True, exist_ok=True)
        except OSError as e:
            return {'ok': False, 'error': f'Không dùng được thư mục này: {e}'}
        s['sync_dir'] = str(Path(p)) if p else None
        save_settings(s)
        _broadcast(f'applySettings({json.dumps({'sync_dir': s['sync_dir']})})', skip=self._w)
        return {'ok': True, 'sync_dir': s['sync_dir']}

    def choose_sync_dir(self):
        r = self._w.create_file_dialog(_dlg('FOLDER'))
        if r:
            return self._set_sync(r if isinstance(r, str) else r[0])
        return {'ok': False}

    def find_sync_dir(self):
        d = detect_sync_dir()
        if d:
            return self._set_sync(d)
        return {'ok': False, 'error': 'Không thấy OneDrive hay Google Drive trên máy. Hãy bấm "Chọn…" để chỉ một thư mục.'}

    def clear_sync_dir(self):
        return self._set_sync(None)

    def list_sync(self):
        d = load_settings()['sync_dir']
        try:
            out = [i for i in map(_file_info, Path(d).glob('*' + EXT)) if i] if d else []
        except OSError:
            return []
        return sorted(out, key=(lambda x: -x['mtime']))[:50]

    def export_opml(self, text):
        try:
            doc = json.loads(text)
            r = self._w.create_file_dialog(_dlg('SAVE'), save_filename=safe_name(doc['root'].get('t', '')) + '.opml', file_types=('OPML (*.opml)', 'Tất cả (*.*)'))
            if not r:
                return {'ok': False}
            path = r if isinstance(r, str) else r[0]
            Path(path).write_text(to_opml(doc), encoding='utf-8')
        except (OSError, ValueError, KeyError) as e:
            return {'ok': False, 'error': f'Không xuất được: {e}'}
        return {'ok': True, 'path': path}

    def set_settings(self, s, dark=False):
        cur = load_settings()
        if s.get('theme') in ('system', 'light', 'dark'):
            cur['theme'] = s['theme']
        for k in ('bg1', 'bg2'):
            v = s.get(k)
            cur[k] = v if isinstance(v, str) and COLOR.fullmatch(v) else None
        for k in ('auto_update', 'autosave', 'ram'):
            if isinstance(s.get(k), bool):
                cur[k] = s[k]
        if isinstance(s.get('op'), dict):
            cur['op'] = {k: bool(s['op'].get(k)) for k in OP_KEYS}
        save_settings(cur)
        for w in list(webview.windows):
            titlebar(w, bool(dark))
        out = {k: cur[k] for k in ('theme', 'bg1', 'bg2', 'auto_update', 'autosave', 'ram', 'op')}
        _broadcast(f'applySettings({json.dumps(out)})', skip=self._w)

    def check_update_now(self):
        """Nút 'Kiểm tra cập nhật' trong Cài đặt (nếu có) gọi hàm này."""

        global PENDING
        try:
            info = check_update()
        except Exception as e:
            return {'ok': False, 'error': f'Không kiểm tra được cập nhật: {e}'}
        PENDING = info
        return {'ok': True, 'current': VERSION, 'available': bool(info), 'version': info['version'] if info else None, 'notes': info['notes'] if info else ''}

    def start_update(self):
        return install_update(PENDING)

    def dismiss_update(self, version):
        _skip(version)

    def create_shortcut(self):
        return create_shortcut()

    def get_recent(self):
        return [i for i in map(_file_info, load_settings()['recent']) if i]


def _make_window(api, w, h, min_size):
    win = webview.create_window(APP, INDEX, js_api=api, width=w, height=h, min_size=min_size, background_color=_bg())
    api._w = win
    APIS.append(api)
    win.events.closing += api._closing
    win.events.closed += lambda: APIS.remove(api) if api in APIS else None
    win.events.shown += lambda: titlebar(win, is_dark(load_settings()))
    win.events.shown += lambda: window_icon(win)
    return win

def _open_map(doc, path=None):
    _make_window(Api('map', doc, path), 1180, 760, (720, 460))

def _open_path(path):
    key = os.path.normcase(os.path.abspath(path))
    for a in APIS:
        if not a._path:
            continue
        if not os.path.normcase(os.path.abspath(a._path)) == key:
            continue
        try:
            a._w.restore()
        except Exception:
            pass
        return {'ok': True}
    try:
        doc = read_doc(path)
    except (OSError, ValueError) as e:
        return {'ok': False, 'error': f'Không mở được file: {e}'}
    _snap_disk(path)
    _open_map(doc, path)
    _remember(path)
    return {'ok': True}

def _ready():
    global RUNNING
    RUNNING = True
    threading.Thread(target=_update_worker, daemon=True).start()

def main():
    os.environ.setdefault('WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS', wv_args(load_settings()))
    files = [a for a in sys.argv[1:] if a.lower().endswith(EXT) if os.path.isfile(a)]
    for f in files:
        r = _open_path(f)
        if r['ok']:
            continue
        _msgbox(r['error'])
    if not APIS:
        _make_window(Api('home'), 1040, 700, (780, 500))
    try:
        webview.start(_ready, gui='edgechromium')
    except Exception as e:
        _msgbox(f'Không khởi động được cửa sổ.\n\nNếu máy chưa có WebView2 Runtime, cài từ:\nhttps://go.microsoft.com/fwlink/p/?LinkId=2124703\n\n{e}')
        return

if __name__ == '__main__':
    main()
# WARNING: Decompyle incomplete
