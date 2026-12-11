// Test logic thuần mới của bản 2.0 (tìm kiếm, dàn ý, sao chép). Chạy: node tests/test_v2.js
const fs = require('fs'), vm = require('vm'), assert = require('assert');
const html = fs.readFileSync(__dirname + '/../ui/index.html', 'utf8');
const code = html.match(/<script id="model">([\s\S]*?)<\/script>/)[1];
const M = vm.runInNewContext(code + ';({fold,searchTree,cloneTree,outlineText,parseOutline,docFrom,mk})');

assert.strictEqual(M.fold('Đường Ơ'), 'duong o');
const t = M.mk('Gốc', [M.mk('Kế hoạch', [M.mk('Việc A')]), Object.assign(M.mk('Khác'), {note: 'nhớ gọi điện'})]);
assert.strictEqual(M.searchTree(t, 'ke hoach').length, 1);   // không dấu vẫn tìm được
assert.strictEqual(M.searchTree(t, 'GOI DIEN').length, 1);   // tìm cả trong ghi chú
assert.strictEqual(M.searchTree(t, '  ').length, 0);

// dàn ý: thụt lề + gạch đầu dòng
let o = M.parseOutline('A\r\n\tB\r\n\t\tC\r\n\tD\r\nE');
assert.deepStrictEqual(JSON.parse(JSON.stringify(o)), [{t:'A',c:[{t:'B',c:[{t:'C',c:[]}]},{t:'D',c:[]}]},{t:'E',c:[]}]);
// Markdown: tiêu đề + gạch đầu dòng lồng nhau
o = M.parseOutline('# Gốc\n## Nhánh 1\n- a\n  - b\n- c\n## Nhánh 2');
assert.strictEqual(o.length, 1); assert.strictEqual(o[0].c.length, 2);
assert.strictEqual(o[0].c[0].c[0].c[0].t, 'b'); assert.strictEqual(o[0].c[0].c[1].t, 'c');
// nhảy cấp thụt lề quá sâu thì không mất dòng
assert.strictEqual(M.parseOutline('A\n\t\t\tB')[0].c[0].t, 'B');
// vòng tròn: xuất dàn ý rồi đọc lại ra đúng cây
const txt = M.outlineText([t]); const back = M.parseOutline(txt);
assert.strictEqual(back[0].t, 'Gốc'); assert.strictEqual(back[0].c[0].c[0].t, 'Việc A');
// cloneTree: id mới, bỏ toạ độ/phía, giữ ghi chú
const src = Object.assign(M.mk('X', [M.mk('Y')]), {s: -1, x: 5, y: 6, note: 'n', ic: '⭐'}), cl = M.cloneTree(src);
assert.notStrictEqual(cl.id, src.id); assert.notStrictEqual(cl.c[0].id, src.c[0].id);
assert.ok(!('s' in cl) && !('x' in cl) && !('y' in cl)); assert.strictEqual(cl.note, 'n'); assert.strictEqual(cl.ic, '⭐');
console.log('test_v2.js: OK');
