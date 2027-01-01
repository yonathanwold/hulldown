/** One pass of a satellite: it comes in, turns into an image, and the ships in it get their signs. */

import { calm, sheet } from '../canvas';
import { h, icon, say } from '../dom';
import { type Camera, type Chosen, type Filter, type Shown, Lens, Marks, known } from '../picture/marks';
import { type Corners, Picture } from '../picture/picture';
import { Spring, ease } from '../picture/spring';
import type { Answer, Info, Sighting, Spot } from '../radar/messages';
import { Pass } from '../radar/pass';
import { held, open } from '../radar/source';
import { count, outcome, tracks } from '../radar/tracks';
import { type Item, scenes, when } from '../scenes';
import { type Details, details } from './details';
import { Focus } from './focus';
import { List, symbol } from './list';
import { Loading } from './loading';
import { Processing } from './processing';
import type { View } from './view';

const PLUS = 'M9.1 3.5h1.8v5.6h5.6v1.8h-5.6v5.6H9.1v-5.6H3.5V9.1h5.6z';
const MINUS = 'M3.5 9.1h13v1.8h-13z';
const FIT = 'M3 3h5v1.8H4.8V8H3zM12 3h5v5h-1.8V4.8H12zM3 12h1.8v3.2H8V17H3zM15.2 12H17v5h-5v-1.8h3.2z';
const DOWN = 'M4.6 7.3 10 12.7l5.4-5.4 1.2 1.2L10 15.1 3.4 8.5z';

/** Seconds: the least that the satellite takes, the way up into the full image, and the wait before the first ship. */
const [PASS, RISE, LINGER] = [2.6, 1.7, 1.4];
/** Slices from which on the image is worth showing again, besides all of them. */
const STAGES = [1, 4, 8];

type Phase = 'forming' | 'rising' | 'open' | 'failed';

export class SceneView implements View {
  readonly title: string;
  readonly element: HTMLElement;
  readonly actions: HTMLElement[];

  private readonly pass: Pass;
  private picture: Picture | null = null;
  private info: Info | null = null;
  private answer: Answer | null = null;
  private marks: Marks | null = null;
  /** Detections that aren't fixed structures. */
  private ships: Sighting[] = [];

  private phase: Phase = 'forming';
  /** Which slices are on the graphics card, and how many of them the image shows. */
  private readonly there: boolean[] = [];
  private showing = 0;
  private blocks = 0;
  /** How far the satellite has come, how far the echoes have turned into an image, and how far that has come up. */
  private readonly flown = new Spring(0, 0, 0.7);
  private formed = 0;
  private risen = 0;
  private faded = 0;

  private readonly east = new Spring(0);
  private readonly north = new Spring(0);
  /** The logarithm of the scale, so that zooming feels even. */
  private readonly zoom = new Spring(0);
  /** A place on the ground that stays under the pointer while the zoom changes. */
  private anchor: { ground: Spot; x: number; y: number } | null = null;
  private touched = false;

  private readonly shown: Shown = { since: 0, corrected: 1, filter: 'all', fixed: false, chosen: null, pointed: null, covered: [] };
  private readonly corrected = new Spring(1, 1, 0.9);
  private detail: Details | null = null;
  /** Seconds until something happens by itself, unless somebody does something first. */
  private readonly plans: { wait: number; go: () => void }[] = [];
  private dirty = true;

  private readonly stage = h('div', { class: 'stage' });
  private readonly overlay = h('canvas', { class: 'marks' });
  private readonly loading: Loading;
  private readonly headline = h('h1', {});
  private readonly result = h('section', { class: 'result' });
  private readonly pills = h('div', { class: 'pills', attrs: { role: 'group', 'aria-label': 'Which ships to show' } });
  private readonly card = h('section', { class: 'card', inert: true, attrs: { 'aria-live': 'polite' } });
  private readonly list: List;
  private readonly focus: Focus;
  private readonly processing = new Processing(() => this.pass);

