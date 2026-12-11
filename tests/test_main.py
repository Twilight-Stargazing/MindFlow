"""Chạy: python -m unittest discover tests   (không cần pywebview, không cần Windows)"""
import json
import sys
import tempfile
import types
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

sys.modules.setdefault('webview', types.ModuleType('webview'))  # main.py import webview ở đầu file
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import main  # noqa: E402


class MainTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())

    def test_doc_roundtrip_vietnamese(self):
        doc = {'v': 1, 'root': {'id': 'a', 't': 'Sơ đồ tư duy', 'c': []}}
        p = self.tmp / 'x.mmap'
        main.write_doc(p, json.dumps(doc, ensure_ascii=False))
        self.assertEqual(main.read_doc(p), doc)
        self.assertFalse((self.tmp / 'x.mmap.tmp').exists())

    def test_bad_files_rejected(self):
        p = self.tmp / 'bad.mmap'
        p.write_text('{"khong": "co root"}', encoding='utf-8')
        with self.assertRaises(ValueError):
            main.read_doc(p)
        p.write_text('khong phai json', encoding='utf-8')
        with self.assertRaises(ValueError):
            main.read_doc(p)
        with self.assertRaises(ValueError):
            main.write_doc(self.tmp / 'y.mmap', 'khong phai json')
        self.assertFalse((self.tmp / 'y.mmap').exists())

    def test_opml(self):
        doc = {'root': {'t': 'A & B', 'c': [{'t': 'Nhánh "1"', 'c': [{'t': 'con', 'c': []}]}, {'t': 'x', 'c': []}]}}
        xml = main.to_opml(doc)
        tree = ET.fromstring(xml.split('\n', 1)[1])
        top = tree.find('body/outline')
        self.assertEqual(top.get('text'), 'A & B')
        self.assertEqual([o.get('text') for o in top], ['Nhánh "1"', 'x'])
        self.assertEqual(top[0][0].get('text'), 'con')

    def test_settings_defaults_and_roundtrip(self):
        main.DATA, main.SETTINGS = self.tmp, self.tmp / 's.json'
        self.assertEqual(main.load_settings()['theme'], 'system')
        s = main.load_settings()
        s.update(theme='dark', bg1='#112233', recent=['a.mmap'])
        main.save_settings(s)
        again = main.load_settings()
        self.assertEqual((again['theme'], again['bg1'], again['bg2'], again['recent']), ('dark', '#112233', None, ['a.mmap']))
        main.SETTINGS.write_text('hỏng', encoding='utf-8')
        self.assertEqual(main.load_settings()['theme'], 'system')

    def test_safe_name(self):
        self.assertEqual(main.safe_name('a/b:c?'), 'a b c')
        self.assertEqual(main.safe_name('///'), 'So do')

    def test_webview_args(self):
        self.assertIn('--no-pings', main.wv_args({}))  # bộ cờ tĩnh luôn bật
        # công tắc tổng tắt -> mục con không được áp dụng
        self.assertNotIn('--disable-gpu', main.wv_args({'ram': False, 'op': {'gpu': True}}))
        a = main.wv_args({'ram': True, 'op': {'gpu': True, 'rp': False, 'low': True}})
        self.assertIn('--disable-gpu', a)
        self.assertIn('--enable-low-end-device-mode', a)
        self.assertNotIn('--renderer-process-limit=1', a)
        self.assertEqual(main.wv_args({'ram': True, 'op': 'hỏng'}).count('--disable-gpu'), 0)  # op hỏng không crash


if __name__ == '__main__':
    unittest.main()
