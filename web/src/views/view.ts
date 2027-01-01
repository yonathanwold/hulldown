/** One page of the app. */
export interface View {
  title: string;
  element: HTMLElement;
  /** What goes at the end of the bar on top. */
  actions?: HTMLElement[];
  /** Called for every picture on the screen, with the seconds since the last one. */
  frame?(seconds: number): void;
  /** The window or its fonts changed. */
  resized?(): void;
  key?(event: KeyboardEvent): void;
  leave?(): void;
}