  constructor(
    private readonly item: Item,
    /** The ship to go to right away, such as T07. */
    private readonly target = '',
  ) {
    this.title = `${item.title} · Hulldown`;
    this.loading = new Loading(item.title, item.lead);
    this.list = new List({
      choose: (one) => this.choose(one),
      point: (one) => this.point(one),
      fixed: (on) => {
        this.shown.fixed = on;
        this.dirty = true;
      },
    });
    const tool = (path: string, label: string, onclick: () => void) => h('button', { type: 'button', class: 'plain', title: label, attrs: { 'aria-label': label }, onclick }, icon(path));
    this.focus = new Focus(
      () => this.touch(),
      tool(MINUS, 'Zoom out', () => this.zoomBy(1 / 1.7)),
      tool(PLUS, 'Zoom in', () => this.zoomBy(1.7)),
      tool(FIT, 'Show everything', () => this.home()),
    );
    const others = h('div', { class: 'floating places', id: 'places', popover: 'auto' }, h('ul', {}, ...scenes.map((one) => h('li', {}, place(one, one.id === item.id)))));
    const change = h('button', { type: 'button', class: 'text', attrs: { popovertarget: 'places' } }, h('b', { textContent: item.title }), icon(DOWN));
    this.stage.append(this.overlay);
    this.result.append(h('div', { class: 'where' }, change, h('span', { textContent: when(item) })), this.headline, this.pills);
    this.element = h(
      'main',
      { class: 'scene', data: { phase: 'forming' } },
      this.stage,
      h('div', { class: 'shade' }),
      this.result,
      this.focus.element,
      this.card,
      this.list.element,
      others,
      this.processing.panel,
      this.loading.element,
    );
    this.actions = [this.processing.button];
    this.gestures();
    this.loading.say('Getting the echoes');
    this.pass = new Pass(typeof item.file === 'string' ? open(item.file) : held(item.file), {
      info: (info) => this.begin(info),
      echoes: (gray, columns, rows) => this.picture?.setEchoes(gray, columns, rows),
      rough: (pixels) => {
        this.picture?.setRough(pixels);
        this.blocks++;
      },
      slice: async (slice, pixels) => {
        this.blocks++;
        await this.picture?.setSlice(slice, pixels);
        this.there[slice] = true;
      },
      answer: (answer) => this.receive(answer),
      note: (text) => this.processing.note(text),
      failed: (reason) => this.fail(reason),
    });
    void this.pass.run();
  }

  private begin(info: Info) {
    this.info = info;
    try {
      this.picture = new Picture(info);
    } catch (error) {
      this.fail((error as Error).message);
      return;
    }
    this.picture.canvas.className = 'picture';
    this.stage.prepend(this.picture.canvas);
    this.there.length = info.blocks.length - 1;
    this.there.fill(false);
    this.focus.begin(info);
    this.processing.note(`${this.item.title} opened`);
  }

  /** Whether there are any broadcasts to compare with. */
  private get compared() {
    return (this.info?.broadcasts ?? 0) > 0;
  }

  private receive(answer: Answer) {
    const { info, item } = this;
    this.answer = answer;
    this.ships = tracks(answer, this.compared);
    this.marks = new Marks(answer, this.ships);
    this.list.set(answer, this.ships, info!, item.zone);
    this.processing.note(`${this.ships.length} ships, ${answer.sightings.length - this.ships.length} fixed structures`);
    if (this.compared) this.processing.note(`${answer.vessels.length} AIS reports compared`);
    say(this.headline, outcome(this.ships, this.compared));
    const silent = count(this.ships, 'silent');
    const pill = (filter: Filter, ...inside: (Node | string)[]) => {
      const button: HTMLButtonElement = h('button', { type: 'button', attrs: { 'aria-pressed': String(filter === 'all') }, onclick: () => this.filter(filter, button) }, ...inside);
      return button;
    };
    this.pills.replaceChildren(
      ...(this.compared
        ? [pill('all', `All ${this.ships.length}`), pill('unknown', symbol('unknown'), `${silent} unknown`), pill('known', symbol('known'), `${this.ships.length - silent} identified`)]
        : []),
      h('button', { type: 'button', class: 'list-button', textContent: 'List', onclick: () => this.showList() }),
    );
  }

