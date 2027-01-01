/** Forms slices or finds ships off the main thread. One worker does one or the other. */

import init, { Finder, Scene } from '../wasm/hulldown_web.js';
import { Card } from './card';
import type { Answer, FromWorker, ToWorker } from './messages';

const send = (message: FromWorker, transfer: Transferable[] = []) => self.postMessage(message, { transfer });

const ready = init();
let scene: Scene | null = null;
let card: Card | null = null;
/** Whether the card's first slice was right. */
let proven = false;
let finder: Finder | null = null;
/** Messages are handled one after another, though the program takes a moment to start. */
let line: Promise<void> = ready.then(() => undefined);

self.onmessage = ({ data }: MessageEvent<ToWorker>) => {
  line = line.then(() => handle(data)).catch((error: unknown) => {
    send({ kind: 'failed', reason: error instanceof Error ? error.message : String(error) });
  });
};

/** The most that a slice from the graphics card may be off, as a share of its brightness. */
const DOUBT = 1e-3;

/** Forms a block on the graphics card, and gives up on the card if the first one is wrong. */
async function draw(card: Card, block: number, bytes: Uint8Array) {
  const began = performance.now();
  try {
    const pixels = await card.form(block, bytes);
    const took = performance.now() - began;
    let off: number | undefined;
    if (!proven) {
      const share = scene!.check(block, bytes, pixels);
      off = 10 * Math.log10(share);
      if (!(share < DOUBT)) throw new Error(`The graphics card is off by ${off.toFixed(0)} dB.`);
      proven = true;
    }
    send({ kind: 'formed', block, pixels, took, off }, [pixels.buffer]);
  } catch (error) {
    send({ kind: 'unable', block, reason: error instanceof Error ? error.message : String(error) });
  }
}

async function handle(message: ToWorker) {
  switch (message.kind) {
    case 'card':
      scene = new Scene(message.description);
      try {
        card = await Card.open(scene, message.any);
      } catch {
        // An old card or driver.
      }
      send(card ? { kind: 'ready', card: card.name } : { kind: 'unable', block: null, reason: 'There is no graphics card to use.' });
      break;
    case 'open':
      scene = new Scene(message.description);
      send({ kind: 'ready' });
      break;
    case 'form': {
      if (card) {
        // Not waited for, so that the next one can get ready while the card is busy.
        void draw(card, message.block, message.bytes);
        break;
      }
      const began = performance.now();
      const pixels = scene!.form(message.block, message.bytes);
      send({ kind: 'formed', block: message.block, pixels, took: performance.now() - began }, [pixels.buffer]);
      break;
    }
    case 'echoes': {
      const { block, bytes, columns, rows } = message;
      const gray = scene!.echoes(block, bytes, columns, rows);
      send({ kind: 'echoes', gray, columns, rows }, [gray.buffer]);
      break;
    }
    case 'find':
      finder = new Finder(message.description);
      send({ kind: 'ready' });
      break;
    case 'add':
      finder!.add(message.slice, message.pixels);
      break;
    case 'judge':
      send({ kind: 'answer', answer: JSON.parse(finder!.judge()) as Answer });
      break;
    case 'film': {
      const gray = finder!.film(message.east, message.north, message.size);
      send({ kind: 'film', id: message.id, gray, size: Math.sqrt(gray.length / 8) }, [gray.buffer]);
      break;
    }
  }
}
