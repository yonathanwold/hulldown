/** Where a scene's bytes come from: the web, the page itself, or a file that was just made. */

export interface Source {
  /** Resolves as soon as those bytes are there. */
  read(from: number, to: number): Promise<Uint8Array>;
  cancel(): void;
}

/** A scene packed on this computer. */
export function held(bytes: Uint8Array): Source {
  return { read: async (from, to) => bytes.slice(from, to), cancel() {} };
}

export function open(file: string): Source {
  const inside = document.getElementById(file);
  return inside ? packed(inside) : streamed(`./scenes/${file}`);
}

/** In the page as base64, where four letters are three bytes. */
function packed(element: Element): Source {
  const text = element.firstChild as Text;
  return {
    async read(from, to) {
      const start = Math.floor(from / 3);
      const bytes = new Uint8Array((Math.ceil(to / 3) - start) * 3);
      // In pieces, so that the page can go on drawing between them.
      for (let at = 0; at < bytes.length; at += PIECE) {
        if (at > 0) await new Promise((next) => setTimeout(next));
        const letters = text.substringData(((start * 3 + at) / 3) * 4, (Math.min(PIECE, bytes.length - at) / 3) * 4);
        bytes.set(decode(letters), at);
      }
      return bytes.slice(from - start * 3, to - start * 3);
    },
    cancel() {},
  };
}

/** Newer browsers do this in no time. */
const quick = (Uint8Array as unknown as { fromBase64?: (letters: string) => Uint8Array }).fromBase64;
const decode = quick?.bind(Uint8Array) ?? ((letters: string) => Uint8Array.from(atob(letters), (letter) => letter.charCodeAt(0)));
/** Bytes decoded at a time, a multiple of three. */
const PIECE = quick ? 786_432 : 98_304;

/** Over the network. The file is laid out so that what comes first is worth the most. */
function streamed(address: string): Source {
  const stop = new AbortController();
  const waiting = new Set<() => void>();
  let bytes = new Uint8Array(1 << 22);
  let there = 0;
  let over = false;
  let problem: Error | null = null;
  const wake = () => waiting.forEach((check) => check());

  const load = async () => {
    const response = await fetch(address, { signal: stop.signal });
    if (!response.ok || !response.body) throw new Error('The scene couldn’t be loaded.');
    const reader = response.body.getReader();
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      if (there + value.length > bytes.length) {
        const larger = new Uint8Array(Math.max(bytes.length * 2, there + value.length));
        larger.set(bytes.subarray(0, there));
        bytes = larger;
      }
      bytes.set(value, there);
      there += value.length;
      wake();
    }
  };
  load()
    .catch((error: Error) => (problem = error))
    .finally(() => {
      over = true;
      wake();
    });

  return {
    read: (from, to) =>
      new Promise((resolve, reject) => {
        const check = () => {
          if (there >= to) resolve(bytes.slice(from, to));
          else if (over) reject(problem ?? new Error('The scene is cut short.'));
          else return;
          waiting.delete(check);
        };
        waiting.add(check);
        check();
      }),
    cancel: () => stop.abort(),
  };
}