  private fail(reason: string) {
    this.phase = 'failed';
    this.element.dataset.phase = 'failed';
    this.loading.element.replaceChildren(
      h('div', { class: 'failure' }, h('h1', { textContent: 'This scene can’t be shown' }), h('p', { textContent: reason }), h('a', { class: 'button', href: '#/', textContent: 'Back to the start' })),
    );
  }

  // ---- What happens by itself ----

  /** The picture, once it can be drawn. */
  private get live() {
    try {
      return this.picture?.ready() ? this.picture : null;
    } catch (error) {
      this.fail((error as Error).message);
      return null;
    }
  }

  frame(seconds: number) {
    const { phase, info, shown } = this;
    if (phase === 'failed') return;
    const picture = this.live;
    const still = calm();
    if (picture) {
      if (picture.step(seconds, still || document.hidden)) this.dirty = true;
      this.sharpen();
    }
    if (phase !== 'open') this.arrive(seconds, still);
    else {
      for (const plan of this.plans) plan.wait -= seconds;
      while (this.plans[0] && this.plans[0].wait <= 0) this.plans.shift()!.go();
    }
    if (this.phase === 'open') {
      shown.since += still ? 100 : seconds;
      this.focus.frame(seconds);
      if (still ? this.corrected.value !== this.corrected.goal : this.corrected.step(seconds)) {
        if (still || this.corrected.near(0.0005)) this.corrected.rest(this.corrected.goal);
        shown.corrected = this.corrected.value;
        this.detail?.corrected?.(shown.corrected);
        this.dirty = true;
      }
      if (this.marks?.step(seconds, shown, still)) this.dirty = true;
      this.follow(seconds, still);
    }
    if (info && this.dirty) this.draw();
  }

  /** Has the image use the slices that it should by now, once it's done with the last change. */
  private sharpen() {
    const { picture, there } = this;
    const scene = this.pass.scene;
    if (!picture || !scene || picture.changing) return;
    const all = there.length;
    if (this.phase === 'open') {
      if (this.focus.count === this.showing) return;
      this.showing = this.focus.count;
      // From the middle of the pass outward.
      const from = Math.floor((all - this.showing) / 2);
      picture.sum(from, from + this.showing, scene.shares(from, from + this.showing), calm() ? 0 : this.focus.pace);
      return;
    }
    // The longest run without a gap, so that all of it can be added up.
    let [from, to] = [0, 0];
    for (let i = 0, start = 0; i <= all; i++) {
      if (there[i]) continue;
      if (i - start > to - from) [from, to] = [start, i];
      start = i + 1;
    }
    const stage = to - from === all ? all : (STAGES.findLast((stage) => stage <= to - from) ?? 0);
    if (stage <= this.showing) return;
    this.showing = stage;
    picture.sum(from, to, scene.shares(from, to), calm() ? 0 : 0.9);
  }

  /** The satellite passes, and then the ground comes up and fills the window. */
  private arrive(seconds: number, still: boolean) {
    const { info, live: picture, flown, loading } = this;
    this.faded = Math.min(1, this.faded + seconds / 0.7);
    this.dirty = true;
    const { clientWidth: width, clientHeight: height } = this.stage;
    if (info && picture) {
      flown.goal = Math.min(this.blocks / info.blocks.length, flown.goal + seconds / PASS);
      flown.step(seconds);
      if (this.blocks > 0) this.formed = Math.min(1, this.formed + seconds / 1.2);
      const added = Math.min(info.pulses, Math.round(info.pulses * flown.value));
      if (this.phase === 'forming') loading.say(flown.value < 0.985 ? `${added.toLocaleString('en-US')} of ${info.pulses.toLocaleString('en-US')} echoes added up` : this.answer ? outcome(this.ships, this.compared) : 'Looking for ships');
      if (this.phase === 'forming' && (still || flown.value > 0.985) && this.answer && this.showing === this.there.length && !picture.changing) {
        this.phase = 'rising';
        this.element.dataset.phase = 'rising';
        this.fit();
        this.focus.ready();
      }
      if (this.phase === 'rising') {
        this.risen = still ? 1 : Math.min(1, this.risen + seconds / RISE);
        if (this.risen > 0.62) this.element.dataset.phase = 'open';
        if (this.risen === 1) this.land();
      }
    }
    loading.draw(width, height, still ? 1 : flown.value, ease(this.faded) * (1 - ease(this.risen * 2.2)));
  }

