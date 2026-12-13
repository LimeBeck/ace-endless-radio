import '@fontsource-variable/onest'
import './style.css'
import { invoke, isTauri } from '@tauri-apps/api/core'
import {
  createElement,
  Copy,
  Languages,
  AudioLines,
  Radio,
  History,
  Heart,
  Play,
  Pause,
  SkipForward,
  Settings,
  Volume2,
  VolumeX,
  Volume1,
  X,
  MoonStar,
  Sun,
  Zap,
  CloudRain,
  Leaf,
  Scan,
  Headphones,
  RefreshCw,
  Maximize,
  Minimize,
  type IconNode,
} from 'lucide'
import { waves, moods } from './catalog.json'
import { animateMusic } from './visualizer'
import { enableCovers, registerCovers } from './covers'
import { initFullscreen } from './fullscreen'
import { initVocals, type Vocals } from './vocals'

type Tune = { wave: string; mood: string }
type Track = {
  id: string
  title: string
  tune: Tune
  bpm: number
  personal: boolean
  vocal: { language: string | null } | null
}
type Snapshot = {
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

const $ = <T extends HTMLElement = HTMLElement>(query: string) => document.querySelector<T>(query)!
const input = (id: string) => $<HTMLInputElement>('#' + id)
const icon = (node: IconNode) => createElement(node, { 'aria-hidden': 'true' }).outerHTML
const icons = {
  Copy,
  Languages,
  RefreshCw,
  Maximize,
  Minimize,
  AudioLines,
  Radio,
  History,
  Heart,
  Play,
  SkipForward,
  Settings,
  Volume2,
  X,
}
const moodIcons: Record<string, IconNode> = {
  dream: MoonStar,
  bright: Sun,
  energy: Zap,
  calm: Leaf,
  focus: Scan,
  blue: CloudRain,
}
const wave = (id: string) => waves.find((w) => w.id === id) ?? waves[0]
const mood = (id: string) => moods.find((m) => m.id === id) ?? moods[0]
const clock = (sec: number) => Math.floor(sec / 60) + ':' + String(Math.floor(sec % 60)).padStart(2, '0')
const desktop = isTauri()
const motion = window.matchMedia('(prefers-reduced-motion: reduce)')
let tab = 'radio'
let lastVolume = 65
let s: Snapshot = {
  tune: { wave: 'city', mood: 'dream' },
  playing: false,
  online: false,
  error: '',
  phase: '',
  volume: 65,
  personal: true,
  vocals: { mode: 'never', model: '' },
  animations: null,
  covers: null,
  fade: 5,
  history: [],
  likes: [],
  current: null,
  pending: null,
  buffered: 0,
  position: 0,
  duration: null,
  changing: false,
  ready: false,
}

for (const el of document.querySelectorAll<HTMLElement>('[data-icon]')) {
  el.outerHTML = icon(icons[el.dataset.icon as keyof typeof icons])
}

$('#moods').innerHTML = moods
  .map(
    (m) =>
      `<button data-mood="${m.id}" style="--tone:${m.color}">${icon(moodIcons[m.id] ?? AudioLines)}${m.name}</button>`,
  )
  .join('')
$('#waves').innerHTML = waves
  .map(
    (w) =>
      `<button data-wave="${w.id}">
    <div class="pic"><img src="/art/${w.id}.webp" data-art="${w.id}" alt="" draggable="false" />
    <canvas class="scene" aria-hidden="true"></canvas>
    <span class="badge">${icon(AudioLines)}</span></div>
    <b>${w.name}</b><span>${w.genre}</span>
  </button>`,
  )
  .join('')

registerCovers()

const show = (el: HTMLElement, text: string) => {
  if (el.textContent !== text) el.textContent = text
}

// Only move the name. The tempo, recommendation label and lyrics button stay put.
const titleWindow = $('#track-title')
const titleStrip = $('#track-title > span')
const [titleText, titleRepeat] = titleStrip.querySelectorAll('bdi')
let titleScroll: Animation | undefined
function measureTitle() {
  titleScroll?.cancel()
  titleScroll = undefined
  titleWindow.scrollLeft = 0
  const scroll = !motion.matches && titleStrip.offsetWidth > titleWindow.clientWidth
  titleWindow.classList.toggle('scrolling', scroll)
  show(titleRepeat, scroll ? titleWindow.title : '')
  if (!scroll) return

  // The second copy reaches the starting position exactly as the loop resets.
  const distance = titleRepeat.offsetLeft
  const hold = 1600
  const duration = hold + (distance / 36) * 1000
  titleScroll = titleStrip.animate(
    [
      { transform: 'translateX(0)' },
      { transform: 'translateX(0)', offset: hold / duration },
      { transform: 'translateX(-' + distance + 'px)' },
    ],
    { duration, iterations: Infinity },
  )
}
const titleObserver = new ResizeObserver(measureTitle)
titleObserver.observe(titleWindow)
titleObserver.observe(titleStrip)
motion.addEventListener('change', measureTitle)
function showTrackTitle(name: string) {
  if (titleText.textContent === name) return
  titleWindow.hidden = !name
  titleWindow.title = name
  titleText.textContent = name
  measureTitle()
}

const setIcon = (el: HTMLElement, name: string, node: IconNode, title = name) => {
  if (el.title === title && el.dataset.ready) return
  el.innerHTML = icon(node)
  el.title = title
  el.setAttribute('aria-label', name)
  el.dataset.ready = 'true'
}
let timer: number
function toast(text: string) {
  show($('#toast'), text)
  $('#toast').hidden = false
  clearTimeout(timer)
  timer = window.setTimeout(() => ($('#toast').hidden = true), 2600)
}
function slider(el: HTMLInputElement, value: number) {
  el.value = String(value)
  el.style.setProperty('--value', ((value - +el.min) / (+el.max - +el.min)) * 100 + '%')
}
const liked = (track: Track) => s.likes.some((t) => track.id === t.id)
let libraryKey = ''
function library() {
  if (tab === 'radio') return
  const items = tab === 'likes' ? s.likes : s.history
  const key = JSON.stringify([tab, items, s.likes.map((t) => t.id), s.current?.id, s.playing])
  if (libraryKey === key) return
  libraryKey = key
  const list = $('#list')
  show($('#library h2'), tab === 'likes' ? 'Избранное' : 'История эфира')
  if (!items.length) {
    list.innerHTML =
      tab === 'likes'
        ? `<div class="empty">${icon(Heart)}<b>Здесь будут любимые треки</b><p>Нажмите на сердце в плеере, чтобы сохранить трек и настроить радио под свой вкус.</p></div>`
        : `<div class="empty">${icon(Headphones)}<b>Эфир ещё не начался</b><p>Включите радио, и здесь появятся последние 12 треков.</p></div>`
    registerCovers()
    return
  }
  list.replaceChildren(
    ...items.map((t) => {
      const item = document.createElement('div')
      const active = t.id === s.current?.id
      item.className = active ? 'entry active' : 'entry'
      const w = wave(t.tune.wave)
      item.innerHTML = `<button class="replay">
      <span class="preview"><img src="/art/${w.id}.webp" data-art="${w.id}" alt=""/>
      <canvas class="scene" aria-hidden="true"></canvas></span>${icon(active && s.playing ? Pause : Play)}
      <span><b></b><small>${w.name} · ${mood(t.tune.mood).name} · ${t.bpm} BPM${t.vocal ? ' · Вокал' : ''}</small></span>
    </button><button class="plain favourite" aria-pressed="${liked(t)}">${icon(Heart)}</button>`
      const play = item.querySelector('button')!
      play.querySelector('b')!.textContent = t.title
      play.onclick = () => (active ? send({ type: 'toggle' }) : send({ type: 'replay', id: t.id }))
      const heart = item.querySelector<HTMLButtonElement>('.favourite')!
      heart.setAttribute('aria-label', liked(t) ? 'Убрать из избранного' : 'В избранное')
      heart.onclick = () => like(t)
      return item
    }),
  )
  registerCovers()
}

const phaseText: Record<string, string> = {
  lyrics: 'Пишем текст песни',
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

function render() {
  const current = s.current,
    station = wave(s.tune.wave)
  const starting = s.playing && !current
  const phase = phaseText[s.phase] || 'Готовим эфир'
  const online = $('#connection')
  online.classList.toggle('online', s.online)
  online.title = s.online ? 'Локальный сервис ACE Music подключён' : 'Для запуска ACE Music включите радио'
  show($('#status'), s.online ? 'Подключён' : 'Нет связи')
  const art = $<HTMLImageElement>('#art')
  if (art.dataset.art !== station.id) {
    const layer = $<HTMLCanvasElement>('.hero .scene')
    layer.getContext('2d')!.clearRect(0, 0, layer.width, layer.height)
    art.dataset.art = station.id
    art.src = '/art/' + station.id + '.webp'
  }
  show($('#air'), starting ? phase : current ? (s.playing ? 'В эфире' : 'На паузе') : 'Моя волна')
  show($('#title'), station.name)
  $('#lyrics').hidden = !current?.vocal
  showTrackTitle(current?.title ?? '')
  if (current) {
    const note = s.changing ? wave(current.tune.wave).name : current.personal ? 'По вашим лайкам' : ''
    show($('#details'), '·  ' + current.bpm + ' BPM' + (note ? '  ·  ' + note : ''))
  } else show($('#details'), station.genre)
  const btn = $('#play')
  const action = s.playing ? 'Пауза' : 'Включить радио'
  setIcon(btn, action, s.playing ? Pause : Play, action + ' (Пробел)')
  btn.classList.toggle('loading', starting)
  $('.hero').classList.toggle('live', s.playing)
  const heart = $<HTMLButtonElement>('#like')
  heart.disabled = !current
  heart.setAttribute('aria-pressed', String(!!current && liked(current)))
  heart.title = !current ? 'Сначала включите радио' : liked(current) ? 'Убрать из избранного' : 'В избранное'
  heart.setAttribute('aria-label', heart.title)
  $<HTMLButtonElement>('#skip').disabled = !current
  $('.track').hidden = !current && !starting
  $('#progress').hidden = !current
  show($('#time'), clock(s.position))
  show($('#duration'), s.duration ? clock(s.duration) : '–:––')
  $('.timeline div').style.width = (s.duration ? Math.min(100, (100 * s.position) / s.duration) : 0) + '%'
  const caption = $('#up-next')
  caption.title = s.playing && current && s.ready && s.pending ? s.pending.title : ''
  if (starting) {
    show(caption, s.buffered > 0 ? 'Буферизация · ' + Math.floor(s.buffered) + ' с' : '')
  } else if (s.playing && current) {
    const loaded = s.ready && s.pending
    show(
      caption,
      loaded
        ? 'Далее · ' + s.pending!.title
        : s.phase === 'lyrics'
          ? 'Пишем текст песни…'
          : s.changing
            ? 'Переключаем волну…'
            : s.phase === 'queued'
              ? 'В очереди ACE'
              : s.phase === 'retry'
                ? phase
                : 'Готовим следующий трек…',
    )
  } else show(caption, '')
  const volume = s.volume
  if (volume > 0) lastVolume = volume
  setIcon(
    $('#mute'),
    volume ? 'Без звука' : 'Включить звук',
    volume ? (volume > 40 ? Volume2 : Volume1) : VolumeX,
    volume ? 'Без звука · ' + volume + '%' : 'Включить звук',
  )
  slider(input('volume'), volume)
  slider(input('fade'), s.fade)
  input('personal').checked = s.personal
  vocals.render(s.vocals)
  const enabled = s.animations ?? !motion.matches
  input('animations').checked = enabled
  const covers = s.covers ?? !motion.matches
  input('covers').checked = covers
  enableCovers(covers)
  animateMusic(desktop && enabled && s.playing && !!current && s.volume > 0 && !document.hidden)
  show($('#seconds'), s.fade + ' с')
  for (const el of document.querySelectorAll<HTMLElement>('button[data-wave]')) {
    el.setAttribute('aria-pressed', String(s.tune.wave === el.dataset.wave))
  }
  for (const el of document.querySelectorAll<HTMLElement>('[data-mood]')) {
    el.setAttribute('aria-pressed', String(s.tune.mood === el.dataset.mood))
  }
  $('#error').hidden = !s.error
  show($('#error'), s.error)
  library()
}

let busy = 0
let refreshId = 0
async function refresh() {
  if (!desktop || busy) return
  const id = ++refreshId
  try {
    const snapshot = await invoke<Snapshot>('snapshot')
    if (!busy && id === refreshId) {
      s = snapshot
      render()
    }
  } catch (e) {
    show($('#error'), String(e))
    $('#error').hidden = false
  }
}
async function send(action: Record<string, unknown>) {
  if (!desktop) {
    if (action.type === 'tune') s.tune = action.tune as Tune
    else if (action.type === 'volume' || action.type === 'fade') s[action.type] = Number(action.value)
    else if (action.type === 'personal') s.personal = Boolean(action.value)
    else if (action.type === 'vocals') s.vocals = action.value as Vocals
    else if (action.type === 'animations') s.animations = Boolean(action.value)
    else if (action.type === 'covers') s.covers = Boolean(action.value)
    else toast('Для воспроизведения откройте приложение ACE Radio')
    render()
    return
  }
  busy++
  try {
    await invoke('control', { action })
  } catch (e) {
    toast(String(e))
  } finally {
    busy--
    await refresh()
  }
}

async function like(track: Track) {
  await send({ type: 'like', id: track.id })
  toast(
    liked(track)
      ? s.personal
        ? 'В избранном · Учтём в новых треках'
        : 'Добавлено в избранное'
      : 'Убрано из избранного',
  )
}

$('#play').onclick = () => send({ type: 'toggle' })
$('#skip').onclick = () => {
  if (!s.ready) toast('Переключим, как только трек будет готов')
  send({ type: 'skip' })
}
$('#like').onclick = () => s.current && like(s.current)
$('#mute').onclick = () => send({ type: 'volume', value: s.volume ? 0 : lastVolume })
for (const name of ['volume', 'fade']) {
  const range = input(name)
  range.oninput = () => {
    slider(range, +range.value)
    send({ type: name, value: +range.value })
  }
}
input('personal').onchange = () => send({ type: 'personal', value: input('personal').checked })
input('animations').onchange = () => send({ type: 'animations', value: input('animations').checked })
input('covers').onchange = () => send({ type: 'covers', value: input('covers').checked })
motion.addEventListener('change', render)
document.addEventListener('visibilitychange', render)
for (const b of document.querySelectorAll<HTMLButtonElement>('button[data-mood]')) {
  b.onclick = () => send({ type: 'tune', tune: { ...s.tune, mood: b.dataset.mood } })
}
for (const b of document.querySelectorAll<HTMLButtonElement>('button[data-wave]')) {
  b.onclick = async () => {
    await send({ type: 'tune', tune: { ...s.tune, wave: b.dataset.wave } })
    if (desktop && !s.playing) await send({ type: 'toggle' })
  }
}
for (const b of document.querySelectorAll<HTMLButtonElement>('nav button')) {
  b.onclick = () => {
    tab = b.dataset.tab!
    $('nav [aria-current]').removeAttribute('aria-current')
    b.setAttribute('aria-current', 'page')
    $('#radio').hidden = tab !== 'radio'
    $('#library').hidden = tab === 'radio'
    library()
  }
}
const dialog = $<HTMLDialogElement>('#options')
const vocals = initVocals(desktop, (value) => send({ type: 'vocals', value }))
$('#lyrics').onclick = () => {
  if (s.current?.vocal) void vocals.showLyrics(s.current)
}
initFullscreen(desktop, dialog, toast)
$('#settings').onclick = () => {
  dialog.showModal()
  vocals.open()
}
$('#close').onclick = () => dialog.close()
dialog.onclick = (e) => {
  if (e.target === dialog && !dialog.matches(':hover')) dialog.close()
}
window.onkeydown = (e) => {
  if (document.querySelector('dialog[open]') || e.repeat || e.altKey || e.metaKey || e.ctrlKey) return
  if (e.code === 'Space' && !(e.target instanceof HTMLButtonElement && e.target.matches(':focus-visible'))) {
    e.preventDefault()
    send({ type: 'toggle' })
  }
}
render()
void refresh()
if (desktop) window.setInterval(refresh, 400)
