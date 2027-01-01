/** Runs one scene from its echoes to its ships, and says what's new as it goes. */

import { Scene, length, start } from '../wasm/hulldown_web.js';
import type { Answer, FromWorker, Info, Spot, ToWorker } from './messages';
import type { Source } from './source';
import Worker from './worker?worker';

export interface Watcher {
  info(info: Info): void;
  echoes(gray: Uint8Array, columns: number, rows: number): void;
  rough(pixels: Uint16Array): void;
  /** Done once the pixels aren't needed here anymore. */
  slice(slice: number, pixels: Uint16Array): Promise<void>;
  answer(answer: Answer): void;
  /** Something for the log. */
  note(text: string): void;
  failed(reason: string): void;
}

/** Workers that form slices. More than this only fight over memory. */
const crowd = () => Math.max(1, Math.min(8, (navigator.hardwareConcurrency || 4) - 1));

export class Pass {
  info: Info | null = null;
  /** When the first echoes were asked for, and milliseconds from then to the last slice. */
  began = performance.now();
  took: number | null = null;
  /** How many workers there are, and the milliseconds that each of their blocks took. */
  readonly workers = { count: 0, took: [] as number[] };
  /** The same for the graphics card if there is one, and how far its first block was off in decibels. */
  card: { name: string; took: number[]; off: number | null } | null = null;
  scene: Scene | null = null;
  private readonly hired: Worker[] = [];
  private finder: Worker | null = null;
  private films = new Map<number, (gray: Uint8Array, size: number) => void>();
  private count = 0;
  /** Slices that the page still puts on the graphics card. */
  private readonly showing: Promise<void>[] = [];
  private over = false;

  constructor(
    private readonly source: Source,
    private readonly watcher: Watcher,
  ) {}

  async run() {
    try {
      this.began = performance.now();
      const size = length(await this.source.read(0, start()));
      const description = await this.source.read(0, size);
      if (this.over) return;
      this.scene = new Scene(description);
      const info = JSON.parse(this.scene.info()) as Info;
      this.info = info;
      this.watcher.info(info);
      this.finder = this.hire((message) => this.heard(message));
      this.tell(this.finder, { kind: 'find', description });
      this.form(info, description);
    } catch (error) {
      if (!this.over) this.watcher.failed(error instanceof Error ? error.message : String(error));
    }
  }