  private land() {
    this.phase = 'open';
    this.loading.element.remove();
    const target = this.ships.find((ship) => ship.track === this.target);
    if (target) return this.choose(target);
    const [first] = this.item.notice;
    const vessel = first && this.answer!.vessels.find((one) => one.name === first.vessel);
    const ship = vessel?.sighting != null ? this.answer!.sightings[vessel.sighting]! : null;
    if (!ship || calm() || this.touched) return;
    // One ship tells the story. If radar draws it in the wrong place, that shows before it's put right.
    this.plans.push({
      wait: this.marks!.landing + LINGER,
      go: () => {
        this.corrected.goal = 0;
        this.choose(ship, false);
      },
    });
    this.plans.push({ wait: this.marks!.landing + LINGER + 3.4, go: () => this.correct(true) });
  }

  /** Somebody took over. */
  private touch() {
    if (this.plans.length === 1) this.corrected.goal = 1;
    this.plans.length = 0;
    this.touched = true;
  }

  // ---- The camera ----

  private get camera(): Camera {
    return { east: this.east.value, north: this.north.value, scale: Math.exp(this.zoom.value) };
  }

  private get lens() {
    return new Lens(this.camera, this.stage.clientWidth, this.stage.clientHeight);
  }

  private follow(seconds: number, still: boolean) {
    const { east, north, zoom, anchor } = this;
    if (still) for (const one of [east, north, zoom]) if (one.value !== one.goal) this.dirty = true;
    if (still) return [east, north, zoom].forEach((one) => one.rest(one.goal));
    if (zoom.step(seconds)) this.dirty = true;
    if (zoom.near(0.0004)) zoom.rest(zoom.goal);
    if (anchor) {
      const scale = Math.exp(zoom.value);
      east.rest(anchor.ground[0] - (anchor.x - this.stage.clientWidth / 2) / scale);
      north.rest(anchor.ground[1] + (anchor.y - this.stage.clientHeight / 2) / scale);
      if (zoom.value === zoom.goal) this.anchor = null;
      return;
    }
    const least = 0.05 / Math.exp(zoom.value);
    for (const one of [east, north]) {
      if (one.step(seconds)) this.dirty = true;
      if (one.near(least)) one.rest(one.goal);
    }
  }

  private draw() {
    const { live: picture, info, overlay, loading, risen, shown } = this;
    if (!picture || !info) return;
    this.dirty = false;
    const { lens } = this;
    const [e, n] = [(info.columns * info.spacing) / 2, (info.rows * info.spacing) / 2];
    let corners: Corners = [lens.screen([-e, n]), lens.screen([e, n]), lens.screen([e, -n]), lens.screen([-e, -n])];
    const up = ease(risen);
    if (this.phase !== 'open' && !calm()) {
      const lying = loading.corners(lens.width, lens.height);
      corners = corners.map((dot, i) => dot.map((to, k) => lying[i]![k]! + (to - lying[i]![k]!) * up)) as Corners;
    }
    picture.draw({ corners, raw: 1 - ease(this.formed), shown: ease(this.faded) * (this.phase === 'open' || !calm() ? 1 : 0.35), soft: 0.012 + 0.05 * up });
    if (!this.marks || shown.since === 0) return;
    const slid = this.room.left;
    shown.covered = [this.result, this.focus.element].map(({ offsetLeft: x, offsetTop: y, offsetWidth: w, offsetHeight: h }, i) => [i ? x : x + slid, y, i ? x + w : x + slid + w, y + h]);
    this.marks.draw(sheet(overlay), this.camera, shown);
  }

