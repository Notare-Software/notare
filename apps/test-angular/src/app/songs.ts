/** A song in the menu, as `scripts/prepare-test-angular.mjs` lists it. */
export interface Song {
  /** The file name without `.notare`. */
  id: string;
  title: string;
  composer: string;
}

/** The songs copied from `samples/`. */
export async function loadSongs(): Promise<Song[]> {
  return (await get('songs/songs.json')).json() as Promise<Song[]>;
}

/** The bytes of one `.notare` file. */
export async function loadScore(id: string): Promise<ArrayBuffer> {
  return (await get(`songs/${encodeURIComponent(id)}.notare`)).arrayBuffer();
}

async function get(path: string): Promise<Response> {
  const response = await fetch(new URL(path, document.baseURI));
  if (!response.ok) throw new Error(`${path}: ${response.status} ${response.statusText}`);
  return response;
}
