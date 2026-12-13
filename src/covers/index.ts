import type { Scene } from './paint'
import { city, china } from './panoramas'
import { morning, jazz } from './rooms'
import { forest, sea } from './nature'
import { space } from './travel'
import { road } from './road'
import { citypop, doomer } from './streets'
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
}
// The player, station card and library entries share a single mix per station.
const mixes = Object.fromEntries(Object.keys(scenes).map((id) => [id, variations()]))
const player = document.querySelector<HTMLCanvasElement>('.hero .scene')!
const active = new Set<HTMLCanvasElement>()
const tracked = new Set<HTMLCanvasElement>()
const observer = new IntersectionObserver((entries) => {
  for (const entry of entries) {
    const canvas = entry.target as HTMLCanvasElement
    if (entry.isIntersecting && tracked.has(canvas)) active.add(canvas)
    else active.delete(canvas)
  }
  schedule()
})

let enabled = false
let request = 0
let time = 0
let previous = 0
let previewTime = -1

export function registerCovers() {
  for (const canvas of tracked) {
    if (!canvas.isConnected) {
      observer.unobserve(canvas)
      active.delete(canvas)
      tracked.delete(canvas)
    }
  }
  for (const canvas of document.querySelectorAll<HTMLCanvasElement>('canvas.scene')) {
    if (tracked.has(canvas)) continue
    tracked.add(canvas)
    observer.observe(canvas)
  }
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
    if (active.has(player)) paint(player, beat)
    // One preview per visible station at 10 fps, even for long favourites lists.
    if (time - previewTime >= 0.095) {
      previewTime = time
      const drawn = new Map<string, HTMLCanvasElement>()
      for (const canvas of active) {
        if (canvas === player) continue
        const id = (canvas.previousElementSibling as HTMLImageElement).dataset.art!
        const copy = drawn.get(id)
        if (!copy) {
          paint(canvas, beat)
          drawn.set(id, canvas)
        } else {
          if (canvas.width !== copy.width || canvas.height !== copy.height) {
            canvas.width = copy.width
            canvas.height = copy.height
          }
          const ctx = canvas.getContext('2d')!
          ctx.clearRect(0, 0, canvas.width, canvas.height)
          ctx.drawImage(copy, 0, 0)
        }
      }
    }
  }
  schedule()
}