  /** What the panels leave free of the stage, from each side. */
  private get room() {
    const narrow = this.stage.clientWidth <= 860;
    const card = !this.card.inert;
    return { left: this.list.open && !narrow ? 340 : 0, right: card && !narrow ? 412 : 0, top: 64, bottom: narrow ? (card ? this.stage.clientHeight * 0.5 : 210) : card ? 130 : 0 };
  }

  /** Goes to where all ships are in view. If that leaves much of a wide window empty, to where most are and the image fills it. */
  private fit(slowly = false, everything = false) {
    const { info, ships } = this;
    const { clientWidth: width, clientHeight: height } = this.stage;
    if (!info || !width) return;
    const [wide, high] = [info.columns * info.spacing, info.rows * info.spacing];
    const spots = ships.length ? ships.map((ship) => ship.place) : [[0, 0] as Spot];
    const reach = (k: 0 | 1, size: number) => {
      const [low, top] = [Math.min(...spots.map((spot) => spot[k])), Math.max(...spots.map((spot) => spot[k]))];
      return [low, top, Math.max(top - low, size * 0.4)] as const;
    };
    const [west, east, across] = reach(0, wide);
    const [south, north, down] = reach(1, high);
    const { bottom } = this.room;
    const all = Math.min(width / wide, height / high);
    let scale = Math.max(all, Math.min(Math.max(width / wide, height / high) * 1.02, (width - 190) / across, (height - 110 - bottom) / down));
    let row = (south + north) / 2;
    if (!everything && width > height && scale * wide < width * 0.75) {
      scale = (width / wide) * 1.02;
      const half = (height - 220) / 2 / scale;
      const seen = (at: number) => spots.filter((spot) => Math.abs(spot[1] - at) < half).length;
      const rows = spots.flatMap((spot) => [spot[1] - half + 1, spot[1] + half - 1]);
      row = rows.reduce((best, at) => (seen(at) > seen(best) ? at : best)) - 50 / scale;
    }
    // Never past the end of the image, as long as it is larger than the window.
    const hold = (middle: number, size: number, window: number) => {
      const slack = Math.max(0, size / 2 - window / 2 / scale);
      return Math.max(-slack, Math.min(slack, middle));
    };
    const goals = [hold((west + east) / 2, wide, width), hold(row, high, height - bottom) - (bottom - 24) / 2 / scale, Math.log(scale)];
    this.anchor = null;
    [this.east, this.north, this.zoom].forEach((one, i) => {
      if (slowly) one.goal = goals[i]!;
      else one.rest(goals[i]);
    });
    this.dirty = true;
  }

  private home() {
    this.choose(null);
    this.touched = false;
    this.fit(true, true);
  }

  private limit = (scale: number) => Math.max(Math.log(0.12), Math.min(Math.log(8), scale));

  private zoomBy(by: number, x = this.stage.clientWidth / 2, y = this.stage.clientHeight / 2, now = false) {
    this.touch();
    this.anchor = { ground: this.lens.ground(x, y), x, y };
    this.zoom.goal = this.limit(this.zoom.goal + Math.log(by));
    if (now) this.zoom.rest(this.zoom.goal);
    this.dirty = true;
  }

  // ---- Choosing ----

