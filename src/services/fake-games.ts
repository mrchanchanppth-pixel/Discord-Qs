import { randomString } from '@/utils/random-string';
import gameListData from '../assets/gamelist.json';
import type { Game } from '@/types/types';

export const fakeGames = async (): Promise<Game[]> => {
  const games = [...(gameListData as Game[]).slice(0, 30)];
  const sorted = games.sort((a, b) => a.name.localeCompare(b.name));
  return sorted.map((game) => ({
    ...game,
    uid: randomString(),
  }));
};

