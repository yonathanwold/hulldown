/** Canvases that stay sharp, and the colors that go on them. */

export interface Sheet {
  ctx: CanvasRenderingContext2D;
  width: number;
  height: number;
}

/** Sizes a canvas to its box on the page and returns it ready to draw on. */
export function sheet(canvas: HTMLCanvasElement): Sheet {
  const ratio = Math.min(window.devicePixelRatio || 1, 2);
  const { clientWidth: width, clientHeight: height } = canvas;
  const [w, h] = [Math.round(width * ratio), Math.round(height * ratio)];
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
  const ctx = canvas.getContext('2d')!;
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  ctx.clearRect(0, 0, width, height);
  return { ctx, width, height };
}

/**
 * The image is gray, and the only colors say what is known about a ship. They are the ones of
 * military maps: blue for identified, yellow for unknown. style.css has the same ones.
 */
export const colors = {
  ink: '#eef3f4',
  quiet: '#98a5aa',
  paper: '#05080a',
  known: '#7cc9ff',
  unknown: '#ffd84d',
};

export const FONT = "'Archivo Variable', 'Helvetica Neue', Arial, sans-serif";

/** Whether the person asked for less movement. */
export const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
