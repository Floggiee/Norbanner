// Makes the plugin's icon and the README's picture from what the tests draw:
//   FRAMES_PICTURES=<folder> cargo test drawn
//   node source/pictures.mjs <folder>
import fs from 'node:fs';
import zlib from 'node:zlib';

const folder = process.argv[2];
const art = new URL('../art/', import.meta.url);

/** What a test saved: premultiplied, blue first. The layer is at (13, 7). */
function load(name) {
  const file = fs.readdirSync(folder).find((f) => f.startsWith(`${name}.`) && f.endsWith('.bgra'));
  const [, w, h] = /\.(\d+)x(\d+)\.bgra$/.exec(file).map(Number);
  const raw = fs.readFileSync(`${folder}/${file}`);
  return (x, y) => {
    const i = ((y + 7) * w + x + 13) * 4;
    if (x + 13 >= w || y + 7 >= h) return [0, 0, 0, 0];
    return [raw[i + 2] / 255, raw[i + 1] / 255, raw[i] / 255, raw[i + 3] / 255];
  };
}
const over = (under, top) => top.map((c, i) => c + under[i] * (1 - top[3]));
const clamp = (v) => Math.min(1, Math.max(0, v));

/** Somebody in a circle of that radius, at a point from its middle. */
function somebody(x, y, radius) {
  const inside = clamp(radius - Math.hypot(x, y) + 0.5);
  const [u, v] = [x / radius, y / radius];
  const shape = Math.min(Math.hypot(u, v + 0.22) - 0.34, Math.hypot(u / 1.25, v - 0.92) - 0.52);
  const ink = clamp(0.5 - shape * radius);
  const down = (v + 1) / 2;
  const mix = (a, b, t) => a + (b - a) * t;
  const ground = [mix(122, 74, down), mix(142, 78, down), mix(196, 122, down)];
  return [...[232, 236, 246].map((c, i) => (mix(ground[i], c, ink) / 255) * inside), inside];
}

function png(w, h, at) {
  const rows = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const [r, g, b, a] = at(x, y);
      const i = y * (w * 4 + 1) + 1 + x * 4;
      [r, g, b].forEach((c, n) => (rows[i + n] = a ? Math.round(clamp(c / a) * 255) : 0));
      rows[i + 3] = Math.round(clamp(a) * 255);
    }
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const [size, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
    size.writeUInt32BE(data.length);
    sum.writeUInt32BE(zlib.crc32(body) >>> 0);
    return Buffer.concat([size, body, sum]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(w);
  head.writeUInt32BE(h, 4);
  head.set([8, 6], 8);
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', head),
    chunk('IDAT', zlib.deflateSync(rows, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

// The icon: somebody with the silk ring, which is 336 wide with its room.
const ring = load('icon');
const large = (x, y) => over(somebody(x - 167.5, y - 167.5, 112), ring(x, y));
const FROM = 36;
const WIDE = 336 - FROM * 2;
const icon = (size) => {
  const step = WIDE / size;
  return png(size, size, (x, y) => {
    const sum = [0, 0, 0, 0];
    let n = 0;
    for (let sy = Math.floor(y * step); sy < Math.ceil((y + 1) * step); sy++)
      for (let sx = Math.floor(x * step); sx < Math.ceil((x + 1) * step); sx++, n++)
        large(sx + FROM, sy + FROM).forEach((c, i) => (sum[i] += c));
    return sum.map((c) => c / n);
  });
};
fs.writeFileSync(new URL('icon.png', art), icon(256));
const sizes = [16, 20, 24, 32, 48, 64, 256];
const files = sizes.map(icon);
const head = Buffer.alloc(6 + 16 * sizes.length);
head.writeUInt16LE(1, 2);
head.writeUInt16LE(sizes.length, 4);
let at = head.length;
sizes.forEach((size, i) => {
  const o = 6 + 16 * i;
  head[o] = head[o + 1] = size % 256;
  head.writeUInt16LE(1, o + 4);
  head.writeUInt16LE(32, o + 6);
  head.writeUInt32LE(files[i].length, o + 8);
  head.writeUInt32LE(at, o + 12);
  at += files[i].length;
});
fs.writeFileSync(new URL('icon.ico', art), Buffer.concat([head, ...files]));

// All of them, on a dark card.
const all = load('all');
const [W, H, EDGE] = [1430 + 40, 520 + 40, 28];
fs.writeFileSync(
  new URL('frames.png', art),
  png(W, H, (x, y) => {
    const far = Math.hypot(
      Math.max(EDGE - x - 0.5, x + 0.5 - (W - EDGE), 0),
      Math.max(EDGE - y - 0.5, y + 0.5 - (H - EDGE), 0),
    );
    const card = clamp(EDGE - far + 0.5);
    const under = [...[20, 21, 24].map((c) => (c / 255) * card), card];
    const [ix, iy] = [x - 20, y - 20];
    if (ix < 0 || iy < 0 || ix >= 1430 || iy >= 520) return under;
    const who = somebody((ix % 130) - 64.5, (iy % 130) - 64.5, 130 / 3);
    return over(over(under, who), all(ix, iy));
  }),
);
