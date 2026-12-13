import {
  type Pen,
  type Scene,
  cos,
  flight,
  flock,
  fract,
  haze,
  oval,
  rand,
  ripples,
  sin,
  soft,
  tau,
  wave,
} from './paint'
import { sailboat } from './nature'

function reel(c: Pen, x: number, angle: number) {
  c.save()
  c.translate(x, 246.2)
  // Cover the fixed teeth inside the painted metal rim.
  oval(c, 0, 0, 5.6, 5.6, '#30232b')
  c.rotate(angle)
  c.fillStyle = '#efb181'
  for (let j = 0; j < 6; j++) {
    c.fillRect(-0.72, 3.4, 1.44, 2.25)
    c.rotate(tau / 6)
  }
  oval(c, 0, 0, 1.6, 1.6, '#100f1a')
  oval(c, 0, -4.7, 0.84, 0.84, '#fff4d9')
  c.restore()
}

export const citypop: Scene = (c, t, beat, _, [sails, gulls, plane]) => {
  soft(c, 666, 163, 77, 61, '#ffca77', 0.16 + 0.08 * sin(t * 0.78))
  flight(c, t, 1086, plane)
  c.globalAlpha = gulls
  flock(c, t * 0.83, 1086, 105, 11)
  c.globalAlpha = 1
  // The boat and the sun path pass behind the radio, above the sill.
  c.save()
  c.beginPath()
  c.rect(0, 188, 725, 107)
  c.clip()
  ripples(c, t, 657, 209, 88, 84, '#ffedab')
  ripples(c, t * 0.67, 560, 226, 338, 63, '#ffc795')
  const x = 266 + 518 * fract(t / 32 + 0.63)
  sailboat(c, t, x, 232, sails * Math.min(1, (x - 266) / 50))
  c.restore()
  reel(c, 846.2, t * 2.6)
  reel(c, 877.4, t * 3.1)
  soft(c, 862, 195, 92, 7, '#ff824b', 0.15 + 0.45 * beat)
  for (const x of [771, 952]) {
    soft(c, x, 253, 42, 42, '#fe6041', beat * 0.43)
  }
}

// Snow falls in front of the houses. Flakes brighten in the lamp's cone
// and settle at different ground depths instead of crossing the pavement.
function snow(c: Pen, t: number, wind: number, light: number) {
  const drift = 24 + 170 * wind
  for (let i = 0; i < 480; i++) {
    if (i === 160 && !wind) break
    const depth = rand(i + 184)
    const u = fract(t * (0.06 + 0.17 * depth) + rand(i + 17))
    const y = (284 + 136 * depth) * u - 9
    const x = rand(i + 411) * 1300 - u * drift + 8 * sin(1.7 * t + i) + 3 * cos(t * 2.5 + i)
    const drop = y - 105
    const glow = drop > 0 ? Math.max(0, 1 - Math.abs(x - 825 + drop * 0.34) / (12 + drop * 0.58)) : 0
    const r = 0.38 + 1.14 * depth ** 4
    const density = i < 160 ? 1 : wind
    c.globalAlpha = Math.min(1, (1 - u) * 16) * density * (0.38 + 0.42 * depth + 0.2 * glow)
    oval(c, x, y, r, r * 1.16, glow > 0.3 ? '#fff0ba' : '#daebff')
    if (glow > 0.2 && depth > 0.52) soft(c, x, y, 4, 4, '#ffd68e', glow * light)
  }
  c.globalAlpha = 1
}

export const doomer: Scene = (c, t, beat, _, [quiet, wind, traffic]) => {
  const light = 0.39 + 0.06 * sin(t * 1.3) + 0.19 * beat
  soft(c, 826, 111, 47, 34, '#ff9d38', light)
  soft(c, 790, 277, 115, 23, '#ff9939', light * 0.55)
  for (let i = 0; i < 18; i++) {
    const u = fract(t * 0.115 + i / 18)
    const x = 537 + 92 * u + 5 * sin(1.3 * t + i) * u
    soft(c, x, 161 - 45 * u, 6 + u * 22, 7 + 10 * u, '#444168', 0.48 * (1 - u))
  }
  // A TV glows in one apartment as the neighbours' windows dim.
  soft(c, 950, 162, 16, 14, '#86baff', quiet * (0.28 + 0.23 * wave(t * 4.3 + sin(t * 2))))
  for (const [x, y] of [
    [625, 102],
    [769, 202],
    [972, 55],
    [1013, 158],
    [478, 169],
  ]) {
    soft(c, x, y, 19, 19, '#ffae52', (0.16 + 0.54 * quiet) * wave(t * 0.53 + x))
  }
  if (traffic) {
    const u = fract(t / 12 + 0.36)
    const x = 350 + 890 * u
    const a = traffic * sin(Math.PI * u)
    soft(c, x, 256 - 55 * sin(Math.PI * u), 158, 56, '#ffd3a0', a * 0.48)
    for (const offset of [0, 57]) {
      soft(c, x + offset, 305 + 15 * cos(u * 5), 81, 14, '#ffdfad', a * 0.65)
    }
  }
  c.globalAlpha = 0.84 * quiet
  flock(c, t * 0.72, 1086, 51, 7)
  c.globalAlpha = 0.75 * wind
  if (wind) haze(c, t * 3.2, 321, 288, 749, 21, '#cfdfff')
  snow(c, t, wind, light)
}
