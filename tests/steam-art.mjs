// Inspect checked-in delivery files, independent of the generator and Steam credentials.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { readFileSync } from 'node:fs';

const sharp = createRequire(new URL('../app/package.json', import.meta.url))('sharp');
const root = new URL('../store/steam/art/', import.meta.url);
const sizes = {
  'header.png': [920, 430], 'main.png': [1232, 706], 'small.png': [462, 174],
  'vertical.png': [748, 896], 'page-background.png': [1438, 810],
  'library-header.png': [920, 430], 'library-capsule.png': [600, 900],
  'library-hero.png': [3840, 1240], 'library-logo.png': [1280, 720],
  'event-cover.png': [800, 450], 'event-header.png': [1920, 622],
  'shortcut.png': [256, 256], 'community.jpg': [184, 184],
};
for (let i = 1; i <= 10; i++) sizes['screenshots/bay-' + String(i).padStart(2, '0') + '.jpg'] = [1920, 1080];
for (const [name, size] of Object.entries(sizes)) {
  const image = sharp(fileURLToPath(new URL(name, root)));
  const { width, height, format } = await image.metadata();
  assert.deepEqual([width, height], size, name);
  assert.equal(format, name.endsWith('.jpg') ? 'jpeg' : 'png', name);
  if (name === 'library-logo.png') assert.equal((await image.stats()).isOpaque, false);
}
const catalog = JSON.parse(readFileSync(new URL('../achievements/catalog.json', root)));
assert.equal(catalog.length, 21);
for (const { apiName } of catalog) {
  for (const state of ['ACHIEVED', 'UNACHIEVED']) {
    const icon = new URL('../achievements/icons/' + apiName + '_' + state + '.png', root);
    const { width, height, format } = await sharp(fileURLToPath(icon)).metadata();
    assert.deepEqual([width, height, format], [256, 256, 'png'], apiName);
  }
}
console.log('Steam art dimensions, formats and logo transparency verified for 23 store images and 42 achievement icons.');
