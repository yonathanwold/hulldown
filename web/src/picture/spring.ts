/** Movement that starts and stops softly, and can be sent elsewhere at any moment. */

export class Spring {
  speed = 0;

  constructor(
    public value: number,
    public goal = value,
    /** Seconds until it has almost arrived. */
    private readonly time = 0.5,
  ) {}

  /** Moves on. Returns whether it did. */
  step(seconds: number): boolean {
    const off = this.value - this.goal;
    if (off === 0 && this.speed === 0) return false;
    // Critically damped: as fast as it can go without overshooting.
    const rate = 2 / this.time;
    const x = rate * seconds;
    const fade = 1 / (1 + x + 0.48 * x * x + 0.235 * x * x * x);
    const pull = (this.speed + rate * off) * seconds;
    this.speed = (this.speed - rate * pull) * fade;
    this.value = this.goal + (off + pull) * fade;
    return true;
  }

  /** Stops where it is, or somewhere else. */
  rest(value = this.value) {
    this.value = this.goal = value;
    this.speed = 0;
  }

  /** Whether what is left is too little to see. */
  near(least: number): boolean {
    return Math.abs(this.value - this.goal) < least && Math.abs(this.speed) < least * 4;
  }
}

const within = (x: number) => Math.max(0, Math.min(1, x));

/** From 0 to 1, slow at both ends. */
export const ease = (x: number) => {
  const t = within(x);
  return t * t * t * (t * (t * 6 - 15) + 10);
};

/** From 0 to 1, quick at first and then settling. */
export const settle = (x: number) => (x >= 1 ? 1 : 1 - 2 ** (-10 * within(x)));
