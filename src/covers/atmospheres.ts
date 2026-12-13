import {
  type Pen,
  type Scene,
  cos,
  sin,
  tau,
  wave,
  rand,
  fract,
  soft,
  oval,
  haze,
  rain,
  ripples,
  glint,
  motes,
  steam,
} from './paint'

// Petals turn edge-on as they tumble. Depth affects both speed and apparent size.
function petals(c: Pen, t: number, color: string, strength: number) {
  c.save()
  for (let i = 0; i < 44; i++) {
    const depth = rand(i + 11)
    const u = fract(rand(i) + t * (0.054 + 0.085 * depth))
    const a = 3 * i + t * (1.2 + depth)
    const x = 556 + 680 * rand(i + 84) - 229 * u + 35 * cos(a) + 15 * sin(t)
    const r = 1.9 + depth ** 2 * 5
    c.save()
    c.globalAlpha = strength * (0.55 + 0.45 * depth)
    c.translate(x, 410 * u - 24 + 9 * sin(a * 2))
    c.rotate(a + sin(t * 1.6))
    c.scale(r, r * cos(1.6 * a))
    c.fillStyle = color
    c.fill(petal)
    c.restore()
  }
  c.restore()
}
const petal = new Path2D('M-1 0 Q0 -1 .95 -.28 L.73 0 L1 .13 Q.38 .88 -1 0')

function candle(c: Pen, t: number, x: number, y: number, brightness: number) {
  const flicker = 0.56 + 0.15 * sin(8 * t + x) + 0.12 * cos(17 * t + y)
  soft(c, x, y, 31, 40, '#ff8615', flicker * brightness)
  soft(c, x + sin(t * 6 + y), y + 2 - 6 * flicker, 4, 14 * flicker, '#ffffbe', 0.95)
}

function rings(c: Pen, t: number, x: number, y: number, w: number, h: number, strength: number) {
  c.save()
  c.strokeStyle = '#ffeede'
  for (let i = 0; i < 22; i++) {
    const u = fract(rand(i + 6) + t * (0.4 + 0.55 * rand(i)))
    const r = 2 + u * 24
    c.globalAlpha = (1 - u) ** 2 * 0.8 * strength
    c.beginPath()
    c.ellipse(x + rand(i + 75) * w, y + rand(i + 90) * h, r, 0.19 * r, 0, 0, tau)
    c.stroke()
  }
  c.restore()
}

function butterflies(c: Pen, t: number, strength: number, color: string) {
  for (let i = 0; strength && i < 4; i++) {
    const u = fract(t * (0.052 + i * 0.011) + rand(i))
    const x = 452 + 660 * u + 27 * sin(2.1 * t + i)
    const y = 147 + 88 * sin(5 * u + 12 * i) + 24 * sin(3.7 * t + i)
    c.save()
    c.globalAlpha = strength * sin(Math.PI * u)
    c.translate(x, y)
    c.rotate(0.43 * sin(4 * t + i))
    c.scale(0.8 + 0.23 * i, 0.8 + 0.23 * i)
    for (const side of [-1, 1]) {
      const lift = sin(t * 26 + i + side * 0.4)
      c.save()
      c.scale(side * (0.57 + 0.43 * lift), 1)
      c.rotate(lift * 0.4)
      oval(c, 3.6, -3.3, 4.1, 5.1, color)
      oval(c, 2.7, 2, 3.1, 2.5, color)
      oval(c, 5.6, -5.4, 1, 1, '#813819')
      c.restore()
    }
    oval(c, 0, 0, 0.65, 4, '#502612')
    c.restore()
  }
}

export const dacha: Scene = (c, t, beat, _, [garden, sun, breeze]) => {
  steam(c, t, 672, 217)
  soft(c, 822, 198, 99, 13, '#ff9820', 0.18 + 0.65 * beat + 0.12 * sin(t * 2))
  soft(c, 645, 33, 178, 168, '#ffe692', (0.17 + 0.44 * sun) * wave(t * 1.3))
  glint(c, 763, 141, 29, '#fffdbb', wave(t * 2) ** 8)
  glint(c, 895, 228, 15, '#ffef93', wave(t * 2.2 + 1) ** 8)
  motes(c, t, 494, 1, 507, 315, '#fffbc6', 0.3 + 0.7 * sun)
  butterflies(c, t, garden, '#fff1bd')
  if (breeze) petals(c, t, '#fff6d0', breeze * 0.65)
}

