/** A song in the menu, as `scripts/prepare-test-angular.mjs` lists it. */
export interface Song {
  /** The path in `samples/` without `.notare`, such as `personal/my-song`. */
  id: string;
  title: string;
  composer: string;
}

/** The songs copied from `samples/` and its sub folders. */
export async function loadSongs(): Promise<Song[]> {
  return (await get('songs/songs.json')).json() as Promise<Song[]>;
}

/** The bytes of one `.notare` file. */
export async function loadScore(id: string): Promise<ArrayBuffer> {
  return (await get(`songs/${id.split('/').map(encodeURIComponent).join('/')}.notare`)).arrayBuffer();
}

/** The songs of one folder. The name is empty for `samples/` itself. */
export interface Folder {
  name: string;
  songs: Song[];
}

/** The songs by folder, in the order they are listed. */
export function byFolder(songs: Song[]): Folder[] {
  const folders = new Map<string, Song[]>();
  for (const song of songs) {
    const name = song.id.slice(0, Math.max(0, song.id.lastIndexOf('/')));
    folders.set(name, [...(folders.get(name) ?? []), song]);
  }
  return [...folders].map(([name, songs]) => ({ name, songs }));
}

async function get(path: string): Promise<Response> {
  const response = await fetch(new URL(path, document.baseURI));
  if (!response.ok) throw new Error(`${path}: ${response.status} ${response.statusText}`);
  return response;
}
