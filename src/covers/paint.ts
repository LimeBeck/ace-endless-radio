import type { Mix } from './variations'

// Scene coordinates are in the artwork's own space. All motion is a function
// of elapsed time, so the large player and its smaller previews stay in sync.
export type Pen = CanvasRenderingContext2D
export type Scene = (c: Pen, time: number, beat: number, image: HTMLImageElement, mix: Mix) => void
export const tau = 2 * Math.PI
export const { sin, cos, abs } = Math
export const fract = (n: number) => n - Math.floor(n)
export const wave = (angle: number) => 0.5 + 0.5 * sin(angle)

// Reproducible positions: no per-frame resampling or particle churn.
const seeds = Array.from({ length: 1024 }, (_, i) => fract(43758.5453 * sin((i + 1) * 12.9898)))
export const rand = (index: number) => seeds[index & 1023]

export function oval(c: Pen, x: number, y: number, w: number, h: number, color: string) {
  c.fillStyle = color
  c.beginPath()
  c.ellipse(x, y, w, h, 0, 0, tau)
  c.fill()
}

// Reuse a small soft-edged sprite for mist, highlights and dust.
const brushes = new Map<string, HTMLCanvasElement>()
export function soft(c: Pen, x: number, y: number, w: number, h: number, tint: string, alpha: number) {
  let brush = brushes.get(tint)
  if (!brush) {
    brush = document.createElement('canvas')
    brush.width = brush.height = 96
    const pen = brush.getContext('2d')!
    const radial = pen.createRadialGradient(48, 48, 0, 48, 48, 48)
    radial.addColorStop(0, tint)
    radial.addColorStop(0.52, tint + '72')
    radial.addColorStop(1, tint + '00')
    pen.fillStyle = radial
    pen.fillRect(0, 0, 96, 96)
    brushes.set(tint, brush)
  }
  const old = c.globalAlpha
  c.globalAlpha = old * Math.min(1, Math.max(0, alpha))
  c.drawImage(brush, x - w, y - h, w * 2, h * 2)
  c.globalAlpha = old
}

export function motes(c: Pen, t: number, x: number, y: number, w: number, h: number, color: string, strength = 1) {
  for (let i = 0; i < 68; i++) {
    const phase = rand(i + 49)
    const u = fract(rand(i) + t * (0.043 + 0.08 * phase))
    const px = x + w * rand(i + 90) + 12 * sin(t + 32 * phase)
    const py = y + h * (1 - u)
    const r = 0.5 + phase * 1.6
    c.globalAlpha = strength * 0.87 * sin(Math.PI * u) * (0.48 + 0.52 * wave(i + t * 2))
    if (i % 4 === 0) soft(c, px, py, 4 * r, 4 * r, color, 0.55)
    oval(c, px, py, r, r, color)
  }
  c.globalAlpha = 1
}

// A rising, widening column of steam carried to the left by a light draft.
export function steam(c: Pen, t: number, cx: number, cy: number) {
  for (let strand = 0; strand < 4; strand++) {
    for (let i = 0; i < 24; i++) {
      const v = fract(i / 24 + 0.33 * t)
      const x = cx - 18 * v + 8 * sin(v * 11 - t * 3 + strand * 0.43) + strand * 2
      const y = cy - 92 * v
      soft(c, x, y, 3 + v * 12, 7 + v * 7, '#fff9e0', 0.12 * (1 - v) ** 1.4)
    }
  }
}

export function glint(c: Pen, x: number, y: number, r: number, color: string, strength: number) {
  if (strength < 0.01) return
  soft(c, x, y, r, r, color, 0.85 * strength)
  c.save()
  c.globalAlpha *= strength
  c.translate(x, y)
  c.rotate(0.19)
  c.scale(r * strength, r * strength)
  c.fillStyle = '#fffdea'
  c.fill(star)
  c.restore()
}
const star = new Path2D('M0 -1 Q.045 -.04 .87 0 Q.045 .04 0 1 Q-.045 .04 -.87 0 Q-.045 -.04 0 -1')

