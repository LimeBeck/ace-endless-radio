import '@fontsource-variable/onest'
import './style.css'
import { Channel, invoke, isTauri } from '@tauri-apps/api/core'
import {
  createElement,
  Check,
  ArrowUp,
  Search,
  RotateCcw,
  Timer,
  ListMusic,
  CircleCheck,
  Clock3,
  Unplug,
  Copy,
  Download,
  ExternalLink,
  LoaderCircle,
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
  EyeOff,
  Maximize,
  Minimize,
  type IconNode,
} from 'lucide'
import { version } from '../package.json'
import { feedback, language, preferredLanguage, setLanguage, t, type Message } from './i18n'
import { waves, moods } from './catalog.json'
import { animateMusic } from './visualizer'
import { enableCovers, registerCovers } from './covers'
import { initFullscreen } from './fullscreen'
import { initVocals, type Vocals } from './vocals'
import { filterTracks, libraryCache } from './library'
import { initDiagnostics } from './diagnostics'
import { onAir, type Library, type Playback, type Snapshot, type Track, type Tune } from './onAir'

const $ = <T extends HTMLElement = HTMLElement>(query: string) => document.querySelector<T>(query)!
const input = (id: string) => $<HTMLInputElement>('#' + id)
const icon = (node: IconNode) => createElement(node, { 'aria-hidden': 'true' }).outerHTML
const icons = {
  ArrowUp,
  Search,
  RotateCcw,
  Timer,
  ListMusic,
  CircleCheck,
  Unplug,
  Copy,
  ExternalLink,
  Languages,
  RefreshCw,
  EyeOff,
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
const nameOf = (item: { name: string; nameEn?: string }) =>
  language === 'en' ? item.nameEn || item.name : item.name
const genreOf = (station: (typeof waves)[number]) =>
  language === 'en' ? station.genreEn || station.genre : station.genre
const clock = (sec: number) => Math.floor(sec / 60) + ':' + String(Math.floor(sec % 60)).padStart(2, '0')
const desktop = isTauri()
const motion = window.matchMedia('(prefers-reduced-motion: reduce)')
let tab = 'radio'
let lastVolume = 65
let s: Snapshot = {
  tune: { wave: 'city', mood: 'dream' },
  revision: -1,
  notice: '',
  sleepMinutes: 0,
  queueDepth: 1,
  queueReady: 0,
  remaining: 0,
  speed: null,
  playing: false,
  paused: false,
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
      `<button data-mood="${m.id}" style="--tone:${m.color}">${icon(moodIcons[m.id] ?? AudioLines)}${icon(Check)}<span></span></button>`,
  )
  .join('')
$('#waves').innerHTML = waves
  .map(
    (w) =>
      `<button data-wave="${w.id}">
    <div class="pic"><img src="/art/${w.id}.webp" data-art="${w.id}" alt="" draggable="false" loading="lazy" />
    <canvas class="scene" aria-hidden="true"></canvas>
    <span class="badge">${icon(Check)}</span></div>
    <b></b><span></span>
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
  // With reduced motion a long title remains scrollable with the arrow keys.
  titleWindow.tabIndex = motion.matches && titleWindow.scrollWidth > titleWindow.clientWidth ? 0 : -1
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
function toast(text: string, duration = 2600) {
  show($('#toast'), text)
  $('#toast').hidden = false
  clearTimeout(timer)
  timer = window.setTimeout(() => ($('#toast').hidden = true), duration)
}
function slider(el: HTMLInputElement, value: number) {
  el.value = String(value)
  el.style.setProperty('--value', ((value - +el.min) / (+el.max - +el.min)) * 100 + '%')
}
let favorites = new Set<string>()
const liked = (track: Track) => favorites.has(track.id)

const saving = new Set<string>()
function saveButton(button: HTMLButtonElement, track: Track | null) {
  const pending = !!track && saving.has(track.id)
  const action = pending ? t('saving') : t('save')
  const label = track ? `${action} «${track.title}»` : t('save')
  setIcon(button, label, pending ? LoaderCircle : Download, track ? label : t('startFirst'))
  button.disabled = !track || pending
  button.setAttribute('aria-busy', String(pending))
  button.dataset.track = track?.id ?? ''
  button.onclick = track ? () => saveTrack(track) : null
}

async function saveTrack(track: Track) {
  if (saving.has(track.id)) return
  const update = () => {
    for (const button of document.querySelectorAll<HTMLButtonElement>('.save-track')) {
      if (button.dataset.track === track.id) saveButton(button, track)
    }
  }
  saving.add(track.id)
  update()
  try {
    const progress = new Channel<string>()
    progress.onmessage = (message) => toast(feedback(message), 4500)
    const path = await invoke<string | null>('save_track', { id: track.id, language, progress })
    if (path) toast(t('saved') + path, 5500)
  } catch (error) {
    toast(feedback(error), 5500)
  } finally {
    saving.delete(track.id)
    update()
  }
}

// Keep the current action and feedback in reach when browsing the lower rows.
const dock = $('#dock')
const dockStatus = $('#dock-status')
new IntersectionObserver(([entry]) => {
  dock.inert = entry.isIntersecting || entry.boundingClientRect.bottom > 0
}).observe($('#play'))

function showError(message: string, context = '') {
  $('#error').hidden = !message
  show($('#error'), message)
  dock.classList.toggle('error', !!message)
  if (message) show(dockStatus, context ? context + ' · ' + message : message)
}

const search = input('search')
const stationFilter = $<HTMLSelectElement>('#by-wave')
const moodFilter = $<HTMLSelectElement>('#by-mood')
const voiceFilter = $<HTMLSelectElement>('#by-voice')
const reset = $<HTMLButtonElement>('#reset-filters')
const more = $<HTMLButtonElement>('#more')
let limit = 50
let libraryKey = ''
function filterChanged() {
  limit = 50
  libraryKey = ''
  library()
}
search.oninput = stationFilter.onchange = moodFilter.onchange = voiceFilter.onchange = filterChanged
reset.onclick = () => {
  search.value = stationFilter.value = moodFilter.value = voiceFilter.value = ''
  filterChanged()
  search.focus()
}
more.onclick = () => {
  limit += 50
  library()
}
function library() {
  if (tab === 'radio') return
  const all = tab === 'likes' ? s.likes : s.history
  const key = JSON.stringify([language, tab, s.revision, s.current?.id, s.playing, limit])
  if (libraryKey === key) return
  libraryKey = key
  const filters = { query: search.value, wave: stationFilter.value, mood: moodFilter.value, voice: voiceFilter.value }
  const items = filterTracks(all, filters, wave, mood)
  $('#filters').hidden = !all.length
  reset.disabled = !Object.values(filters).some(Boolean)
  more.hidden = items.length <= limit
  show($('#result-count'), all.length ? (reset.disabled ? String(all.length) : items.length + ' / ' + all.length) : '')
  const list = $('#list')
  show($('#library h2'), tab === 'likes' ? t('favorites') : t('historyHeading'))
  if (!items.length) {
    const favorites = tab === 'likes'
    list.innerHTML = `<div class="empty">${icon(all.length ? Search : favorites ? Heart : Headphones)}
      <b>${all.length ? t('noResults') : favorites ? t('emptyLikes') : t('emptyHistory')}</b>
      <p>${all.length ? t('adjustSearch') : favorites ? t('likesHint') : t('historyHint')}</p></div>`
    registerCovers()
    return
  }
  list.replaceChildren(
    ...items.slice(0, limit).map((track) => {
      const item = document.createElement('div')
      const active = track.id === s.current?.id
      item.className = active ? 'entry active' : 'entry'
      const w = wave(track.tune.wave)
      item.innerHTML = `<button class="replay">
      <span class="preview"><img src="/art/${w.id}.webp" data-art="${w.id}" alt="" loading="lazy"/>
      <canvas class="scene" aria-hidden="true"></canvas></span>${icon(active && s.playing ? Pause : Play)}
      <span><b></b><small>${nameOf(w)} · ${nameOf(mood(track.tune.mood))} · ${track.bpm} BPM${track.vocal ? t('vocal') : ''}</small></span>
    </button><button class="plain save-track"></button>
    <button class="plain favourite" aria-pressed="${liked(track)}">${icon(Heart)}</button>`
      const play = item.querySelector('button')!
      play.querySelector('b')!.textContent = track.title
      play.onclick = () => (active ? send({ type: 'toggle' }) : send({ type: 'replay', id: track.id }))
      saveButton(item.querySelector<HTMLButtonElement>('.save-track')!, track)
      const heart = item.querySelector<HTMLButtonElement>('.favourite')!
      heart.setAttribute('aria-label', liked(track) ? t('remove') : t('add'))
      heart.onclick = () => like(track)
      return item
    }),
  )
  registerCovers()
}

const queueOptions = document.querySelectorAll<HTMLInputElement>('input[name=queue]')
for (const option of queueOptions) {
  option.onchange = () => {
    if (option.checked) void send({ type: 'queueDepth', value: +option.value })
  }
}
const queueReady = $('#queue-ready')
const sleep = $<HTMLSelectElement>('#sleep')
const countdown = $('#countdown')
const showSpeed = initDiagnostics(desktop, () => s)
function render() {
  for (const option of queueOptions) option.checked = +option.value === s.queueDepth
  const count = s.queueReady + '/' + s.queueDepth
  show($('#queue-total'), t('queueReady') + ' · ' + count)
  queueReady.hidden = s.queueDepth === 1
  queueReady.title = t('queueReady') + ' · ' + count
  queueReady.setAttribute('aria-label', queueReady.title)
  show($('#queue-ready span'), count)
  sleep.value = String(s.sleepMinutes)
  countdown.hidden = !s.sleepMinutes
  const left = clock(s.remaining)
  show($('#countdown span'), left)
  countdown.setAttribute('aria-label', t('sleepLeft') + left)
  show($('#sleep-hint'), s.sleepMinutes ? t('sleepLeft') + left : t('sleepHint'))
  showSpeed()
  $('#notice').hidden = !s.notice
  show($('#notice'), feedback(s.notice))
  const current = s.current
  const { stationId, air, caption, target } = onAir(s, nameOf(wave(s.tune.wave)), nameOf(mood(s.tune.mood)))
  const station = wave(stationId)
  const starting = s.playing && !current
  const online = $('#connection')
  online.classList.toggle('online', s.online)
  online.title = s.online
    ? t('service')
    : s.playing || s.paused ? t('offline') : t('startService')
  online.title += ' · ' + t('diagnostics')
  online.setAttribute('aria-label', (s.online ? t('online') : t('offline')) + ' · ' + t('diagnostics'))
  show($('#status'), s.online ? t('connected') : t('disconnected'))
  const art = $<HTMLImageElement>('#art')
  if (art.dataset.art !== station.id) {
    const layer = $<HTMLCanvasElement>('.hero .scene')
    layer.getContext('2d')!.clearRect(0, 0, layer.width, layer.height)
    art.dataset.art = station.id
    art.src = '/art/' + station.id + '.webp'
  }
  show($('#air'), air)
  show($('#title'), nameOf(station))
  $('#lyrics').hidden = !current?.vocal
  showTrackTitle(current?.title ?? '')
  if (current) {
    show($('#details'), current.bpm + ' BPM' + (current.personal ? t('basedOn') : ''))
  } else show($('#details'), genreOf(station))
  const btn = $('#play')
  const action = s.playing ? t('pause') : s.paused ? t('resume') : t('play')
  setIcon(btn, action, s.playing ? Pause : Play, action + t('space'))
  setIcon($('#dock-play'), action, s.playing ? Pause : Play)
  show($('#back-to-player b'), nameOf(station))
  showError(feedback(s.error), starting ? t('waiting') : current ? air : '')
  if (!s.error) {
    const transition = current && s.playing && (target || s.changing)
    const status = transition ? [target, caption] : s.paused ? [air, caption] : [air]
    show(dockStatus, status.filter(Boolean).join(' · '))
  }
  btn.classList.toggle('loading', starting)
  $('.hero').classList.toggle('live', s.playing)
  const heart = $<HTMLButtonElement>('#like')
  heart.disabled = !current
  heart.setAttribute('aria-pressed', String(!!current && liked(current)))
  heart.title = !current ? t('startFirst') : liked(current) ? t('remove') : t('add')
  heart.setAttribute('aria-label', heart.title)
  saveButton($('#save-track'), current)
  $<HTMLButtonElement>('#skip').disabled = !current
  $('.track').hidden = !current && !starting && !s.paused
  $('#progress').hidden = !current
  show($('#time'), clock(s.position))
  show($('#duration'), s.duration ? clock(s.duration) : '–:––')
  $('.timeline div').style.width = (s.duration ? Math.min(100, (100 * s.position) / s.duration) : 0) + '%'
  show($('#target'), target)
  show($('#up-next'), caption)
  $('#up-next').title = caption
  const volume = s.volume
  if (volume > 0) lastVolume = volume
  setIcon(
    $('#mute'),
    volume ? t('mute') : t('unmute'),
    volume ? (volume > 40 ? Volume2 : Volume1) : VolumeX,
    volume ? t('mute') + ' · ' + volume + '%' : t('unmute'),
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
  show($('#seconds'), s.fade + t('seconds'))
  for (const el of document.querySelectorAll<HTMLElement>('button[data-wave]')) {
    const selected = s.tune.wave === el.dataset.wave
    el.setAttribute('aria-pressed', String(selected))
    if (selected) {
      const waiting = starting || !!target || (s.paused && !current && !s.ready)
      const badge = el.querySelector<HTMLElement>('.badge')!
      const state = waiting ? 'waiting' : !current ? 'selected' : s.playing ? 'live' : 'paused'
      if (badge.dataset.state !== state) {
        badge.dataset.state = state
        badge.innerHTML = icon({ waiting: Clock3, selected: Check, live: AudioLines, paused: Pause }[state])
      }
    }
  }
  for (const el of document.querySelectorAll<HTMLElement>('[data-mood]')) {
    el.setAttribute('aria-pressed', String(s.tune.mood === el.dataset.mood))
  }
  library()
}

let busy = 0
let refreshId = 0
let polling = false
const getLibrary = libraryCache((language) => invoke<Library>('library', { language }))
async function refresh() {
  if (!desktop || busy) return false
  const id = ++refreshId
  try {
    const locale = language
    const snapshot = await invoke<Playback>('snapshot', { language: locale })
    if (busy || id !== refreshId) return false
    const data = await getLibrary(locale, snapshot.revision)
    if (!busy && id === refreshId && language === locale) {
      if (s.likes !== data.likes) favorites = new Set(data.likes.map((t) => t.id))
      s = { ...snapshot, ...data }
      render()
      return true
    }
  } catch (e) {
    if (id === refreshId) showError(feedback(e))
  }
  return false
}
async function send(action: Record<string, unknown>) {
  if (!desktop) {
    if (action.type === 'tune') s.tune = action.tune as Tune
    else if (action.type === 'volume' || action.type === 'fade') s[action.type] = Number(action.value)
    else if (action.type === 'personal') s.personal = Boolean(action.value)
    else if (action.type === 'vocals') s.vocals = action.value as Vocals
    else if (action.type === 'animations') s.animations = Boolean(action.value)
    else if (action.type === 'covers') s.covers = Boolean(action.value)
    else if (action.type === 'queueDepth') s.queueDepth = Number(action.value)
    else if (action.type === 'sleep') {
      s.sleepMinutes = Number(action.minutes)
      s.remaining = s.sleepMinutes * 60
    } else toast(t('desktopPlay'))
    render()
    return false
  }
  busy++
  let accepted = false
  try {
    await invoke('control', { action })
    accepted = true
  } catch (e) {
    toast(feedback(e))
  } finally {
    busy--
  }
  const updated = await refresh()
  return accepted && updated
}

async function like(track: Track) {
  const wasLiked = liked(track)
  const confirmed = await send({ type: 'like', id: track.id })
  if (!confirmed || liked(track) === wasLiked) return
  toast(
    liked(track)
      ? s.personal
        ? t('likedPersonal')
        : t('liked')
      : t('unliked'),
  )
}

$('#dock-play').onclick = $('#play').onclick = () => send({ type: 'toggle' })
$('#back-to-player').onclick = () => {
  $('#play').focus({ preventScroll: true })
  window.scrollTo({ top: 0, behavior: motion.matches ? 'instant' : 'smooth' })
}
$('#skip').onclick = () => {
  if (!s.ready) toast(t('skipWhenReady'))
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
  b.onclick = () => send({ type: 'tune', tune: { ...s.tune, wave: b.dataset.wave }, start: true })
}
for (const b of document.querySelectorAll<HTMLButtonElement>('nav button')) {
  b.onclick = () => {
    tab = b.dataset.tab!
    limit = 50
    $('nav [aria-current]').removeAttribute('aria-current')
    b.setAttribute('aria-current', 'page')
    $('#radio').hidden = tab !== 'radio'
    $('#library').hidden = tab === 'radio'
    library()
  }
}
const dialog = $<HTMLDialogElement>('#options')
$('#app-version').textContent = version
if (desktop) {
  const error = $('#link-error')
  for (const link of document.querySelectorAll<HTMLAnchorElement>('a[target="_blank"]')) {
    link.onclick = async (event) => {
      event.preventDefault()
      error.hidden = true
      const url = link.getAttribute('href')!
      try {
        await invoke('open_link', { url })
      } catch {
        $('#link-url').textContent = url
        error.hidden = false
        if (!dialog.open) dialog.showModal()
        error.scrollIntoView({ block: 'nearest' })
      }
    }
  }
  dialog.addEventListener('close', () => { error.hidden = true })
}
const vocals = initVocals(desktop, (value) => send({ type: 'vocals', value }))
$('#lyrics').onclick = () => {
  if (s.current?.vocal) void vocals.showLyrics(s.current)
}
initFullscreen(desktop, dialog, toast)
$('#settings').onclick = () => {
  dialog.showModal()
  vocals.open()
}
countdown.onclick = () => {
  $('#settings').click()
  sleep.focus()
}
sleep.onchange = () => send({ type: 'sleep', minutes: +sleep.value })
$('#close').onclick = () => dialog.close()
dialog.onclick = (e) => {
  if (e.target === dialog && !dialog.matches(':hover')) dialog.close()
}
window.onkeydown = (e) => {
  if (document.querySelector('dialog[open]') || e.repeat || e.altKey || e.metaKey || e.ctrlKey) return
  if (e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement) return
  if (e.code === 'Space' && !(e.target instanceof HTMLButtonElement && e.target.matches(':focus-visible'))) {
    e.preventDefault()
    send({ type: 'toggle' })
  }
}
const languagePicker = $<HTMLSelectElement>('#language')
function applyLanguage() {
  document.documentElement.lang = language
  languagePicker.value = language
  search.placeholder = t('search')
  const populate = (el: HTMLSelectElement, items: { name: string; nameEn?: string; id: string }[], label: string) => {
    const selected = el.value
    el.replaceChildren(new Option(label, ''), ...items.map((item) => new Option(nameOf(item), item.id)))
    el.value = selected
  }
  populate(stationFilter, waves, t('anyWave'))
  populate(moodFilter, moods, t('anyMood'))
  sleep.replaceChildren(new Option(t('off'), '0'),
    ...[1, 5, 15, 30, 45, 60, 90, 120].map((n) => new Option(n + t('minutes'), String(n))))
  for (const el of document.querySelectorAll<HTMLElement>('[data-text], [data-label], [data-title]')) {
    const { text, label, title } = el.dataset
    if (text) show(el, t(text as Message))
    if (label) el.setAttribute('aria-label', t(label as Message))
    if (title) el.title = t(title as Message)
  }
  for (const m of moods) show($(`[data-mood="${m.id}"] span`), nameOf(m))
  for (const w of waves) {
    const button = $(`[data-wave="${w.id}"]`)
    show(button.querySelector('b')!, nameOf(w))
    show(button.querySelector(':scope > span')!, genreOf(w))
  }
  render()
  void refresh()
}

const languageKey = 'ace-radio.language'
setLanguage(preferredLanguage(localStorage.getItem(languageKey), navigator.language))
languagePicker.onchange = () => {
  setLanguage(preferredLanguage(languagePicker.value, navigator.language))
  localStorage.setItem(languageKey, language)
  $('#toast').hidden = true
  applyLanguage()
}
applyLanguage()
if (desktop) window.setInterval(async () => {
  if (polling) return
  polling = true
  try {
    await refresh()
  } finally {
    polling = false
  }
}, 400)