  /**
   * Hands out blocks to whoever has time: the workers, and the graphics card if there is one.
   * The card has to get its first block right before it gets more. Once nothing else is left, the
   * workers also form what the card has, so a slow one never holds anything up.
   */
  private form(info: Info, description: Uint8Array) {
    const waiting = info.blocks.map((_, block) => block);
    const onCard = new Set<number>();
    const done = new Set<number>();
    const asked = new Map<Worker, Map<number, (pixels: Uint16Array | null) => void>>();

    const hire = (ready: (worker: Worker) => void, formed: (block: number, took: number, off?: number) => void) => {
      const own = new Map<number, (pixels: Uint16Array | null) => void>();
      const worker = this.hire((message) => {
        if (message.kind === 'ready') {
          if (message.card) this.card = { name: message.card, took: [], off: null };
          ready(worker);
        }
        if (message.kind === 'echoes') this.watcher.echoes(message.gray, message.columns, message.rows);
        if (message.kind === 'failed') this.watcher.failed(message.reason);
        if (message.kind === 'formed') {
          if (!done.has(message.block)) formed(message.block, message.took, message.off);
          own.get(message.block)?.(message.pixels);
        }
        if (message.kind === 'unable') {
          this.watcher.note(message.reason);
          if (message.block !== null) own.get(message.block)?.(null);
        }
      });
      asked.set(worker, own);
      return worker;
    };
    /** Has one block formed, and tells whether that worked. */
    const one = async (worker: Worker, block: number) => {
      const { from, to } = info.blocks[block]!;
      const bytes = await this.source.read(from, to);
      if (this.over) return true;
      if (block === 0) this.tell(worker, { kind: 'echoes', block, bytes, columns: 260, rows: 560 });
      const answer = new Promise<Uint16Array | null>((resolve) => asked.get(worker)!.set(block, resolve));
      this.tell(worker, { kind: 'form', block, bytes }, block === 0 ? [] : [bytes.buffer]);
      const pixels = await answer;
      if (pixels && !done.has(block)) {
        done.add(block);
        this.formed(info, block, pixels, info.blocks.length - done.size);
      }
      return pixels !== null;
    };
    const work = async (worker: Worker) => {
      while (!this.over) {
        let block = waiting.shift();
        if (block === undefined) {
          [block] = onCard;
          if (block === undefined) return;
          onCard.delete(block);
          if (done.has(block)) continue;
        }
        await one(worker, block);
      }
    };
    const draw = async (card: Worker, block: number | undefined) => {
      for (; block !== undefined && !this.over; block = waiting.shift()) {
        onCard.add(block);
        // If it can't, the block stays marked and a worker takes it over.
        if (!(await one(card, block))) return false;
        onCard.delete(block);
      }
      return true;
    };
    const called = (block: number) => {
      const { slice } = info.blocks[block]!;
      return slice === null ? 'Rough look' : `Slice ${slice + 1}`;
    };
    const failed = (error: unknown) => {
      if (!this.over) this.watcher.failed(error instanceof Error ? error.message : String(error));
    };

    const crew = Array.from({ length: Math.min(crowd(), info.blocks.length) }, () => {
      const worker = hire(
        (worker) => work(worker).catch(failed),
        (block, took) => {
          this.workers.took.push(took);
          this.watcher.note(`${called(block)} formed on the processor`);
        },
      );
      this.tell(worker, { kind: 'open', description });
      return worker;
    });
    this.workers.count = crew.length;
    if (!('gpu' in navigator)) return;
    const useCard = async (card: Worker) => {
      try {
        // The rough look is for the others.
        const [first] = waiting.splice(waiting[0] === 0 ? 1 : 0, 1);
        if (first === undefined) return;
        onCard.add(first);
        let fine = await one(card, first);
        if (fine) {
          onCard.delete(first);
          // Two at a time from here on, so that it never waits.
          fine = (await Promise.all([draw(card, waiting.shift()), draw(card, waiting.shift())])).every(Boolean);
        }
        // Somebody has to be there for what it gave back.
        if (!fine) await work(crew[0]!);
      } catch (error) {
        failed(error);
      }
    };
    const card = hire(useCard, (block, took, off) => {
      this.card!.took.push(took);
      if (off !== undefined) {
        this.card!.off = off;
        this.watcher.note(`Graphics card agrees with the processor to ${off.toFixed(0)} dB`);
      }
      this.watcher.note(`${called(block)} formed on the graphics card`);
    });
    this.tell(card, { kind: 'card', description, any: new URLSearchParams(location.search).has('any-card') });
  }

  private formed(info: Info, block: number, pixels: Uint16Array, left: number) {
    if (left === 0) this.took = performance.now() - this.began;
    const { slice } = info.blocks[block]!;
    if (slice === null) {
      this.watcher.rough(pixels);
    } else {
      const shown = this.watcher.slice(slice, pixels);
      this.showing.push(shown.then(() => this.tell(this.finder!, { kind: 'add', slice, pixels }, [pixels.buffer])));
    }
    if (left > 0) return;
    void Promise.all(this.showing).then(() => this.tell(this.finder!, { kind: 'judge' }));
    for (const worker of this.hired) if (worker !== this.finder) worker.terminate();
  }

  private heard(message: FromWorker) {
    if (message.kind === 'answer') this.watcher.answer(message.answer);
    if (message.kind === 'failed') this.watcher.failed(message.reason);
    if (message.kind === 'film') {
      this.films.get(message.id)?.(message.gray, message.size);
      this.films.delete(message.id);
    }
  }

  /** The ground around a spot in eight looks, as gray values one after another. */
  film([east, north]: Spot, size: number): Promise<{ gray: Uint8Array; size: number }> {
    const id = this.count++;
    this.tell(this.finder!, { kind: 'film', id, east, north, size });
    return new Promise((resolve) => this.films.set(id, (gray, size) => resolve({ gray, size })));
  }

  private hire(hear: (message: FromWorker) => void): Worker {
    const worker = new Worker();
    worker.onmessage = ({ data }: MessageEvent<FromWorker>) => {
      if (!this.over) hear(data);
    };
    worker.onerror = (event) => {
      if (!this.over) this.watcher.failed(event.message || 'Something went wrong while forming the picture.');
    };
    this.hired.push(worker);
    return worker;
  }

  private tell(worker: Worker, message: ToWorker, transfer: Transferable[] = []) {
    worker.postMessage(message, transfer);
  }

  stop() {
    this.over = true;
    this.source.cancel();
    this.hired.forEach((worker) => worker.terminate());
    this.scene?.free();
    this.scene = null;
  }
}