export function haze(c: Pen, t: number, x: number, y: number, w: number, h: number, tint: string) {
  for (let i = 0; i < 24; i++) {
    const u = fract(rand(i) + t * (0.02 + 0.021 * rand(i + 60)))
    const r = rand(i + 35)
    soft(
      c,
      x + w * u,
      y + h * (rand(i + 110) - 0.5) + sin(t * 0.6 + i) * 3,
      w * (0.1 + 0.18 * r),
      h * (0.28 + 0.55 * r),
      tint,
      0.23 * sin(u * Math.PI),
    )
  }
}

export function rain(c: Pen, t: number, w: number, h: number, strength: number) {
  if (!strength) return
  c.save()
  c.strokeStyle = '#d1e9ff'
  for (let depth = 0; depth < 3; depth++) {
    c.globalAlpha = strength * (0.14 + 0.08 * depth)
    c.lineWidth = 0.6 + 0.24 * depth
    c.beginPath()
    for (let i = depth; i < 380; i += 3) {
      const u = fract(rand(i) + (0.66 + 0.48 * depth + 0.18 * rand(i + 141)) * t)
      const x = rand(i + 86) * (w + 105) - u * 105
      const y = u * (h + 24) - 22
      const length = 6 + 6 * depth
      c.moveTo(x, y)
      c.lineTo(x - 0.28 * length, y + length)
    }
    c.stroke()
  }
  c.restore()
}

// A high airliner leaving a tapering contrail, lit from below.
export function flight(c: Pen, t: number, w: number, strength: number) {
  if (!strength) return
  const x = fract(t / 23 + 0.51) * (w + 260) - 30
  c.save()
  c.globalAlpha = strength
  c.translate(x, 143 - x * 0.117)
  c.rotate(-0.116)
  const trail = c.createLinearGradient(-210, 0, 0, 0)
  trail.addColorStop(0, '#fff1d000')
  trail.addColorStop(1, '#ffe6bcdd')
  c.fillStyle = trail
  for (const dy of [-1, 1]) {
    c.beginPath()
    c.moveTo(-209, 5 * dy)
    c.lineTo(-8, dy)
    c.lineTo(-8, 0)
    c.lineTo(-209, dy)
    c.fill()
  }
  c.fillStyle = '#483d5c'
  c.fill(airliner)
  soft(c, 8, 0, 6, 3, '#fff2ac', wave(t * 4) ** 10)
  c.restore()
}
const airliner = new Path2D(
  'M12 0 Q11 -1 7 -1 L2 -1 L-4 -6 L-6 -6 L-3 -1 L-8 -1 L-11 -4 L-12 -4 L-10 1 L-3 1 L-7 6 L-5 6 L2 1 L8 1 Z',
)