export const edo: Scene = (c, t, beat, _, [spring, shower, mist]) => {
  if (mist) {
    c.globalAlpha = mist
    haze(c, t, 405, 139, 321, 34, '#dbcffb')
    c.globalAlpha = 1
  }
  soft(c, 999, 182, 51, 56, '#ffae53', 0.49 + beat * 0.33 + 0.16 * sin(t * 4))
  ripples(c, t, 791, 292, 293, 62, '#ff9784')
  ripples(c, t, 999, 340, 35, 22, '#ffdba2')
  rings(c, t, 590, 273, 318, 79, 0.21 + 0.79 * shower)
  petals(c, t, '#ffcde5', 0.37 + spring * 0.63)
  rain(c, t, 1086, 362, shower * 0.47)
}

export const tavern: Scene = (c, t, beat, _, [embers, candles, storm]) => {
  for (const [x, y] of [
    [469, 210],
    [501, 173],
    [768, 25],
    [792, 6],
  ]) {
    candle(c, t, x, y, 0.67 + candles)
  }
  if (storm) {
    c.save()
    c.beginPath()
    c.rect(553, 12, 78, 141)
    c.clip()
    rain(c, t, 1086, 362, storm)
    c.restore()
    soft(c, 591, 68, 90, 90, '#73adff', storm * wave(t * 1.72) ** 15 * 0.57)
  }
  // Individual tongues rise from behind the logs, with cooler tips carried sideways.
  c.globalCompositeOperation = 'screen'
  soft(c, 857, 203, 171, 139, '#ff6b0e', 0.19 + beat * 0.37 + 0.13 * sin(9 * t))
  for (let i = 0; i < 36; i++) {
    const u = fract(rand(i) + t * (0.65 + 0.58 * rand(i + 54)))
    const x = 812 + 88 * rand(i + 37) + u * 14 * sin(i + t * 6)
    const y = 220 - u * (47 + 57 * rand(i + 69))
    const r = 11 * sin(Math.PI * u)
    soft(c, x, y, r, r * 2.8, u < 0.5 ? '#ffb623' : '#ff5d0a', 0.63 * (1 - u))
  }
  motes(c, t * 3.6, 798, 103, 112, 141, '#ffac37', 0.25 + 0.75 * embers)
}

export const bristol: Scene = (c, t, beat, _, [downpour, fog, harbour]) => {
  c.globalAlpha = 0.14 + 0.58 * fog
  haze(c, t * 0.7, 231, 198, 509, 64, '#95bdcb')
  c.globalAlpha = 1
  ripples(c, t, 533, 239, 147, 48, '#d09d72')
  soft(c, 862, 75, 74, 67, '#ff8a21', 0.32 + 0.39 * beat + 0.1 * sin(t * 5))
  for (const [x, y] of [
    [697, 17],
    [626, 161],
    [560, 89],
  ]) {
    soft(c, x, y, 6, 6, '#ff3715', harbour * wave(t * 3 + x) ** 3)
  }
  const strength = 0.54 + 0.46 * downpour
  rings(c, t * 1.8, 772, 262, 272, 98, strength)
  rain(c, t, 1086, 362, strength)
}

