import {
  type Scene,
  type Pen,
  cos,
  sin,
  fract,
  wave,
  flock,
  haze,
  leaves,
  rand,
  soft,
  ripples,
  rain,
} from './paint'

export const forest: Scene = (c, t, beat, _, [sun, shower, fireflies]) => {
  c.fillStyle = `rgba(12, 25, 58, ${0.27 * fireflies + 0.16 * shower})`
  c.fillRect(0, 0, 764, 337)
  c.globalAlpha = 0.4 + 0.6 * shower
  haze(c, t * 0.6, 160, 97, 436, 24, '#f3f4cf')
  haze(c, t * 0.85, 280, 158, 360, 32, '#ebf9e9')
  haze(c, t * 0.7, 351, 204, 242, 20, '#d7efdf')
  c.globalAlpha = 1
  // Light through gaps in the canopy.
  c.save()
  c.translate(686, 16)
  c.rotate(0.82 + 0.04 * sin(t * 0.6))
  const shaft = c.createLinearGradient(0, 0, 0, 330)
  shaft.addColorStop(0, '#fff8ae')
  shaft.addColorStop(1, '#fff7bb00')
  c.fillStyle = shaft
  for (let i = 0; i < 8; i++) {
    const x = -37 + rand(i + 32) * 57
    const w = rand(i + 113) * 9 + 3
    c.globalAlpha = (0.15 + 0.18 * wave(i + t * 1.36) + beat * 0.07) * sun
    c.beginPath()
    c.moveTo(x, 0)
    c.lineTo(x + w, 0)
    c.lineTo(3 * (x + w), 330)
    c.lineTo(x * 3, 330)
    c.fill()
  }
  c.restore()
  // The river has three separate bends. Glints follow the channel.
  for (let i = 0; i < 42; i++) {
    const u = fract(rand(i + 68) + t * 0.18)
    const x = 529 + sin(u * 3.71 - 1.38) * 26 + 6 * sin(i)
    const y = 244 + 37 * u
    soft(c, x, y, 6, 1.3, '#fffee4', wave(i + t * 3.7) * 0.84)
  }
  c.globalAlpha = sun
  flock(c, t * 0.86, 764, 98, 10)
  c.globalAlpha = 0.18 + 0.82 * sun
  leaves(c, t, 764, 337, false)
  c.globalAlpha = 1
  rain(c, t, 764, 337, shower)
  for (let i = 0; fireflies && i < 55; i++) {
    const x = 218 + rand(i + 40) * 499 + 13 * sin(t + i)
    const y = 152 + rand(i * 3) * 173 + 12 * cos(0.95 * t + 5 * i)
    const a = fireflies * wave(t * (1.6 + rand(i)) + i * 3) ** 2
    soft(c, x, y, 10, 10, '#ffe266', a * 0.64)
    soft(c, x, y, 2.6, 2.6, '#ffffad', a)
  }
}

export function sailboat(c: Pen, t: number, x: number, y: number, alpha: number) {
  if (!alpha) return
  c.save()
  c.globalAlpha = alpha
  c.translate(x, y + sin(t * 2.6) * 0.62)
  for (let i = 0; i < 12; i++) {
    const u = fract(t * 0.45 + i / 12)
    c.fillStyle = '#fff8dc80'
    c.fillRect(-8 - u * 32, 2 + sin(t * 3 + i) * u * 2, 4 * (1 - u), 0.75)
    c.fillRect(-6 + 3 * cos(t * 4 + i), 4 + i, 12 * (1 - i / 12), 0.52)
  }
  c.rotate(0.08 * sin(t * 1.9))
  c.fillStyle = '#562847'
  c.beginPath()
  c.moveTo(-13, 0)
  c.lineTo(12, -1)
  c.lineTo(6, 3)
  c.lineTo(-9, 3)
  c.fill()
  c.beginPath()
  c.moveTo(0, -24)
  c.lineTo(0, 0)
  c.strokeStyle = '#5d373d'
  c.stroke()
  c.fillStyle = '#fff1c6'
  c.beginPath()
  c.moveTo(-1, -23)
  c.quadraticCurveTo(-10, -14, -11, -3)
  c.lineTo(-1, -2)
  c.fill()
  c.fillStyle = '#ffb967'
  c.beginPath()
  c.moveTo(2, -18)
  c.lineTo(10, -3)
  c.lineTo(2, -2)
  c.fill()
  c.restore()
}

