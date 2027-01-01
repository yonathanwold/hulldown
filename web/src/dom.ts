/** Building pages without a framework: one function that makes an element. */

type Child = Node | string | null | undefined | false;
type Props<K extends keyof HTMLElementTagNameMap> = Partial<Omit<HTMLElementTagNameMap[K], 'style' | 'dataset'>> & {
  class?: string;
  data?: Record<string, string>;
  /** Attributes that have no property of their own, such as aria-label. */
  attrs?: Record<string, string>;
};

export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Props<K> = {},
  ...children: Child[]
): HTMLElementTagNameMap[K] {
  const { class: name, data, attrs, ...rest } = props;
  const element = Object.assign(document.createElement(tag), rest);
  if (name) element.className = name;
  Object.assign(element.dataset, data);
  for (const [key, value] of Object.entries(attrs ?? {})) element.setAttribute(key, value);
  element.append(...children.filter((c): c is Node | string => Boolean(c)));
  return element;
}

/** Changes an element's text only if it differs, which costs nothing if not. */
export function say(element: Element, text: string) {
  if (element.textContent !== text) element.textContent = text;
}

/** An icon from a path on a 20 by 20 grid. */
export function icon(path: string, name = '') {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 20 20');
  svg.setAttribute('aria-hidden', 'true');
  if (name) svg.classList.add(name);
  const shape = document.createElementNS('http://www.w3.org/2000/svg', 'path');
  shape.setAttribute('d', path);
  svg.append(shape);
  return svg;
}
