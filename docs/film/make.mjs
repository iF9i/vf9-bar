// node docs/film/make.mjs <workdir> [en] [t ...]    (Arabic unless en is said)
// Draws the layers with the built program, then shoots film.html with Chrome: stills at the given seconds,
// or every frame at 60 a second and from them film.avif and film.webp (needs ffmpeg).
// With the word clips instead of seconds: the parts of the film one by one, for the sections of the site.
import { spawn, execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync, readFileSync, copyFileSync, rmSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import path from 'node:path';

const here = import.meta.dirname, root = path.resolve(here, '../..'), work = path.resolve(process.argv[2] ?? 'film-work');
const lang = process.argv[3] === 'en' ? 'en' : 'ar';
const rest = process.argv.slice(lang === 'en' ? 4 : 3);
const parts = rest[0] === 'clips';
const asked = parts ? [] : rest.map(Number);
const url = p => pathToFileURL(p).href;
mkdirSync(work, { recursive: true });

const exe = path.join(root, 'target/release/vf9bar.exe');
const views = ['bar', 'start', 'home', 'quick', 'clips'];
const sets = {
  ly: [lang, ...views, 'accent=#3da2ff'],
  lt: [lang, 'light', ...views, 'accent=#1f6fe0'],
  ltb: [lang, 'light', 'island', 'accent=#1f6fe0', 'set=bar.island=true'],
  isl: [lang, 'island', 'pill-prayer', 'pill-music', 'pill-greeting', 'accent=#3da2ff', 'set=bar.island=true'],
};
const data = { lang, fonts: url(path.join(root, 'crates/shell/res/fonts')), logo: url(path.join(root, 'brand/vf9-logo.png')), sets: {} };
for (const [name, args] of Object.entries(sets)) {
  const dir = path.join(work, name);
  rmSync(dir, { recursive: true, force: true });
  execFileSync(exe, ['--render', 'layers', dir, ...args, 'scale=2']);
  data.sets[name] = { dir: url(dir), views: JSON.parse(readFileSync(path.join(dir, 'layers.json'), 'utf8')) };
}
writeFileSync(path.join(work, 'data.js'), 'const DATA=' + JSON.stringify(data));
copyFileSync(path.join(here, 'film.html'), path.join(work, 'film.html'));

const chrome = spawn('C:/Program Files/Google/Chrome/Application/chrome.exe', [
  '--headless=new', '--remote-debugging-port=9377', '--hide-scrollbars', '--allow-file-access-from-files',
  `--user-data-dir=${path.join(work, 'profile')}`, 'about:blank'], { stdio: 'ignore' });
const out = path.join(work, asked.length ? 'stills' : 'frames');
try {
  let page;
  for (let i = 0; i < 80 && !page; i++) {
    await new Promise(r => setTimeout(r, 250));
    page = await fetch('http://127.0.0.1:9377/json').then(r => r.json()).then(l => l.find(p => p.type === 'page')).catch(() => null);
  }
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  let id = 0; const wait = new Map();
  ws.onmessage = e => { const m = JSON.parse(e.data); wait.get(m.id)?.(m); };
  const cdp = (method, params = {}) => new Promise((r, j) => {
    wait.set(++id, m => m.error ? j(new Error(m.error.message)) : r(m.result));
    ws.send(JSON.stringify({ id, method, params }));
  });
  const run = async expression => {
    const r = await cdp('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result.value;
  };
  await cdp('Emulation.setDeviceMetricsOverride', { width: 1920, height: 1080, deviceScaleFactor: 1, mobile: false });
  await cdp('Page.navigate', { url: url(path.join(work, 'film.html')) });
  await new Promise(r => setTimeout(r, 1500));
  await run(`Promise.all([...document.fonts].map(f=>f.load()).concat([...document.images].map(i=>i.decode()))).then(()=>'ok')`);
  const length = await run('DURATION');
  const times = asked.length ? asked : Array.from({ length: length * 60 }, (_, i) => i / 60);
  if (parts) {
    // From and to in film time, where the picture stands still after, and what is in it: x, y, width, height.
    const sx = await run('sx');
    const CLIPS = {
      island: { from: 6.5, to: 10.9, wide: 960, box: [720, -2, 480, 76] },
      prayer: { from: 8.6, to: 12.4, hold: 11, wide: 800, box: [790, -2, 340, 76] },
      start: { from: 3.6, to: 7.2, close: 6.6, wide: 720, box: [sx - 340, 396, 680, 680] },
      home: { from: 10.9, to: 14.4, close: 13.8, wide: 560, box: [708, 0, 504, 880] },
      clips: { from: 13.9, to: 17, close: 16.4, wide: 1100, box: [12, 430, 848, 600] },
      quick: { from: 13.9, to: 17, close: 16.4, wide: 640, box: [832, 534, 480, 520] },
    };
    for (const [name, c] of Object.entries(CLIPS)) {
      const dir = path.join(out, name);
      mkdirSync(dir, { recursive: true });
      const count = Math.round((c.to - c.from) * 60);
      for (let i = 0; i < count; i++) {
        const t = Math.min(c.from + i / 60, c.hold ?? 99);
        const size = await run(`window.CLIP=${JSON.stringify(c.box)};window.CLOSE=${c.close ?? 99};{const s=render(${t});new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r(s))))}`);
        const shot = await cdp('Page.captureScreenshot', { format: 'jpeg', quality: 95, clip: { x: 0, y: 0, width: size[0], height: size[1], scale: 1 } });
        writeFileSync(path.join(dir, `${String(i).padStart(5, '0')}.jpg`), Buffer.from(shot.data, 'base64'));
      }
      const ff = (...a) => execFileSync('ffmpeg', ['-v', 'error', '-y', '-framerate', '60', '-i', path.join(dir, '%05d.jpg'), ...a], { stdio: 'ignore' });
      const size = `scale=${c.wide}:-2:flags=lanczos`;
      ff('-vf', size, '-c:v', 'libsvtav1', '-crf', '32', '-preset', '4', '-pix_fmt', 'yuv420p', '-loop', '0', path.join(work, name + '.avif'));
      ff('-vf', 'fps=30,' + size, '-c:v', 'libwebp_anim', '-quality', '55', '-loop', '0', path.join(work, name + '.webp'));
      // The still for whoever asked for less motion: the fullest moment.
      ff('-vf', `select='eq(n,${Math.min(count - 1, 110)})',${size}`, '-frames:v', '1', '-q:v', '3', path.join(work, name + '.jpg'));
      console.log(name);
    }
  } else {
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  for (const [i, t] of times.entries()) {
    await run(`render(${t}); new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))`);
    const shot = await cdp('Page.captureScreenshot', { format: 'jpeg', quality: 95 });
    writeFileSync(path.join(out, `${String(i).padStart(5, '0')}.jpg`), Buffer.from(shot.data, 'base64'));
  }
  }
  ws.close();
} finally {
  chrome.kill();
}

if (!parts && !asked.length) {
  const frames = path.join(out, '%05d.jpg'), ff = (...a) => execFileSync('ffmpeg', ['-v', 'error', '-y', '-framerate', '60', '-i', frames, ...a], { stdio: 'inherit' });
  ff('-vf', 'scale=1600:-2:flags=lanczos', '-c:v', 'libsvtav1', '-crf', '34', '-preset', '4', '-pix_fmt', 'yuv420p', '-loop', '0', path.join(work, 'film.avif'));
  // For what cannot show AVIF.
  ff('-vf', 'fps=30,scale=1200:-2:flags=lanczos', '-c:v', 'libwebp_anim', '-quality', '55', '-loop', '0', path.join(work, 'film.webp'));
}