  private choose(one: Chosen, touched = true) {
    if (touched) this.touch();
    const { shown, item, card, answer } = this;
    if (shown.chosen === one) return;
    if (one && 'corners' in one && shown.filter !== 'all' && (shown.filter === 'known') !== known(one)) this.filter('all');
    shown.chosen = one;
    this.dirty = true;
    this.list.mark(one);
    if (touched && this.corrected.goal === 0 && !one) this.corrected.goal = 1;
    history.replaceState(null, '', `#/scene/${item.id}${one && 'corners' in one ? `/${one.track}` : ''}`);
    card.inert = !one;
    this.element.toggleAttribute('data-card', one !== null);
    if (!one || !answer) return this.fit(true);
    const own = 'corners' in one ? (known(one) ? answer.vessels[one.matches[0]!.vessel]! : null) : one;
    this.detail = details(one, {
      answer,
      pass: this.pass,
      notice: item.notice.find(({ vessel }) => vessel === own?.name)?.text,
      close: () => this.choose(null),
      choose: (other) => this.choose(other),
      corrected: this.corrected.goal === 1,
      correct: (on) => {
        this.touch();
        this.corrected.goal = Number(on);
      },
    });
    this.detail.corrected?.(this.corrected.value);
    card.replaceChildren(this.detail.element);
    card.scrollTop = 0;
    if (this.stage.clientWidth <= 860) this.list.toggle(false);
    this.approach(one, own ? own.place : null);
  }

  private correct(on: boolean) {
    this.corrected.goal = Number(on);
    this.card.querySelector('[role="switch"]')?.setAttribute('aria-checked', String(on));
  }

  /** Glides to a ship, and keeps the place where it said it was in view as well. */
  private approach(one: NonNullable<Chosen>, reported: Spot | null) {
    const { clientWidth: width, clientHeight: height } = this.stage;
    const at = 'corners' in one ? one.place : one.drawn;
    const other = reported ?? at;
    const { left, right, top, bottom } = this.room;
    const [wide, high] = [width - left - right, height - top - bottom];
    const size = Math.max(one.length, 60) * 2.3 + Math.hypot(at[0] - other[0], at[1] - other[1]);
    const scale = Math.min(2, Math.min(wide, high) / size);
    this.anchor = null;
    this.zoom.goal = Math.log(scale);
    this.east.goal = (at[0] + other[0]) / 2 - (left + wide / 2 - width / 2) / scale;
    this.north.goal = (at[1] + other[1]) / 2 + (top + high / 2 - height / 2) / scale;
  }

  private filter(filter: Filter, button = this.pills.firstElementChild) {
    this.touch();
    this.shown.filter = filter;
    for (const other of this.pills.querySelectorAll('[aria-pressed]')) other.setAttribute('aria-pressed', String(other === button));
    const { chosen } = this.shown;
    if (filter !== 'all' && chosen && (!('corners' in chosen) || (filter === 'known') !== known(chosen))) this.choose(null);
    this.dirty = true;
  }

  private showList() {
    this.touch();
    this.list.toggle();
    this.dirty = true;
  }

  private point(one: Chosen) {
    if (this.shown.pointed === one) return;
    this.shown.pointed = one;
    this.list.point(one);
    this.stage.style.cursor = one ? 'pointer' : '';
    this.dirty = true;
  }

