import type { Vocals } from './vocals'

export type Tune = { wave: string; mood: string }
export type Track = {
  id: string
  title: string
  tune: Tune
  bpm: number
  personal: boolean
  vocal: { language: string | null } | null
}
export type Snapshot = {
  tune: Tune
  playing: boolean
  online: boolean
  error: string
  phase: string
  volume: number
  personal: boolean
  vocals: Vocals
  animations: boolean | null
  covers: boolean | null
  fade: number
  history: Track[]
  likes: Track[]
  current: Track | null
  pending: Track | null
  buffered: number
  position: number
  duration: number | null
  changing: boolean
  ready: boolean
}

const phaseText: Record<string, string> = {
  lyrics: 'Пишем текст песни',
  arranging: 'Продумываем аранжировку',
  starting: 'Запускаем ACE Music',
  warming: 'Загружаем модели',
  queued: 'В очереди ACE',
  request: 'Готовим эфир',
  waiting: 'Настраиваем волну',
  generating: 'Создаём музыку',
  replay: 'Загружаем запись',
  retry: 'Повторяем попытку',
  ready: 'Включаем эфир',
}

// Selection is the requested programme. The player follows the audible clip
// until the mixer actually promotes its successor, including while paused.
export function onAir(s: Snapshot, selectedWave: string, selectedMood: string) {
  const { current, playing, phase } = s
  const stationId = current?.tune.wave ?? s.tune.wave
  const stage = phaseText[phase] ?? phaseText.request
  if (!current) {
    const buffer = playing && s.buffered > 0 ? 'Буферизация · ' + Math.floor(s.buffered) + ' с' : ''
    return { stationId, air: playing ? stage : 'Моя волна', caption: buffer, target: '' }
  }

  const air = playing ? 'В эфире' : 'На паузе'
  let target = ''
  if (stationId !== s.tune.wave) target = 'Далее · ' + selectedWave
  else if (current.tune.mood !== s.tune.mood) target = 'Настроение · ' + selectedMood

  let caption = ''
  if (playing) {
    if (s.ready && s.pending) caption = target ? s.pending.title : 'Далее · ' + s.pending.title
    else if (['queued', 'retry', 'starting', 'warming', 'lyrics', 'arranging', 'replay'].includes(phase)) {
      caption = stage
    } else if (phase === 'generating' && s.pending) caption = 'ACE создаёт следующий трек…'
    else if (!target && s.changing) caption = 'Ждём следующий трек…'
    else if (!target && phase === 'generating') caption = 'ACE дописывает трек…'
    else if (!target) caption = 'Готовим следующий трек…'
  }
  return { stationId, air, caption, target }
}
