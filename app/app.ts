// Asks the engine, and says what shape its answers have. Nothing is decided here.
import { ask, open } from "local/ferry";

type Series = { id: string; title: string; works: number; cover: string | null; first: string | null; sending: boolean; matched: Matched | null };
type Matched = { kind: string; name: string; release: string | null };
type Work = { title: string; series: string | null; pages: number; release: string | null; cover: string | null; sending: boolean };
type Page = { at: string; row: string; print: string; wide: number; tall: number };
type Row = { id: string; pages: Page[] };

function read(text: string) {
  const answer = JSON.parse(text);
  if (answer && answer.error) throw new Error(answer.error);
  return answer;
}
const act = async (name: string, told: object) => read(await ask({ name, told: JSON.stringify(told) }));

// `_visit` goes up when the folder may have changed, so the answer is asked for again.
export async function home(_visit: number): Promise<string> {
  return read(await open());
}
export async function shelf(after: string, _visit: number): Promise<{ series: Series[]; next: string | null }> {
  const { series, next } = await act("series", { after, most: 60 });
  return { series: series.map((s: Series) => ({ ...s, matched: null })), next };
}
export async function find(words: string, _visit: number): Promise<{ series: Series[]; guess: boolean }> {
  return await act("find", { words, most: 60 });
}
export async function works(series: string, after: string, _visit: number): Promise<{ works: Work[]; next: string | null }> {
  return await act("works", { series, after, most: 60 });
}
export async function chapter(release: string): Promise<{ title: string; series: string | null; pages: Page[]; one: Row[]; book: Row[]; leftward: boolean }> {
  const { title, series, pages, rows, leftward } = await act("pages", { release });
  const all: Page[] = [];
  const book: Row[] = [];
  // Which pages sit side by side was decided by the core. This only cuts the list where it said.
  for (const count of rows) {
    const row = String(all.length + 1);
    const some = pages.slice(all.length, all.length + count).map((p: Page, i: number) => ({ ...p, at: String(all.length + i + 1), row }));
    all.push(...some);
    book.push({ id: row, pages: some });
  }
  return { title, series, pages: all, one: all.map((p) => ({ id: p.at, pages: [p] })), book, leftward };
}
export async function copyFrom(link: string): Promise<{ from: string; copied: number }> {
  return await act("copy", { link });
}