  private gestures() {
    const { stage } = this;
    const fingers = new Map<number, [number, number]>();
    let moved = 0;
    /** Meters in a second, for gliding on after letting go. */
    let speed: Spot = [0, 0];
    let last = 0;
    const place = (event: PointerEvent | WheelEvent | MouseEvent): [number, number] => {
      const box = stage.getBoundingClientRect();
      return [event.clientX - box.left, event.clientY - box.top];
    };
    stage.addEventListener('pointerdown', (event) => {
      if (event.button > 0 || this.phase !== 'open') return;
      stage.setPointerCapture(event.pointerId);
      fingers.set(event.pointerId, place(event));
      if (fingers.size === 1) moved = 0;
      speed = [0, 0];
      last = event.timeStamp;
    });
    stage.addEventListener('pointermove', (event) => {
      const [x, y] = place(event);
      const from = fingers.get(event.pointerId);
      if (!from) {
        if (this.phase === 'open') this.point(this.marks!.find(this.lens, x, y, this.shown.filter));
        return;
      }
      const spread = () => {
        const [a, b] = [...fingers.values()];
        return a && b ? Math.hypot(a[0] - b[0], a[1] - b[1]) : 0;
      };
      const before = spread();
      fingers.set(event.pointerId, [x, y]);
      moved += Math.hypot(x - from[0], y - from[1]);
      if (moved < 5) return;
      stage.dataset.dragging = '';
      this.touch();
      this.anchor = null;
      const { scale } = this.camera;
      const by: Spot = [-(x - from[0]) / scale / fingers.size, (y - from[1]) / scale / fingers.size];
      this.east.rest(this.east.value + by[0]);
      this.north.rest(this.north.value + by[1]);
      this.zoom.rest();
      const passed = Math.max(1, event.timeStamp - last) / 1000;
      last = event.timeStamp;
      const share = Math.min(1, passed / 0.05);
      speed = [0, 1].map((k) => speed[k]! + (by[k]! / passed - speed[k]!) * share) as Spot;
      if (before > 0) this.zoomBy(spread() / before, x, y, true);
      this.dirty = true;
    });
    const up = (event: PointerEvent) => {
      if (!fingers.delete(event.pointerId)) return;
      delete stage.dataset.dragging;
      if (moved < 5 && event.type === 'pointerup') this.choose(this.marks!.find(this.lens, ...place(event), this.shown.filter));
      else if (fingers.size === 0 && event.timeStamp - last < 60 && !calm()) {
        // Glides on for a moment, but not out of the image.
        const { info } = this;
        [this.east, this.north].forEach((one, k) => {
          const end = ((k ? info!.rows : info!.columns) * info!.spacing) / 2;
          one.speed = speed[k]!;
          one.goal = Math.max(-end, Math.min(end, one.value + speed[k]! * 0.22));
        });
      }
    };
    stage.addEventListener('pointerup', up);
    stage.addEventListener('pointercancel', up);
    stage.addEventListener('pointerleave', () => this.point(null));
    stage.addEventListener('dblclick', (event) => this.phase === 'open' && this.zoomBy(2, ...place(event)));
    stage.addEventListener(
      'wheel',
      (event) => {
        event.preventDefault();
        if (this.phase !== 'open') return;
        const size = event.deltaMode === 1 ? 30 : 1;
        this.zoomBy(Math.exp((-event.deltaY * size) / 420), ...place(event));
      },
      { passive: false },
    );
  }

  resized() {
    if (this.phase === 'failed') return;
    const { chosen } = this.shown;
    if (this.risen > 0 && !chosen && !this.touched) this.fit();
    this.dirty = true;
  }

  key(event: KeyboardEvent) {
    if (this.phase !== 'open' || event.target instanceof HTMLInputElement) return;
    const step = 90 / Math.exp(this.zoom.value);
    const move = (one: Spring, by: number) => {
      this.touch();
      this.anchor = null;
      one.goal += by;
    };
    const moves: Record<string, () => void> = {
      '+': () => this.zoomBy(1.6),
      '=': () => this.zoomBy(1.6),
      '-': () => this.zoomBy(1 / 1.6),
      '0': () => this.home(),
      Escape: () => (this.list.open ? this.list.toggle(false) : this.choose(null)),
      ArrowLeft: () => move(this.east, -step),
      ArrowRight: () => move(this.east, step),
      ArrowUp: () => move(this.north, step),
      ArrowDown: () => move(this.north, -step),
    };
    if (!moves[event.key]) return;
    moves[event.key]!();
    event.preventDefault();
  }

  leave() {
    this.pass.stop();
    this.picture?.close();
  }
}

/** A link to another scene, with a small picture. */
function place(item: Item, here: boolean) {
  return h(
    'a',
    { href: `#/scene/${item.id}`, ...(here && { onclick: (event: Event) => event.preventDefault() }), attrs: here ? { 'aria-current': 'true' } : {} },
    h('img', { src: item.thumb, alt: '', width: 96, height: 60 }),
    h('span', {}, h('b', { textContent: item.title }), h('small', { textContent: item.result ? `${item.result[0]} ships, ${item.result[1]} unknown` : when(item) })),
  );
}
