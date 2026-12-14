import assert from 'node:assert/strict'
import test from 'node:test'
import { filterTracks, libraryCache } from '../src/library.ts'

const tracks = [
  { title: 'Звёзды', tune: { wave: 'city', mood: 'dream' }, bpm: 92, vocal: { language: 'Russian' } },
  { title: 'Neon', tune: { wave: 'city', mood: 'calm' }, bpm: 80, vocal: null },
  { title: 'Sunrise', tune: { wave: 'jazz', mood: 'dream' }, bpm: 92, vocal: null },
]
const station = (id) => id === 'city'
  ? { name: 'Ночной город', nameEn: 'City at Night', genre: 'Синтвейв', genreEn: 'Synthwave' }
  : { name: 'Клуб', nameEn: 'Club', genre: 'Jazz' }
const mood = (id) => id === 'dream' ? { name: 'Мечтательное', nameEn: 'Dreamy' } : { name: 'Спокойное' }
const find = (query, filters) => filterTracks(tracks, { query, ...filters }, station, mood)

test('search combines words in either language with case and Russian spelling variants', () => {
  assert.deepEqual(find('  ЗВЕЗДЫ   city   '), [tracks[0]])
  assert.deepEqual(find('synthwave город'), tracks.slice(0, 2))
  assert.deepEqual(find('jazz dreamy 92'), [tracks[2]])
  assert.deepEqual(find(''), tracks)
  assert.deepEqual(find('not found'), [])
})

test('station, mood and vocals are AND filters and keep listening order', () => {
  assert.deepEqual(find('', { voice: 'instrumental' }), tracks.slice(1))
  assert.deepEqual(find('', { wave: 'city', mood: 'dream', voice: 'vocal' }), [tracks[0]])
  assert.deepEqual(find('neon', { mood: 'dream' }), [])
  assert.deepEqual(find('night', { voice: 'instrumental' }), [tracks[1]])
})

test('refresh fetches only once per library revision and language, and retries a failed request', async () => {
  let calls = 0
  const get = libraryCache(async (language) => {
    if (++calls === 3) throw new Error('disconnect')
    return { language }
  })
  const initial = get('ru', 0)
  assert.equal(initial, get('ru', 0))
  await initial
  assert.equal(initial, get('ru', 0))
  assert.equal((await get('en', 0)).language, 'en')
  await assert.rejects(get('en', 1), /disconnect/)
  assert.equal((await get('en', 1)).language, 'en')
  assert.equal(calls, 4)
})
