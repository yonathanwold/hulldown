/** What the computer did to form the image, for those who want to know. */

import { h, say } from '../dom';
import { plural } from '../format';
import type { Pass } from '../radar/pass';

const typical = (values: number[]) => [...values].sort((a, b) => a - b)[values.length >> 1] ?? 0;
const seconds = (milliseconds: number) => `${(milliseconds / 1000).toFixed(milliseconds < 995 ? 2 : 1)} s`;
const million = (count: number) => (count < 1e9 ? `${(count / 1e6).toFixed(0)} million` : count < 1e12 ? `${(count / 1e9).toFixed(1)} billion` : `${(count / 1e12).toFixed(1)} trillion`);

export class Processing {
  readonly button = h('button', { type: 'button', class: 'text', textContent: 'Forming the image' });
  readonly panel = h('div', { class: 'floating processing', id: 'processing', popover: 'auto' });
  private readonly facts = h('dl', { class: 'facts' });
  private readonly log = h('ol', { class: 'log' });

  constructor(private readonly pass: () => Pass) {
    this.button.setAttribute('popovertarget', 'processing');
    this.panel.append(h('h2', { textContent: 'What your computer did' }), this.facts, this.log);
    this.panel.addEventListener('toggle', () => (this.log.scrollTop = this.log.scrollHeight));
  }

  note(text: string) {
    const passed = ((performance.now() - this.pass().began) / 1000).toFixed(2);
    this.log.append(h('li', {}, h('span', { textContent: passed }), text));
    this.tell();
  }

  private tell() {
    const { info, took, workers, card } = this.pass();
    if (!info) return;
    const pixels = info.columns * info.rows;
    if (took) say(this.button, `Formed in ${seconds(took)}`);
    const each = (took: number[]) => (took.length ? `${plural(took.length, 'block')}, ${seconds(typical(took))} each` : 'no blocks yet');
    const rows: [string, string][] = [
      ['Radar pulses', info.pulses.toLocaleString('en-US')],
      ['Complex samples', million(info.pulses * info.samples)],
      ['Echoes', `${(info.blocks.reduce((sum, { from, to }) => sum + to - from, 0) / 1e6).toFixed(1)} MB at ${2 * info.bits} bits each`],
      ['Image', `${info.columns.toLocaleString('en-US')} × ${info.rows.toLocaleString('en-US')} px, ${info.spacing} m apart`],
      ['Direct sum would take', `${million(pixels * info.pulses)} steps`],
      ['Images in memory', `${Math.round(((info.blocks.length - 1) * pixels * 4) / 1e6)} MB`],
      [`Processor, ${plural(workers.count, 'worker')}`, each(workers.took)],
      ['Graphics card', !card ? 'not used' : took && !card.took.length ? 'too slow, not used' : each(card.took)],
    ];
    if (card) rows.push(['Card', card.name]);
    if (card?.off != null) rows.push(['Card against processor', `${card.off.toFixed(0)} dB`]);
    this.facts.replaceChildren(...rows.map(([name, value]) => h('div', {}, h('dt', { textContent: name }), h('dd', { textContent: value }))));
  }
}
