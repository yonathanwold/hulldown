/** Two small figures to play with on the page that explains it all. */

import { FONT, colors, sheet } from '../canvas';
import { h, say } from '../dom';

/** Echoes from a few points, added up over more and more of a pass. */
export class LiningUp {
  readonly element: HTMLElement;
  private readonly canvas = h('canvas', {});
  private readonly note = h('figcaption', {});
  private readonly slider = h('input', { type: 'range', min: '1', max: '60', value: '1', attrs: { 'aria-label': 'Pulses added up' } });
  private readonly small = document.createElement('canvas');
  private dirty = true;

  constructor() {
    this.slider.oninput = () => (this.dirty = true);
    this.element = h('figure', {}, this.canvas, this.slider, this.note);
  }

  frame() {
    if (!this.dirty || !this.canvas.clientWidth) return;
    this.dirty = false;
    const pulses = this.slider.valueAsNumber;
    const { ctx, width, height } = sheet(this.canvas);
    const rows = 84;
    const columns = Math.round((rows * width) / height);
    const points = [[-0.62, 0.3, 1], [-0.5, 0.12, 0.8], [-0.38, -0.06, 0.9], [0.45, -0.25, 1], [0.7, 0.45, 0.6]] as const;
    const real = new Float32Array(rows * columns);
    const imaginary = new Float32Array(rows * columns);
    const wave = 0.062;
    for (let k = 0; k < pulses; k++) {
      // The satellite moves on between pulses, so each one looks from a slightly different side.
      const angle = 0.5 + (k - (pulses - 1) / 2) * 0.012;
      const [c, s] = [Math.cos(angle), Math.sin(angle)];
      for (let y = 0, i = 0; y < rows; y++) {
        for (let x = 0; x < columns; x++, i++) {
          const near = ((x - columns / 2) / (rows / 2)) * c + (1 - y / (rows / 2)) * s;
          for (const [px, py, bright] of points) {
            const off = near - px * c - py * s;
            const t = off * 14;
            if (t > 3 || t < -3) continue;
            const size = bright * Math.exp(-t * t);
            const turn = (4 * Math.PI * off) / wave;
            real[i]! += size * Math.cos(turn);
            imaginary[i]! += size * Math.sin(turn);
          }
        }
      }
    }
    [this.small.width, this.small.height] = [columns, rows];
    const brush = this.small.getContext('2d')!;
    const image = brush.createImageData(columns, rows);
    for (let i = 0; i < real.length; i++) {
      const value = Math.min(1, Math.hypot(real[i]!, imaginary[i]!) / pulses) ** 0.8 * 235;
      image.data.set([10 + value, 11 + value, 13 + value, 255], i * 4);
    }
    brush.putImageData(image, 0, 0);
    ctx.imageSmoothingEnabled = true;
    ctx.drawImage(this.small, 0, 0, width, height);
    say(
      this.note,
      pulses === 1
        ? 'One pulse only tells how far away something is, so every point becomes a stripe.'
        : pulses < 20
          ? `${pulses} pulses, each from a slightly different side. The stripes start to cancel where nothing is.`
          : `${pulses} pulses. Five points are left: that’s the image.`,
    );
  }

  changed() {
    this.dirty = true;
  }
}

/** Where radar draws a ship that moves. */
export class WrongPlace {
  readonly element: HTMLElement;
  private readonly canvas = h('canvas', {});
  private readonly note = h('figcaption', {});
  private readonly slider = h('input', { type: 'range', min: '0', max: '15', step: '0.5', value: '7', attrs: { 'aria-label': 'Speed in knots' } });
  private dirty = true;

  constructor() {
    this.slider.oninput = () => (this.dirty = true);
    this.element = h('figure', {}, this.canvas, this.slider, this.note);
  }

  frame() {
    if (!this.dirty || !this.canvas.clientWidth) return;
    this.dirty = false;
    const knots = this.slider.valueAsNumber;
    const { ctx, width, height } = sheet(this.canvas);
    // From the Los Angeles pass: 960 km away, 7.6 km/s, looking down at 50 degrees, sailing 40 degrees off its line of sight.
    const off = (knots * 0.5144 * Math.cos(0.87) * Math.cos(0.7) * 960) / 7.6;
    const scale = (width - 170) / 560;
    const [x, y] = [70, height * 0.62];
    ctx.strokeStyle = colors.quiet;
    ctx.fillStyle = colors.quiet;
    ctx.font = `13px ${FONT}`;
    ctx.lineWidth = 1.4;
    ctx.setLineDash([2, 5]);
    ctx.beginPath();
    ctx.moveTo(24, y);
    ctx.lineTo(width - 24, y);
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.fillText('The satellite’s path', 24, 22);
    ctx.beginPath();
    ctx.moveTo(150, 18);
    ctx.lineTo(194, 18);
    ctx.lineTo(188, 14);
    ctx.moveTo(194, 18);
    ctx.lineTo(188, 22);
    ctx.stroke();
    const ship = (x: number, color: string, filled: boolean) => {
      ctx.save();
      ctx.translate(x, y);
      ctx.rotate(-0.87);
      ctx.beginPath();
      ctx.moveTo(24, 0);
      ctx.quadraticCurveTo(14, -7, 6, -7);
      ctx.lineTo(-22, -7);
      ctx.lineTo(-22, 7);
      ctx.lineTo(6, 7);
      ctx.quadraticCurveTo(14, 7, 24, 0);
      ctx.closePath();
      if (filled) {
        ctx.fillStyle = color;
        ctx.fill();
      }
      ctx.strokeStyle = color;
      ctx.stroke();
      ctx.restore();
    };
    ship(x, colors.known, false);
    ship(x + off * scale, colors.ink, true);
    ctx.textAlign = 'center';
    ctx.fillStyle = colors.known;
    ctx.fillText('where it is', x, y + 46);
    if (off * scale > 88) {
      ctx.fillStyle = colors.ink;
      ctx.fillText('where it’s drawn', x + off * scale, y + 46);
    }
    ctx.textAlign = 'start';
    say(this.note, knots === 0 ? 'A ship at anchor is drawn where it is.' : `At ${knots} knots, this one is drawn ${Math.round(off)} m from where it is.`);
  }

  changed() {
    this.dirty = true;
  }
}
