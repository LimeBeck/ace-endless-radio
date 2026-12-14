import type { Language } from './i18n.ts'
import type { Library, Track } from './onAir.ts'

type Named = { name: string; nameEn?: string }
type Station = Named & { genre: string; genreEn?: string }
type Filters = { query: string; wave: string; mood: string; voice: string }

const normalize = (text: string) => text.toLowerCase().replaceAll('ё', 'е').normalize('NFKC')

export function filterTracks(
  items: Track[],
  filters: Filters,
  station: (id: string) => Station,
  mood: (id: string) => Named,
) {
  const words = normalize(filters.query).trim().split(/\s+/).filter(Boolean)
  return items.filter((track) => {
    if (filters.wave && track.tune.wave !== filters.wave) return false
    if (filters.mood && track.tune.mood !== filters.mood) return false
    if (filters.voice && !!track.vocal !== (filters.voice === 'vocal')) return false
    if (!words.length) return true
    const w = station(track.tune.wave)
    const m = mood(track.tune.mood)
    const fields = normalize([track.title, w.name, w.nameEn, w.genre, w.genreEn, m.name, m.nameEn,
      track.vocal?.language, track.bpm].join(' '))
    return words.every((word) => fields.includes(word))
  })
}

// Coalesce concurrent polls, but never reuse a list translated for a different language.
export function libraryCache(load: (language: Language) => Promise<Library>) {
  let cached: { language: Language; revision: number; data: Promise<Library> } | undefined
  return (language: Language, revision: number) => {
    if (!cached || cached.language !== language || cached.revision !== revision) {
      const data = load(language).catch((error) => {
        if (cached?.data === data) cached = undefined
        throw error
      })
      cached = { language, revision, data }
    }
    return cached.data
  }
}
