// A picture of the page for a bug report: the table and everything drawn over it, but not the open panel.
// Browsers have no screenshot call, so this draws a copy of the page's HTML, inside an SVG.

import { sleep } from './dom.js';

const MAX_PIXELS = 2.5e6, GIVE_UP_MS = 6000, FONTS_MS = 300;

const dataUrl = (blob) => new Promise((resolve, reject) => {
  const r = new FileReader();
  r.onload = () => resolve(r.result); r.onerror = () => reject(r.error);
  r.readAsDataURL(blob);
});

/** All the page's CSS, with its fonts inside it (an SVG can't fetch anything). */
let css = null;
async function pageCss() {
  const sheets = await Promise.all([...document.querySelectorAll('link[rel=stylesheet]')].map(async (l) => (await fetch(l.href)).text()));
  const text = sheets.join('\n'), urls = [...new Set([...text.matchAll(/url\((https:[^)]+)\)/g)].map((m) => m[1]))];
  const fonts = new Map(await Promise.all(urls.map(async (u) => [u, await dataUrl(await (await fetch(u)).blob())])));
  return text.replace(/url\((https:[^)]+)\)/g, (_, u) => `url(${fonts.get(u)})`);
}

/** The page's HTML as it is now, with each canvas as an image. */
function copyPage(tableImage) {
  const copy = document.documentElement.cloneNode(true), canvases = [...document.querySelectorAll('canvas')];
  [...copy.querySelectorAll('canvas')].forEach((c, i) => {
    const img = document.createElement('img');
    for (const a of c.attributes) img.setAttribute(a.name, a.value);
    img.src = canvases[i].id === 'table' ? tableImage : canvases[i].toDataURL();
    c.replaceWith(img);
  });
  for (const el of copy.querySelectorAll('script,link,meta,[hidden],#layer')) el.remove();
  return copy;
}

const loaded = async (src) => { const img = new Image(); img.src = src; await img.decode(); return img; };

async function draw(copy, w, h) {
  css ||= pageCss().catch((e) => { css = null; throw e; });
  const style = document.createElement('style');
  style.textContent = `${await css}\n*,*::before,*::after{animation:none!important;transition:none!important}`;
  copy.querySelector('head').append(style);
  const html = new XMLSerializer().serializeToString(copy);
  const img = await loaded(`data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><foreignObject width="${w}" height="${h}">${html}</foreignObject></svg>`)}`);
  const scale = Math.min(devicePixelRatio || 1, 2, Math.sqrt(MAX_PIXELS / (w * h)));
  const cv = document.createElement('canvas'); cv.width = Math.round(w * scale); cv.height = Math.round(h * scale);
  const g = cv.getContext('2d'), paint = () => g.drawImage(img, 0, 0, cv.width, cv.height);
  paint();   // (Chrome only starts reading the SVG's fonts now, so the text is right the second time)
  await sleep(FONTS_MS);
  paint();
  return cv.toDataURL('image/jpeg', 0.9);
}

/** The page right now, as a data URL. If the browser can't draw its HTML, just the table. */
export async function takePicture(table) {
  const tableImage = table.picture(), copy = copyPage(tableImage);
  const giveUp = new Promise((resolve) => setTimeout(resolve, GIVE_UP_MS, tableImage));
  return Promise.race([giveUp, draw(copy, innerWidth, innerHeight).catch((e) => { console.warn('picture: only the table', e); return tableImage; })]);
}
