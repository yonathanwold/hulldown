/** Opens a recording straight from a satellite company, however large it is. */

import { h, say } from '../dom';
import { coordinates, day } from '../format';
import { keep } from '../scenes';
import blank from '../thumbs/practice.jpg';
import { nearby } from './nearby';
import { Importer, head, layout } from '../wasm/hulldown_web.js';

interface Recorded {
  satellite: string;
  began: number;
  seconds: number;
  latitude: number;
  longitude: number;
  pulses: number;
  stride: number;
}

const bytes = async (file: Blob, from: number, to: number) => new Uint8Array(await file.slice(from, to).arrayBuffer());

export function importer(): HTMLDialogElement {
  let recording: { file: File; importer: Importer; info: Recorded; echoes: number } | null = null;
  let busy = false;
  const status = h('p', { class: 'note', attrs: { role: 'status' } });
  const file = h('input', { type: 'file', accept: '.cphd' });
  const ships = h('input', { type: 'file', accept: '.csv' });
  const chosen = h('span', { class: 'chosen', textContent: 'A CPHD file, up to many gigabytes' });
  const table = h('span', { class: 'chosen', textContent: 'Optional: a CSV from NOAA’s MarineCadastre' });
  const latitude = h('input', { type: 'number', step: 'any', min: '-85', max: '85', required: true });
  const longitude = h('input', { type: 'number', step: 'any', min: '-180', max: '180', required: true });
  const size = h(
    'select',
    {},
    ...([['1024 1', '1 km across, sharpest'], ['1536 1', '1.5 km across'], ['1536 1.5', '2.3 km across'], ['1792 2', '3.6 km across']] as const).map(([value, textContent]) => h('option', { value, textContent, selected: value === '1536 1' })),
  );
  const form = h('button', { type: 'submit', textContent: 'Form the image', disabled: true });
  const bar = h('progress', { max: 1, value: 0, hidden: true });

  const dialog = h('dialog', {});
  file.onchange = async () => {
    const picked = file.files?.[0];
    if (!picked || busy) return;
    recording?.importer.free();
    recording = null;
    form.disabled = true;
    say(chosen, picked.name);
    try {
      const parts = layout(await bytes(picked, 0, head()));
      const [xmlFrom, xmlTo, from, to, echoes] = parts as unknown as number[];
      const importer = new Importer(new TextDecoder().decode(await bytes(picked, xmlFrom!, xmlTo!)), await bytes(picked, from!, to!));
      const info = JSON.parse(importer.info()) as Recorded;
      recording = { file: picked, importer, info, echoes: echoes! };
      latitude.value = info.latitude.toFixed(5);
      longitude.value = info.longitude.toFixed(5);
      form.disabled = false;
      say(status, `${info.satellite || 'A satellite'}, ${day(info.began)}, ${info.seconds.toFixed(1)} s around ${coordinates(info.latitude, info.longitude)}`);
    } catch (error) {
      say(status, error instanceof Error ? error.message : String(error));
    }
  };
  ships.onchange = () => say(table, ships.files?.[0]?.name ?? '');

  const submit = async (event: SubmitEvent) => {
    event.preventDefault();
    if (!recording || busy) return;
    busy = true;
    form.disabled = true;
    bar.hidden = false;
    const { file: source, importer, info, echoes } = recording;
    try {
      const [count, spacing] = size.value.split(' ').map(Number) as [number, number];
      importer.aim(latitude.valueAsNumber, longitude.valueAsNumber, count, spacing);
      // A few dozen megabytes at a time, however large the file.
      const step = Math.max(1, Math.floor(3e7 / info.stride));
      const began = performance.now();
      for (let pulse = 0; pulse < info.pulses; pulse += step) {
        if (!dialog.open) return;
        const end = Math.min(info.pulses, pulse + step);
        importer.push(await bytes(source, echoes + pulse * info.stride, echoes + end * info.stride));
        bar.value = end / info.pulses;
        const left = ((performance.now() - began) / end) * (info.pulses - end);
        say(status, `Reading the echoes. ${left > 1500 ? `About ${Math.round(left / 1000)} s left.` : 'Almost done.'}`);
        // Lets the page draw.
        await new Promise((resolve) => setTimeout(resolve));
      }
      const name = source.name.replace(/\.cphd$/i, '');
      const heard = ships.files?.[0];
      const near = heard && (await nearby(heard, latitude.valueAsNumber, longitude.valueAsNumber, (share) => say(status, `Reading the AIS file, ${Math.round(share * 100)}%`)));
      const scene = importer.finish(name, near ?? '');
      const id = `own-${Date.now().toString(36)}`;
      keep({
        id,
        title: name,
        file: scene,
        thumb: blank,
        place: coordinates(latitude.valueAsNumber, longitude.valueAsNumber),
        zone: 'UTC',
        time: info.began,
        kind: 'Opened from a file',
        lead: 'Everything that stands out from the water is marked. There’s no map of land for this recording, so things on land are marked too.',
        notice: [],
      });
      location.hash = `#/scene/${id}`;
    } catch (error) {
      say(status, error instanceof Error ? error.message : String(error));
    } finally {
      busy = false;
      form.disabled = false;
      bar.hidden = true;
    }
  };

  dialog.append(
    h('h2', { textContent: 'Open a recording' }),
    h('p', {}, 'Radar satellite companies share echoes as CPHD files. ', h('a', { href: 'https://umbra.space/open-data/', target: '_blank', rel: 'noopener', textContent: 'Umbra has thousands for free' }), '. The file stays on your computer.'),
    h(
      'form',
      { onsubmit: submit },
      h('label', { class: 'file' }, file, h('span', { class: 'link', textContent: 'Choose a recording' }), chosen),
      h('label', { class: 'file' }, ships, h('span', { class: 'link', textContent: 'Choose AIS data' }), table),
      h(
        'div',
        { class: 'settings' },
        h('label', {}, 'Latitude of the middle', latitude),
        h('label', {}, 'Longitude of the middle', longitude),
        h('label', { class: 'wide' }, 'Area', size),
      ),
      status,
      bar,
      h('div', { class: 'buttons' }, h('button', { type: 'button', class: 'second', textContent: 'Close', onclick: () => dialog.close() }), form),
    ),
  );
  return dialog;
}
