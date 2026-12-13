import { type Scene, type Pen, sin, cos, wave, rand, fract, soft, oval, haze } from './paint'

const suit = new Path2D(
  'M625 186 Q624 179 629 176 Q636 172 642 178 L645 179 L646 185 L651 186 L652 213 L646 213 L647 219 L646 227 L648 242 L646 243 L636 242 L637 239 L640 238 L636 219 L634 239 L636 242 L634 244 L624 243 L625 240 L627 239 L627 212 L624 221 L620 220 L625 196 L629 191 Z',
)

function meteor(c: Pen, x: number, y: number, length: number, a: number) {
  c.save()
  c.translate(x, y)
  c.rotate(-0.44)
  const tail = c.createLinearGradient(0, 0, length, 0)
  tail.addColorStop(0, '#fffaff')
  tail.addColorStop(0.25, '#84ebffbb')
  tail.addColorStop(1, '#38aaff00')
  c.globalAlpha = a
  c.fillStyle = tail
  c.beginPath()
  c.moveTo(0, -1.1)
  c.lineTo(length, 0)
  c.lineTo(0, 1.1)
  c.fill()
  soft(c, 0, 0, 9, 7, '#67eeff', 1)
  oval(c, 0, 0, 1.6, 1.4, '#ffffff')
  c.restore()
}

// Feather the night sky just around the silhouette, leaving the rocky horizon intact.
let sky: HTMLCanvasElement | undefined
function nightSky(image: HTMLImageElement) {
  if (sky) return sky
  sky = document.createElement('canvas')
  sky.width = 72
  sky.height = 100
  const layer = sky.getContext('2d')!
  layer.translate(-600, -154)
  layer.lineJoin = 'round'
  layer.lineWidth = 5
  layer.shadowColor = '#000'
  layer.shadowBlur = 9
  layer.fill(suit)
  layer.stroke(suit)
  layer.shadowBlur = 0
  layer.globalCompositeOperation = 'source-in'
  layer.drawImage(image, 546, 154, 72, 100, 600, 154, 72, 100)
  return sky
}

function satellite(c: Pen, t: number, strength: number) {
  c.save()
  c.globalAlpha = strength
  const u = fract(t / 22 + 0.2)
  c.translate(819 - u * 880, 132 - 92 * sin(Math.PI * u))
  c.rotate(0.32 * cos(t * 0.32) - 0.18)
  const scale = 0.58 + 0.48 * sin(Math.PI * u)
  c.scale(scale, scale)
  c.fillStyle = '#edf8fd'
  c.fillRect(-15, -1, 30, 2)
  for (const x of [-32, 10]) {
    c.fillStyle = '#72bcdf'
    c.fillRect(x, -5, 22, 10)
    c.fillStyle = '#223565'
    for (let i = 0; i < 5; i++) c.fillRect(x + 1 + 4.15 * i, -4, 3.6, 8)
  }
  c.fillStyle = '#e5b373'
  c.fillRect(-6, -7, 12, 14)
  c.fillStyle = '#775077'
  c.fillRect(-6, 1, 12, 6)
  soft(c, 4, -6, 9, 9, '#ddfaff', wave(t * 4) ** 6)
  c.restore()
}

export const space: Scene = (c, t, beat, image, [orbit, shower, aurora]) => {
  // Restore the strip of night sky behind the pilot, then draw the suited
  // silhouette relative to the cliff. Its contact shadow shrinks as it rises.
  c.drawImage(nightSky(image), 600, 154)
  soft(c, 637, 242, 44, 11, '#4eb8f5', 0.21 + 0.08 * sin(t))
  for (let i = 0; i < 82; i++) {
    const x = rand(i) * 764
    const y = rand(i + 86) * 202
    if ((x - 275) ** 2 + (y - 140) ** 2 < 166 ** 2) continue
    const a = wave(t * (1 + 2 * rand(i + 301)) + i * 5) ** 5
    soft(c, x, y, 4, 4, '#a8eeff', a * 0.82)
    c.globalAlpha = a
    c.fillStyle = '#dafbff'
    c.fillRect(x - 2, y - 0.36, 4, 0.72)
    c.fillRect(x - 0.38, y - 2, 0.76, 4)
  }
  c.globalAlpha = 1
  if (orbit) satellite(c, t, orbit)
  for (let i = 0; shower && i < 5; i++) {
    const age = fract(t / 6.3 + i * 0.325 + 0.06) * 5
    if (age < 1) meteor(c, 793 - 327 * age - 69 * i, 8 + 157 * age + 15 * i, 115, shower * sin(age * Math.PI))
  }
  for (let i = 0; aurora && i < 96; i++) {
    const x = 329 + i * 5
    const y = 89 + 15 * sin(x * 0.032 + t) + 33 * cos(x * 0.018 - t * 0.54)
    const alpha = 0.26 * aurora * sin((i * Math.PI) / 96) * (0.6 + 0.4 * wave(i * 6.8 + t))
    soft(c, x, y - 32, 13, 65, '#69ffdc', alpha)
    soft(c, x, y, 11, 21, '#ae88ff', alpha)
  }
  const u = wave(t * 0.82 - 0.53)
  const rise = 6 + (38 - 17 * aurora) * u
  const drift = (14 + 10 * orbit) * sin(t * 0.69)
  soft(c, 639 + drift, 245, 22 + rise * 0.2, 4, '#091434', 0.91 - u * 0.55)
  const x = 636 + drift
  const y = 208 - rise
  c.save()
  c.translate(x, y)
  c.rotate(0.1 * sin(t * 0.91) + 0.055)
  c.translate(-636, -208)
  if (cos(t * 0.82 - 0.53) > 0) {
    const thrust = cos(t * 0.82 - 0.53)
    soft(c, 650, 218, 3, 11, '#89ffff', thrust)
    soft(c, 648, 226, 4, 15, '#43baff', thrust * 0.64)
  }
  c.save()
  c.clip(suit)
  c.drawImage(image, 0, 0)
  c.restore()
  soft(c, 648, 191, 4, 4, '#34ffff', 0.3 + 0.7 * beat)
  c.fillStyle = '#c8ffff'
  c.fillRect(647, 190, 1.8, 1.8)
  c.restore()
  for (let i = 0; i < 14; i++) {
    const f = fract(t * 0.29 + rand(i))
    const px = 551 + 138 * rand(i + 30) + sin(i + t) * 7
    const py = 246 - 76 * f
    soft(c, px, py, 2.4, 2.4, '#a1f8ff', 0.68 * sin(f * Math.PI))
  }
}