// Superimpose swells of different lengths. Nearer crests travel farther on screen.
function foam(c: Pen, t: number, front: boolean) {
  const left = front ? 301 : 204
  const start = front ? 250 : 204
  const slope = front ? 0.141 : 0.029
  const age = fract(t * 0.265 + (front ? 0.1 : 0.64))
  const alpha = sin(age * Math.PI)
  const height = (x: number) =>
    start +
    (x - left) * slope +
    (front ? age * 20 : age * 8) +
    2.6 * sin(0.047 * x - 2.26 * t) +
    1.7 * sin(0.143 * x + t * 2.1) +
    0.9 * sin(0.47 * x + t * 4)
  c.beginPath()
  for (let x = left; x <= 766; x += 2) c.lineTo(x, height(x))
  for (let x = 766; x >= left; x -= 2) c.lineTo(x, height(x) - 3 - 7 * rand(x))
  c.closePath()
  c.globalAlpha = 0.38 * alpha
  c.fillStyle = front ? '#fff1c2' : '#6aefe2'
  c.fill()
  for (let i = 0; i < 215; i++) {
    const x = left + rand(i) * (765 - left) + 3 * sin(i + t * 2.8)
    const y = height(x) + rand(i + 98) * 5 - 2
    c.globalAlpha = (0.38 + 0.56 * wave(i + t * 4)) * alpha
    c.fillStyle = '#ffefdc'
    c.fillRect(x, y, 1 + rand(i + 267) * 5, 1.6)
  }
  c.globalAlpha = 1
}

export const sea: Scene = (c, t, beat, _, [sails, gulls, squall]) => {
  c.fillStyle = `rgba(11, 49, 84, ${0.18 * squall})`
  c.fillRect(0, 0, 764, 337)
  haze(c, t * 0.6, 340, 123, 403, 10, '#ffe4af')
  ripples(c, t, 506, 190, 68, 19, '#fff7ab')
  ripples(c, t, 503, 244, 76, 32, '#ffebad')
  soft(c, 505, 195, 37, 13, '#ffeb7f', 0.4 + 0.3 * beat)
  const x = 472 + fract(t / 34 + 0.6) * 344
  sailboat(c, t, x, 189, sails * Math.min(1, (x - 472) / 25))
  foam(c, t, false)
  foam(c, t, true)
  // Windblown spindrift follows a ballistic arc above each breaking crest.
  for (const [cx, cy] of [
    [399, 211],
    [587, 220],
    [623, 213],
    [712, 218],
  ]) {
    const swell = wave(t * 2.2 + cx) * (0.52 + 0.76 * squall)
    soft(c, cx, cy, 27, 7 + 6 * swell, '#fffae0', 0.28 + 0.27 * swell)
    for (let i = 0; i < 44; i++) {
      const u = fract(t * 1.52 + rand(i + 55))
      const x = cx + rand(i) * 19 - 10 + u * (12 + rand(i + 87) * 22)
      const y = cy - (12 + 20 * swell) * rand(211 + i) * 4 * u * (1 - u) + u * u * 14
      c.fillStyle = '#fff5d8'
      c.globalAlpha = (0.38 + 0.5 * swell) * (1 - u)
      c.fillRect(x, y, 0.9 + rand(i + 28), 1.5)
    }
    c.globalAlpha = 1
  }
  c.globalAlpha = gulls
  flock(c, t * 0.94, 764, 103, 13)
  c.globalAlpha = 1
  rain(c, t, 764, 337, squall * 0.85)
}
