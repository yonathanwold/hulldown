/** The first page: what this is, over the image of whichever scene somebody points at. */

import { calm } from '../canvas';
import { h } from '../dom';
import echoes from '../opening/echoes.webp';
import rough from '../opening/rough.webp';
import { type Item, scenes } from '../scenes';
import { author } from './author';
import { importer } from './importer';
import { symbol } from './list';
import type { View } from './view';

/** Whether the first image has already come into focus once. */
let opened = false;

export class LibraryView implements View {
  readonly title = 'Hulldown, ships from raw satellite radar';
  readonly element: HTMLElement;
  private readonly dialog = importer();
  private readonly backs: HTMLElement[];

  constructor() {
    this.backs = scenes.map((item, i) => h('img', { src: item.wide, alt: '', class: i ? '' : 'on', decoding: 'async' }));
    const first = scenes[0]!;
    const opening = !opened && !calm();
    opened = true;
    this.element = h(
      'main',
      { class: opening ? 'start opening' : 'start' },
      h('div', { class: 'backs', attrs: { 'aria-hidden': 'true' } }, ...this.backs, opening && h('img', { src: rough, alt: '', class: 'rough' }), opening && h('img', { src: echoes, alt: '', class: 'echoes' })),
      h('div', { class: 'shade' }),
      h(
        'div',
        { class: 'pitch' },
        h('h1', { textContent: 'Find the ships nobody hears from' }),
        h('p', {
          textContent:
            'Hulldown turns raw satellite radar echoes into an image, right here in your browser. Then it finds the ships and checks each one against AIS, the position report that large ships have to send.',
        }),
        h(
          'div',
          { class: 'buttons' },
          h('a', { class: 'button', href: `#/scene/${first.id}`, textContent: `Open ${first.title}` }),
          h('button', { type: 'button', class: 'second', textContent: 'Use your own recording', onclick: () => this.dialog.showModal() }),
        ),
      ),
      h('ul', { class: 'scenes' }, ...scenes.map((item, i) => h('li', {}, this.card(item, i)))),
      author(),
      this.dialog,
    );
  }

  private card(item: Item, i: number) {
    const [ships, unknown] = item.result!;
    const link = h(
      'a',
      { href: `#/scene/${item.id}` },
      h('img', { src: item.thumb, alt: '', width: 960, height: 600 }),
      h('b', { textContent: item.title }),
      h('span', {}, `${ships} ships`, h('span', {}, symbol('unknown'), `${unknown} unknown`)),
    );
    const show = () => this.backs.forEach((back, k) => back.classList.toggle('on', k === i));
    link.addEventListener('pointerenter', show);
    link.addEventListener('focus', show);
    return link;
  }

  leave() {
    this.dialog.close();
  }
}
