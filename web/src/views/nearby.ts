/** The lines of a table of broadcasts that are near a place. A day of the whole country is far too long to keep. */
export async function nearby(file: Blob, latitude: number, longitude: number, progress: (share: number) => void): Promise<string> {
  const kept: string[] = [];
  let [north, east] = [-1, -1];
  const take = (line: string) => {
    const cells = line.split(',');
    if (north < 0) {
      const names = cells.map((name) => name.trim().toUpperCase());
      [north, east] = [names.findIndex((name) => /^LAT(ITUDE)?$/.test(name)), names.findIndex((name) => /^LON(GITUDE)?$/.test(name))];
      if (north < 0 || east < 0) throw new Error('The table of broadcasts has no LAT and LON columns.');
      kept.push(line);
    } else if (Math.abs(Number(cells[north]) - latitude) < 0.1 && Math.abs(Number(cells[east]) - longitude) < 0.15) {
      kept.push(line);
    }
  };
  const step = 1 << 25;
  const decoder = new TextDecoder();
  let rest = '';
  for (let at = 0; at < file.size; at += step) {
    const lines = (rest + decoder.decode(await file.slice(at, at + step).arrayBuffer(), { stream: true })).split(/\r?\n/);
    rest = lines.pop()!;
    lines.forEach(take);
    progress(Math.min(1, (at + step) / file.size));
    await new Promise((resolve) => setTimeout(resolve));
  }
  if (rest) take(rest);
  return kept.join('\n');
}