// Birds fly in a loose V. The primaries lag the leading edge on each upstroke.
export function flock(c: Pen, t: number, w: number, y: number, size: number, cranes = false) {
  const u = fract(t / (cranes ? 24 : 16) + 0.37)
  for (let i = 0; i < (cranes ? 5 : 7); i++) {
    const n = (i + 1) >> 1
    const k = i % 2 ? 1 : -1
    const f = t * (cranes ? 3.52 : 6.9) + i * 1.36
    const bend = sin(f) * 0.7
    const tip = sin(f - 0.62)
    const x = w * 1.22 - u * w * 1.5 + size * (n * 2.6 + k * 0.35)
    c.save()
    c.translate(x, y + sin(0.009 * x) * 13 + size * (k * n * 1.08 + sin(f) * 0.14 + sin(t + i) * 0.35))
    c.rotate(0.12 * sin(t * 0.7 + i))
    const scale = size * (1 - 0.085 * n)
    c.scale(scale, scale)
    c.globalAlpha *= 0.95
    const ink = cranes ? '#303136' : '#281831'
    if (cranes) {
      c.lineWidth = 0.045
      c.strokeStyle = ink
      c.beginPath()
      c.moveTo(-0.98, -0.08)
      c.quadraticCurveTo(-0.6, -0.12, 0, 0)
      c.lineTo(1, 0.14)
      c.stroke()
      oval(c, -0.78, -0.092, 0.086, 0.06, '#932f22')
      oval(c, 0, 0, 0.42, 0.11, '#f9eed6')
    } else oval(c, 0, 0, 0.23, 0.082, ink)
    for (const side of [-1, 1]) {
      c.save()
      c.scale(side * (cranes ? 0.67 : 1), side < 0 ? 1 : 0.8)
      c.fillStyle = ink
      c.beginPath()
      c.moveTo(-0.12, 0.03)
      c.quadraticCurveTo(0.36, bend - 0.2, 1, tip * 0.86)
      c.quadraticCurveTo(0.45, bend + 0.02, 0.1, 0.095)
      c.fill()
      if (cranes) {
        c.fillStyle = side === 1 ? '#fff4d8' : '#cbcbbf'
        c.beginPath()
        c.moveTo(-0.12, 0)
        c.quadraticCurveTo(0.27, bend - 0.23, 0.67, bend * 0.5 + tip * 0.34)
        c.lineTo(0.38, bend * 0.74)
        c.lineTo(0.12, 0.06)
        c.fill()
      }
      c.restore()
    }
    c.restore()
  }
}

const maple = new Path2D(
  'M0 3 L-4 3 L-3 1 L-7 -3 L-3 -2 L-3 -5 L-1 -3 L0 -8 L2 -3 L4 -4 L3 -1 L7 -2 L3 2 L4 3 L1 3 L0 6Z',
)
export function leaves(c: Pen, t: number, w: number, h: number, red: boolean) {
  const palette = red
    ? ['#a92215', '#ed531e', '#cc3711', '#f57220']
    : ['#cb9b36', '#b2b443', '#677934', '#e2b34a']
  for (let i = 0; i < 25; i++) {
    const near = rand(89 + i)
    const u = fract(rand(i + 39) + t * (0.052 + 0.086 * near))
    const a = t * (1.4 + near) + i * 4
    const x =
      (red ? 0.77 : 0.49) * w +
      (rand(i + 28) - 0.5) * 0.59 * w +
      (red ? -1 : 1) * (u * w * 0.25 + 23 * sin(a))
    const y = u * (h + 36) - 18 + 8 * sin(a * 1.73)
    const k = 0.38 + near ** 3 * 1.4
    c.save()
    c.translate(x, y)
    c.rotate(a + sin(t * 1.25))
    c.scale(k, k * cos(a * 1.65))
    c.fillStyle = palette[i % 4]
    c.globalAlpha *= 0.7 + near * 0.3
    if (red) c.fill(maple)
    else {
      c.beginPath()
      c.moveTo(-7, 0)
      c.quadraticCurveTo(1, -5, 7, 0)
      c.quadraticCurveTo(1, 5, -7, 0)
      c.fill()
    }
    c.restore()
  }
}

export function ripples(
  c: Pen,
  t: number,
  x: number,
  y: number,
  spread: number,
  height: number,
  color: string,
) {
  c.fillStyle = color
  for (let i = 0; i < 96; i++) {
    const k = rand(i + 42)
    const a = t * (2.5 + rand(i) * 3) + i * 23
    const light = wave(a) ** 3
    const cx = x + (rand(i + 190) - 0.5) * spread + sin(a * 0.4) * 6
    const cy = y + k * height + sin(a * 0.7) * 1.1
    c.globalAlpha = 0.12 + 0.7 * light
    c.fillRect(cx, cy, (1 + rand(i + 153) * 14) * (0.2 + light), 0.5 + rand(i) * 0.75)
  }
  c.globalAlpha = 1
}
