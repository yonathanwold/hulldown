import '@fontsource-variable/archivo/wdth.css';
import './style.css';
import { calm } from './canvas';
import { find } from './scenes';
import { HowView } from './views/how';
import { LibraryView } from './views/library';
import { LOGO } from './views/loading';
import { SceneView } from './views/scene';
import type { View } from './views/view';
import init from './wasm/hulldown_web.js';

const page = document.getElementById('page')!;
const actions = document.getElementById('actions')!;
document.querySelector('#bar .name')!.insertAdjacentHTML('afterbegin', LOGO);
let view: View | null = null;

/** The page for an address, such as #/scene/key-bridge or #/scene/key-bridge/T05. */
function route(address: string): View {
  const [, name = '', rest = ''] = /^#\/([a-z]*)\/?(.*)$/.exec(address) ?? [];
  if (name === 'scene') {
    const [id = '', track] = rest.split('/');
    const item = find(id);
    if (item) return new SceneView(item, track);
  }
  if (name === 'how') return new HowView();
  if (address && address !== '#/') history.replaceState(null, '', '#/');
  return new LibraryView();
}

function show() {
  view?.leave?.();
  view = route(location.hash);
  document.title = view.title;
  page.replaceChildren(view.element);
  actions.replaceChildren(...(view.actions ?? []));
  document.body.dataset.page = location.hash.split('/')[1] || 'start';
  window.scrollTo(0, 0);
  view.resized?.();
}

/** One page fades into the next, where the browser can do that. */
function change() {
  if (calm() || !('startViewTransition' in document)) show();
  else document.startViewTransition(show);
}

let previous = performance.now();
function frame(now: number) {
  view?.frame?.(Math.min(0.05, (now - previous) / 1000));
  previous = now;
  requestAnimationFrame(frame);
}

window.addEventListener('hashchange', change);
window.addEventListener('keydown', (event) => {
  if (!event.ctrlKey && !event.metaKey && !event.altKey) view?.key?.(event);
});
new ResizeObserver(() => view?.resized?.()).observe(document.body);
void document.fonts.ready.then(() => view?.resized?.());
void init().then(() => {
  show();
  requestAnimationFrame(frame);
});
