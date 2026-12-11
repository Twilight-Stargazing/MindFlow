"""Test phần Python mới của bản 2.0: nhập XMind/MindMeister/FreeMind/OPML, lịch sử phiên bản, xuất OPML.
Chạy: python tests/test_v2.py (không cần cài pywebview)."""
import json, sys, tempfile, time, types, zipfile
from pathlib import Path

sys.modules['webview'] = types.ModuleType('webview')  # main.py import webview nhưng các hàm này không dùng tới
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import main

tmp = Path(tempfile.mkdtemp())
main.HIST = tmp / 'history'


def kids(n): return [c['t'] for c in n['c']]


# XMind Zen (content.json)
zen = [{'rootTopic': {'title': 'Gốc', 'children': {'attached': [
    {'title': 'A', 'notes': {'plain': {'content': 'ghi chú A'}}, 'href': 'https://example.com',
     'children': {'attached': [{'title': 'A1'}]}}, {'title': 'B', 'href': 'xmind:#abc'}]}}}]
p = tmp / 'zen.xmind'
with zipfile.ZipFile(p, 'w') as z:
    z.writestr('content.json', json.dumps(zen)); z.writestr('content.xml', '<x/>')
d = main.import_doc(p)['root']
assert d['t'] == 'Gốc' and kids(d) == ['A', 'B'] and kids(d['c'][0]) == ['A1']
assert d['c'][0]['note'] == 'ghi chú A' and d['c'][0]['link'] == 'https://example.com'
assert 'link' not in d['c'][1]            # liên kết nội bộ xmind: bị bỏ
assert [c['s'] for c in d['c']] == [1, -1] and main.import_doc(p)['dirty']

# XMind 8 (content.xml)
xml = ('<xmap-content xmlns="urn:xmind:xmap:xmlns:content:2.0"><sheet><topic><title>Gốc</title><children><topics type="attached">'
       '<topic><title>X</title><notes><plain>nốt</plain></notes></topic></topics></children></topic></sheet></xmap-content>')
p = tmp / 'old.xmind'
with zipfile.ZipFile(p, 'w') as z: z.writestr('content.xml', xml)
d = main.import_doc(p)['root']
assert kids(d) == ['X'] and d['c'][0]['note'] == 'nốt'

# MindMeister .mind (zip chứa json) và JSON trần
p = tmp / 'a.mind'
with zipfile.ZipFile(p, 'w') as z: z.writestr('map.json', json.dumps({'root': {'title': 'M', 'children': [{'title': 'm1', 'note': 'n'}]}}))
d = main.import_doc(p)['root']
assert d['t'] == 'M' and kids(d) == ['m1'] and d['c'][0]['note'] == 'n'
(tmp / 'b.mind').write_text(json.dumps({'ideas': [], 'title': 'T'}), encoding='utf-8')
assert main.import_doc(tmp / 'b.mind')['root']['t'] == 'T'

# FreeMind + OPML
(tmp / 'f.mm').write_text('<map><node TEXT="R" LINK="https://a.vn"><node TEXT="k1"/><node><richcontent TYPE="NODE"><html><body><p>k2</p></body></html></richcontent></node></node></map>', encoding='utf-8')
d = main.import_doc(tmp / 'f.mm')['root']
assert kids(d) == ['k1', 'k2'] and d['link'] == 'https://a.vn'
(tmp / 'o.opml').write_text('<opml><head><title>Tên</title></head><body><outline text="a" _note="n"/><outline text="b"/></body></opml>', encoding='utf-8')
d = main.import_doc(tmp / 'o.opml')['root']
assert d['t'] == 'Tên' and kids(d) == ['a', 'b'] and d['c'][0]['note'] == 'n'
assert 'ghi chú' in main.to_opml({'root': {'t': 'r', 'c': [{'t': 'a', 'note': 'ghi chú', 'c': []}]}})

# file hỏng / sai định dạng phải ném lỗi chứ không treo
for name, data in (('bad.xmind', b'not a zip'), ('bad.opml', b'<opml'), ('x.txt', b'')):
    (tmp / name).write_bytes(data)
    try: main.import_doc(tmp / name); raise SystemExit('phải lỗi: ' + name)
    except (OSError, ValueError, zipfile.BadZipFile, main.ET.ParseError): pass

# lịch sử: trùng thì bỏ qua, tự động lưu bị giới hạn 1 bản/phút, lưu tay (force) luôn ghi, tối đa KEEP bản
f = tmp / 'm.mmap'
main.snapshot(f, 'v1'); main.snapshot(f, 'v1'); main.snapshot(f, 'v2')  # v2 bị chặn vì < 60 giây
assert len(list(main._hist_dir(f).glob('*.mmap'))) == 1
main.snapshot(f, 'v2', True)
for i in range(main.KEEP + 5): main.snapshot(f, f'x{i}', True); time.sleep(0.001)
files = sorted(main._hist_dir(f).glob('*.mmap'))
assert len(files) == main.KEEP and files[-1].read_text(encoding='utf-8') == f'x{main.KEEP + 4}'

# xung đột đồng bộ: file bị sửa từ bên ngoài thì phải phát hiện được
doc = tmp / 'c.mmap'; doc.write_text('{"root":{"t":"a","c":[]}}', encoding='utf-8')
api = main.Api('map', None, str(doc)); assert not api._outside()
time.sleep(1.1); doc.write_text('{"root":{"t":"đổi","c":[]}}', encoding='utf-8')
assert api._outside() and api.autosave('{"root":{"t":"b","c":[]}}')['conflict']
assert main.LINK.fullmatch('https://a.vn/x?y=1') and not main.LINK.fullmatch('file:///C:/x.exe')
print('test_v2.py: OK')
