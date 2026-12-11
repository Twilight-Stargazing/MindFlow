// Chạy: node tests/test_model.js   (kiểm tra phần logic thuần nằm trong ui/index.html)
const fs = require('fs'), assert = require('assert'), path = require('path');
const html = fs.readFileSync(path.join(__dirname, '..', 'ui', 'index.html'), 'utf8');
const code = html.match(/<script id="model">([\s\S]*?)<\/script>/)[1];
const M = new Function(code + ';return {mk,find,addChild,addSibling,remove,move,normalize,layoutTree,bounds,edgeD,docFrom,contrast,kids,taskProg,rectHit,pitchList}')();
const {mk, find, addChild, addSibling, remove, move, normalize, layoutTree, bounds, edgeD, docFrom, contrast, kids, taskProg, rectHit, pitchList} = M;

// docFrom: nhánh cấp 1 chia xen kẽ hai bên
const d = docFrom({t: 'R', c: [{t: 'a', c: []}, {t: 'b', c: []}, {t: 'c', c: [{t: 'c1', c: []}]}]});
assert.deepStrictEqual(d.root.c.map(c => c.s), [1, -1, 1]);

// thêm nhánh: nút mới vào bên đang ít hơn
const r = mk('R');
const sides = [1, 2, 3, 4, 5].map(() => addChild(r, r.id).s);
assert.deepStrictEqual(sides, [1, -1, 1, -1, 1]);
const kid = addChild(r, r.c[0].id);
assert.strictEqual(kid.s, undefined);                 // nhánh sâu hơn thừa hưởng phía của tổ tiên
const sib = addSibling(r, r.c[0].id);
assert.strictEqual(sib.s, 1);
assert.strictEqual(r.c[1], sib);                      // chèn ngay sau nút được chọn
assert.strictEqual(addSibling(r, r.id).s !== undefined, true); // anh em của gốc = con của gốc

// xoá: không xoá được gốc
assert.strictEqual(remove(r, r.id), false);
assert.strictEqual(remove(r, sib.id), true);
assert.strictEqual(find(r, sib.id), null);

// kéo thả: không thả nút vào chính nó hoặc con cháu của nó
const t = docFrom({t: 'R', c: [{t: 'a', c: [{t: 'a1', c: []}]}, {t: 'b', c: []}]}).root;
const [a, b] = t.c, a1 = a.c[0];
assert.strictEqual(move(t, a.id, a1.id), false);
assert.strictEqual(move(t, a.id, a.id), false);
assert.strictEqual(move(t, t.id, a.id), false);
assert.strictEqual(move(t, a1.id, b.id), true);
assert.deepStrictEqual(b.c.map(c => c.t), ['a1']);
assert.strictEqual(a.c.length, 0);
assert.strictEqual(move(t, a1.id, t.id), true);       // thả vào gốc: nhận phía có ít nhánh hơn
assert.ok(a1.s === 1 || a1.s === -1);

// normalize: sửa file hỏng / trùng id
const bad = normalize({id: 'x', t: 5, c: [{id: 'x', c: 'sai'}, {t: null}]});
assert.strictEqual(bad.t, '5');
assert.ok(bad.c.every(c => Array.isArray(c.c)));
assert.strictEqual(new Set([bad.id, ...bad.c.map(c => c.id)]).size, 3);

// bố cục: không chồng nhau, đúng phía, gốc ở giữa
const big = docFrom({t: 'R', c: Array.from({length: 7}, (_, i) => ({t: 'n' + i, c: Array.from({length: i % 3}, (_, j) => ({t: 'm' + j, c: []}))}))}).root;
const sz = n => n === big ? {w: 120, h: 40} : {w: 80 + (n.t.length * 3), h: 28};
layoutTree(big, sz);
assert.strictEqual(big._tx + 60, 0);
assert.strictEqual(big._ty + 20, 0);
(function check(n) {
  const kids = n.c;
  for (const side of [1, -1]) {
    const ks = kids.filter(c => c._d === side).sort((x, y) => x._ty - y._ty);
    for (let i = 1; i < ks.length; i++) assert.ok(ks[i]._ty >= ks[i - 1]._ty + sz(ks[i - 1]).h, 'chồng nhau theo chiều dọc');
  }
  for (const c of n.c) {
    if (c._d > 0) assert.ok(c._tx >= n._tx + sz(n).w, 'nhánh phải nằm bên phải cha');
    else assert.ok(c._tx + sz(c).w <= n._tx, 'nhánh trái nằm bên trái cha');
    check(c);
  }
})(big);
const bb = bounds(big, sz);
assert.ok(bb.w > 0 && bb.h > 0);

// đường nối và màu chữ
assert.match(edgeD({x: 0, y: 0}, {w: 10, h: 10}, {x: 50, y: 20}, {w: 10, h: 10}, 1), /^M10 5C/);
assert.strictEqual(contrast('#FFFFFF'), '#1B1B1B');
assert.strictEqual(contrast('#0067C0'), '#fff');

// gập nhánh: bỏ con cháu khỏi bố cục, dữ liệu .c vẫn nguyên
const fz = docFrom({t: 'R', c: [{t: 'a', c: [{t: 'a1', c: []}]}]}).root;
const szF = n => n === fz ? {w: 100, h: 40} : {w: 60, h: 20};
assert.strictEqual(kids(fz).length, 1);                    // chưa gập: có nhánh con
fz.c[0].z = 1;
assert.strictEqual(kids(fz.c[0]).length, 0);               // gập: bỏ con
layoutTree(fz, szF);
assert.strictEqual(fz.c[0]._sh, 20);                       // cao bằng chính nó, không tính con
assert.strictEqual(bounds(fz, szF).h, 40);                 // khung bao chỉ còn gốc + nhánh đang gập
assert.strictEqual(fz.c[0].c.length, 1);                   // con cháu vẫn nằm trong dữ liệu

// việc cần làm: đếm đã xong / tổng cả nhánh
const tk = mk('R', [Object.assign(mk('a', [mk('a1')]), { done: 1 }), Object.assign(mk('b'), { done: 1 }), Object.assign(mk('c'), { done: 0 }), mk('d')]);
assert.deepStrictEqual(taskProg(tk), { d: 2, t: 3 });      // 2 xong / 3 việc trong nhánh, nhánh thường không tính
assert.deepStrictEqual(taskProg(tk.c[0]), { d: 0, t: 0 });  // tiến độ chỉ đếm con cháu, không tính chính nó
assert.deepStrictEqual(taskProg(tk.c[0].c[0]), { d: 0, t: 0 });

// liên kết chéo: điểm nối nằm trên viền hộp, hướng về nhánh kia
assert.deepStrictEqual(rectHit(0, 0, 100, 40, 200, 20), { x: 100, y: 20 });   // chạm viền phải
assert.deepStrictEqual(rectHit(0, 0, 100, 40, 50, -100), { x: 50, y: 0 });    // chạm viền trên
assert.deepStrictEqual(rectHit(0, 0, 100, 40, 50, 20), { x: 50, y: 20 });     // trùng tâm: trả về tâm

// trình bày: đi qua nhánh đang hiện, bỏ nhánh con của nhánh đang gập
assert.deepStrictEqual(pitchList(fz), [fz.id, fz.c[0].id]);  // fz đang gập nên a1 không có slide
console.log('test_model.js: OK');
