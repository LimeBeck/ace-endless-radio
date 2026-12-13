import { invoke } from '@tauri-apps/api/core'

type Levels = { bands: number[]; beat: number }

const canvas = document.querySelector<HTMLCanvasElement>('#spectrum')!
const ctx = canvas.getContext('2d')!
const play = document.querySelector<HTMLElement>('#play')!
const glow = document.querySelector<HTMLElement>('#glow')!
const { width, height } = canvas
const gradient = ctx.createLinearGradient(0, 0, 0, height)
gradient.addColorStop(0, '#fcffeb')
gradient.addColorStop(0.55, '#d4ff91')
gradient.addColorStop(1, '#bbfa6ede')
ctx.strokeStyle = gradient
ctx.lineCap = 'round'

let active = false
let frame = 0
let pending = false
let lastRead = 0
let previous = 0
let target: Levels | undefined
let bands: number[] = []
let beat = 0

export function musicPulse() {
  return beat
}

// The CRT on the 2000s cover uses the same smoothed levels as the player.
export function musicBand(fraction: number) {
  if (active && bands.length) return bands[Math.round(fraction * (bands.length - 1))]
}

function draw(now: number) {
  // Limit IPC to one small request at a time; interpolate at the display rate.
  if (!pending && now - lastRead >= 32) {
    pending = true
    lastRead = now
    invoke<Levels>('levels')
      .then((data) => {
        if (active) target = data
      })
      .catch(() => animateMusic(false))
      .finally(() => {
        pending = false
      })
  }
  frame = requestAnimationFrame(draw)
  const dt = Math.min(100, now - previous)
  previous = now
  if (!target) return

  const blend = 1 - Math.exp(-dt / 32)
  beat += (target.beat / 255 - beat) * blend
  play.style.setProperty('--beat', beat.toFixed(3))
  glow.style.opacity = (beat * 0.25).toFixed(3)

  if (bands.length !== target.bands.length) bands = target.bands.map(() => 0)
  for (let i = 0; i < bands.length; i++) {
    bands[i] += (target.bands[i] / 255 - bands[i]) * blend
  }
  // Interleave each measured frequency with the midpoint to its neighbour.
  const count = bands.length * 2 - 1
  const step = width / count
  ctx.clearRect(0, 0, width, height)
  ctx.lineWidth = step * 0.56
  ctx.beginPath()
  for (let i = 0; i < count; i++) {
    const strength = (bands[Math.floor(i / 2)] + bands[Math.ceil(i / 2)]) / 2
    const x = (i + 0.5) * step
    ctx.moveTo(x, height - 5)
    ctx.lineTo(x, height - 6 - strength * (height - 11))
  }
  ctx.stroke()
}

export function animateMusic(enabled: boolean) {
  if (active === enabled) return
  active = enabled
  canvas.hidden = !enabled
  if (enabled) {
    previous = performance.now()
    frame = requestAnimationFrame(draw)
  } else {
    cancelAnimationFrame(frame)
    target = undefined
    beat = 0
    bands.fill(0)
    ctx.clearRect(0, 0, width, height)
    play.style.removeProperty('--beat')
    glow.style.removeProperty('opacity')
  }
}
