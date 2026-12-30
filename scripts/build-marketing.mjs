#!/usr/bin/env node
// An allowlist, not a filtered copy of app/dist: future game assets cannot leak
// onto the apex simply because somebody adds a new public/ directory.
import { mkdirSync, readFileSync, rmSync, writeFileSync, copyFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { execFileSync } from 'node:child_process';

const root = fileURLToPath(new URL('../', import.meta.url));
const output = resolve(root, process.argv.includes('--pages') ? 'app/dist' : 'marketing/dist');
const sharedArt = ['art/library-logo.png', 'art/shortcut.png'];
const marketingFiles = ['yard.css', 'help.css', 'art/launch-bay.webp', 'art/social-card.png',
  'art/app-store.svg', 'art/steam.svg',
  'art/launch.webp', 'art/cryo.webp', 'art/gravity.webp', 'art/foundry.webp',
  'art/bumper.webp', 'art/keyboard.webp', 'art/skyline.webp', 'index.html', '404.html', 'support.html', 'sw.js', 'retire-pwa.js', '_headers'];
const publicFiles = [
  'fonts/fonts.css', 'fonts/OFL.txt', 'fonts/jetbrains-mono-variable.woff2',
  'fonts/orbitron-variable.woff2', 'fonts/press-start-2p-400.woff2',
  'fonts/rajdhani-500.woff2', 'fonts/rajdhani-600.woff2', 'fonts/rajdhani-700.woff2',
];
const policyFiles = ['privacy.html', 'terms.html'];
// Resolve all inputs before replacing the last successful build.
for (const file of sharedArt) readFileSync(resolve(root, 'store/steam', file));
for (const file of marketingFiles) readFileSync(resolve(root, 'marketing', file));
for (const file of [...publicFiles, ...policyFiles]) readFileSync(resolve(root, 'app/public', file));
const revision = execFileSync('git', ['rev-parse', 'HEAD'], { cwd: root, encoding: 'utf8' }).trim();
rmSync(output, { recursive: true, force: true });
function copy(base, file) {
  const destination = resolve(output, file);
  mkdirSync(dirname(destination), { recursive: true });
  copyFileSync(resolve(root, base, file), destination);
}
for (const file of sharedArt) copy('store/steam', file);
for (const file of marketingFiles) copy('marketing', file);
for (const file of publicFiles) copy('app/public', file);
for (const file of policyFiles) {
  // Keep the authoritative policy text and links under the website’s reading styles.
  const html = readFileSync(resolve(root, 'app/public', file), 'utf8')
    .replace(/    <style>[\s\S]*?<\/style>/, `    <link rel="icon" href="/art/shortcut.png">
    <link rel="apple-touch-icon" href="/art/shortcut.png">
    <link rel="stylesheet" href="/fonts/fonts.css">
    <link rel="stylesheet" href="/help.css">`)
    .replace('<p class="eyebrow">Tetrilaunch</p>', '<a href="/"><img width="36" height="36" alt="" src="/art/shortcut.png">Tetrilaunch</a>')
    .replace('>Play Tetrilaunch</a>', '>Tetrilaunch home</a>')
    .replace('</head>', '  <script src="/retire-pwa.js" defer></script>\n  </head>');
  writeFileSync(resolve(output, file), html);
}
for (const file of ['index.html', '404.html', 'support.html', ...policyFiles]) {
  const path = resolve(output, file);
  const html = readFileSync(path, 'utf8').replace('</head>', `  <meta name="tetrilaunch-build" content="${revision}" />\n  </head>`);
  writeFileSync(path, html);
}
// Preserve the previously shared /about URL without serving the old beta/game CTA.
copyFileSync(resolve(output, 'index.html'), resolve(output, 'about.html'));
writeFileSync(resolve(output, 'build.json'), `${JSON.stringify({ artifact: 'marketing', revision }, null, 2)}\n`);
console.log(`Marketing-only artifact: ${output} (${sharedArt.length + marketingFiles.length + publicFiles.length + policyFiles.length + 2} files, ${revision})`);
