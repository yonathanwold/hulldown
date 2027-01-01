import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { defineConfig } from 'vite';

const file = (path) => new URL(path, import.meta.url);

/**
 * `npm run page` packs the whole app into ../Hulldown.html, which opens with a
 * double click: no server, no internet and nothing to install. Browsers won't
 * load modules, workers or data from the files next to a page that was opened
 * that way, so all of it has to be inside.
 */
const onePage = {
  name: 'one-page',
  // After Vite has filled in its own blanks.
  generateBundle: { order: 'post', handler: pack },
};

function pack(_, bundle) {
  let text = String(bundle['index.html'].source);
  const swap = (tag, inside) => {
    if (!tag.test(text)) throw new Error(`${tag} isn’t in the page`);
    text = text.replace(tag, () => inside);
  };
  for (const [name, part] of Object.entries(bundle)) {
    if (name === 'index.html') continue;
    if (part.type === 'chunk') {
      swap(/<script type="module"[^>]*><\/script>/, `<script type="module">${part.code.replaceAll('</script', '<\\/script')}</script>`);
    } else if (name.endsWith('.css')) {
      swap(/<link rel="stylesheet"[^>]*>/, `<style>${part.source}</style>`);
    } else {
      throw new Error(`${name} was left out of the page`);
    }
  }
  const read = (name) => readFileSync(file(`public/${name}`)).toString('base64');
  swap(/\.\/icon\.svg/, `data:image/svg+xml;base64,${read('icon.svg')}`);
  // At the end, so that the page shows up before the browser has read it all.
  const scenes = readdirSync(file('public/scenes')).filter((name) => name.endsWith('.hull'));
  swap(/<\/body>/, `${scenes.map((name) => `<script type="text/plain" id="${name}">${read(`scenes/${name}`)}</script>`).join('')}</body>`);
  writeFileSync(file('../Hulldown.html'), text);
  console.log(`Hulldown.html, ${Math.round(text.length / 1e6)} MB`);
}

/** Puts the worker's code in the page as well. */
const inlineWorker = {
  name: 'inline-worker',
  enforce: 'pre',
  resolveId(id, importer) {
    return id.endsWith('worker?worker') ? this.resolve(id.replace(/\?worker$/, '.ts?worker&inline'), importer, { skipSelf: true }) : null;
  },
};

export default defineConfig(({ mode }) => ({
  base: './',
  worker: { format: mode === 'page' ? 'iife' : 'es' },
  // The How page reads the results in ../evaluation.
  server: { fs: { allow: ['..'] } },
  // Lets the tests load the program without a browser.
  assetsInclude: ['**/*.wasm'],
  plugins: mode === 'page' ? [inlineWorker, onePage] : [],
  build: {
    target: 'es2023',
    assetsInlineLimit: 0,
    ...(mode === 'page' && {
      write: false,
      assetsInlineLimit: () => true,
      rolldownOptions: { output: { codeSplitting: false } },
    }),
  },
}));
