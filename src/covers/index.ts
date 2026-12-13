import type { Scene } from './paint'
import { city, china } from './panoramas'
import { morning, jazz } from './rooms'
import { forest, sea } from './nature'
import { space } from './travel'
import { road } from './road'
import { citypop, doomer } from './streets'
import { dacha, edo, tavern, bristol, library, velvet, piano, shoegaze } from './atmospheres'
import { vapor, noughties, cyberpunk, adrenaline } from './electronic'
import { garage, cabaret, vinyl, jamaica, metal, disco } from './stage'
import { variations } from './variations'
import { musicPulse } from '../visualizer'

const scenes: Record<string, Scene> = {
  city,
  china,
  citypop,
  doomer,
  morning,
  jazz,
  forest,
  sea,
  road,
  space,
  dacha,
  edo,
  tavern,
  vapor,
  noughties,
  bristol,
  library,
  cyberpunk,
  garage,
  velvet,
  cabaret,
  vinyl,
  adrenaline,
  piano,
  jamaica,
  shoegaze,
  metal,
  disco,
}
// The player and the hovered card share a single mix per station.
const mixes = Object.fromEntries(Object.keys(scenes).map((id) => [id, variations()]))
const player = document.querySelector<HTMLCanvasElement>('.hero .scene')!
const active = new Set<HTMLCanvasElement>()
// CSS hides idle cards with display:none, removing them from the drawing loop.
const observer = new IntersectionObserver((entries) => {
  for (const entry of entries) {
    const canvas = entry.target as HTMLCanvasElement
    if (entry.isIntersecting) active.add(canvas)
    else active.delete(canvas)
  }
  schedule()
})

let enabled = false
let request = 0
let time = 0
let previous = 0

export function registerCovers() {
  // Library entries are replaced when the list or playback changes.
  observer.disconnect()
  active.clear()
  for (const canvas of document.querySelectorAll<HTMLCanvasElement>('canvas.scene')) {
    observer.observe(canvas)
  }
  schedule()
}

export function enableCovers(value: boolean) {
  enabled = value
  document.body.classList.toggle('animated-covers', value)
  schedule()
}

function schedule() {
  if (enabled && active.size && !document.hidden) {
    if (!request) request = requestAnimationFrame(frame)
  } else {
    cancelAnimationFrame(request)
    request = previous = 0
  }
}

// Keep the static artwork as the base layer. Only the moving parts are redrawn.
function paint(canvas: HTMLCanvasElement, beat: number) {
  const image = canvas.previousElementSibling as HTMLImageElement
  const id = image.dataset.art!
  const scene = scenes[id]
  if (!scene || !image.complete || !image.naturalWidth) return
  const wide = image.naturalWidth > 1000
  const w = wide ? 1086 : 764
  const h = wide ? 362 : 337
  const width = canvas === player ? Math.min(image.naturalWidth * 1.5, 1620) : 396
  const height = Math.round((width * h) / w)
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width
    canvas.height = height
  }
  const c = canvas.getContext('2d')!
  c.clearRect(0, 0, width, height)
  c.save()
  c.scale(width / w, height / h)
  scene(c, time, beat, image, mixes[id](time))
  c.restore()
}

function frame(now: number) {
  request = 0
  if (!enabled || !active.size || document.hidden) return
  if (!previous || now - previous >= 32) {
    if (previous) time += Math.min(now - previous, 100) / 1000
    previous = now
    const beat = musicPulse()
    for (const canvas of active) paint(canvas, beat)
  }
  schedule()
}
