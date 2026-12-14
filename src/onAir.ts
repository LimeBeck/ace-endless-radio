import { t, type Message } from './i18n.ts'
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
export type Library = {
  revision: number
  history: Track[]
  likes: Track[]
}
export type Playback = {
  revision: number
  notice: string
  remaining: number
  sleepMinutes: number
  queueDepth: number
  queueReady: number
  speed: number | null
  tune: Tune
  playing: boolean
  paused: boolean
  online: boolean
  error: string
  phase: string
  volume: number
  personal: boolean
  vocals: Vocals
  animations: boolean | null
  covers: boolean | null
  fade: number
  current: Track | null
  pending: Track | null
  buffered: number
  position: number
  duration: number | null
  changing: boolean
  ready: boolean
}

export type Snapshot = Playback & Library

const phaseText: Record<string, Message> = {
  lyrics: 'phaseLyrics',
  arranging: 'phaseArranging',
  starting: 'phaseStarting',
  warming: 'phaseWarming',
  queued: 'phaseQueued',
  request: 'phaseRequest',
  waiting: 'phaseWaiting',
  generating: 'phaseGenerating',
  replay: 'phaseReplay',
  retry: 'phaseRetry',
  ready: 'phaseReady',
}

// During a live transition the old clip is still audible. A silent retune
// clears it immediately and shows the selected station while it buffers.
export function onAir(s: Snapshot, selectedWave: string, selectedMood: string) {
  const { current, playing, phase } = s
  const stationId = current?.tune.wave ?? s.tune.wave
  const stage = t(phaseText[phase] ?? phaseText.request)
  if (!current) {
    const buffer = (playing || s.paused) && s.buffered > 0 ? t('buffer') + Math.floor(s.buffered) + t('seconds') : ''
    if (s.paused) {
      const caption = s.ready && s.pending ? t('ready') + s.pending.title : buffer || stage
      return { stationId, air: t('paused'), caption, target: '' }
    }
    return { stationId, air: playing ? stage : t('myStation'), caption: buffer, target: '' }
  }

  const air = playing ? t('live') : t('paused')
  let target = ''
  if (stationId !== s.tune.wave) target = t('next') + selectedWave
  else if (current.tune.mood !== s.tune.mood) target = t('nextMood') + selectedMood

  let caption = ''
  if (playing || s.paused) {
    if (s.ready && s.pending) caption = target ? s.pending.title : t('next') + s.pending.title
    else if (['queued', 'retry', 'starting', 'warming', 'lyrics', 'arranging', 'replay'].includes(phase)) {
      caption = stage
    } else if (phase === 'generating' && s.pending) caption = t('makingNext')
    else if (!target && s.changing) caption = t('waitingNext')
    else if (!target && phase === 'generating') caption = t('finishing')
    else if (!target) caption = t('preparingNext')
  }
  return { stationId, air, caption, target }
}