export const library: Scene = (c, t, beat, _, [gold, aurora, moon]) => {
  for (const [x, y] of [
    [997, 172],
    [1017, 146],
    [1037, 165],
  ])
    candle(c, t, x, y, 1)
  soft(c, 941, 42, 96, 92, '#bdecff', moon * (0.3 + 0.44 * wave(t)))
  soft(c, 834, 222, 113, 75, '#21ffda', 0.22 + 0.5 * beat)
  // Trails curl out of the binding and stream towards the three suspended books.
  c.globalCompositeOperation = 'screen'
  for (const [x, y, strength] of [
    [711, 199, gold],
    [945, 150, aurora],
    [743, 112, moon],
  ]) {
    const tint = x === 711 ? '#ffbe39' : x === 945 ? '#29ffd3' : '#9edfff'
    for (let i = 0; i < 47; i++) {
      const u = fract(rand(i) + t * (0.24 + rand(i + 28) * 0.1))
      const a = u * 10 + 2 * t + x + 0.8 * rand(i)
      const r = sin(Math.PI * u)
      const px = 808 + (x - 808) * u + r * (34 * sin(a) + 19 * (rand(i + 69) - 0.5))
      const py = 257 + (y - 257) * u - r * (12 + rand(i + 51) * 23)
      glint(c, px, py, i % 8 ? 6 : 15, tint, r * (0.37 + strength * 0.63))
    }
    soft(c, x, y, 59, 27, tint, wave(3 * t + x) * (0.28 + strength * 0.4))
  }
}

export const velvet: Scene = (c, t, beat, _, [roses, clouds, drizzle]) => {
  for (const [x, y] of [
    [927, 263],
    [955, 243],
    [984, 219],
    [1006, 281],
    [1028, 255],
  ]) {
    candle(c, t, x, y, 1 + beat)
  }
  c.save()
  c.clip(arch)
  soft(c, 819, 94, 94, 92, '#ffedda', 0.12 + beat * 0.23)
  haze(c, t, 649, 235, 290, 55, '#ac88bd')
  c.globalAlpha = clouds
  haze(c, t, 688, 93, 225, 32, '#817491')
  rain(c, t, 1086, 362, drizzle * 0.77)
  c.restore()
  petals(c, t, '#a6092c', 0.35 + 0.65 * roses)
}
const arch = new Path2D('M694 312 V163 Q696 58 817 26 Q917 47 916 166 V312Z')

export const piano: Scene = (c, t, beat, _, [winter, rays, dust]) => {
  c.save()
  c.clip(windows)
  for (let i = 0; i < 224; i++) {
    const u = fract(rand(i) + t * (0.13 + 0.23 * rand(i + 95)))
    const x = 493 + 570 * rand(i + 33) + 9 * cos(i + 2 * t) - 20 * u
    const r = 0.9 + rand(i + 69) * 1.6
    c.globalAlpha = 0.36 + winter * 0.58
    oval(c, x, 250 * u, r, r, '#ffffff')
  }
  c.restore()
  // Moving shafts of light run parallel to the sunbeams in the painting.
  c.save()
  c.transform(1, 0, -1.3, 1, 0, 0)
  for (let i = 0; i < 6; i++) {
    const x = 827 + i * 59 + sin(0.6 * t + i) * 31
    soft(c, x, 142, 27, 306, '#fffddc', (0.2 + rays * 0.33) * wave(t + i))
  }
  c.restore()
  glint(c, 897, 185, 29, '#fff0bf', wave(t * 2) ** 5)
  soft(c, 750, 216, 82, 34, '#ffe59e', 0.1 + 0.46 * beat)
  motes(c, t, 420, 33, 594, 294, '#fffad6', 0.42 + 0.58 * dust)
}
const windows = new Path2D(
  'M530 0 H630 V228 L500 235 L487 163Z M691 0 H820 V91 L753 157 L710 175 L688 210Z M865 0 H1037 V228 H1000 V174 H953 L985 114 L911 83 L933 66 H865Z',
)

export const shoegaze: Scene = (c, t, beat, _, [hazeLight, meadow, wind]) => {
  soft(c, 757, 77, 146, 121, '#fff49e', 0.13 + 0.29 * beat + 0.19 * wave(t))
  for (let i = 0; i < 15; i++) {
    const x = 415 + rand(i + 35) * 660 + 48 * sin(t * 0.46 + i)
    const y = 173 + 150 * sin(i + t * 0.63)
    const r = 21 + 57 * rand(i)
    soft(c, x, y, r, r, i % 2 ? '#ff91cc' : '#fff2b8', hazeLight * 0.5 * wave(i + t))
  }
  butterflies(c, t * 0.79, meadow, '#fff9e2')
  petals(c, t * 0.85, '#ff98c2', 0.43 + 0.57 * wind)
  motes(c, t, 510, 94, 544, 260, '#fff9d5', 0.74)
}
