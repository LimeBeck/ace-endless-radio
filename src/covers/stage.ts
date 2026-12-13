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
  glint,
  motes,
  ripples,
  steam,
  flock,
} from './paint'

// A soft cone with a brighter centre and a falloff towards the floor.
function beam(c: Pen, x: number, y: number, angle: number, tint: string, strength: number) {
  c.save()
  c.translate(x, y)
  c.rotate(angle)
  c.globalCompositeOperation = 'screen'
  soft(c, 0, 0, 33, 31, tint, strength)
  const light = c.createLinearGradient(0, 0, 0, 385)
  light.addColorStop(0, tint)
  light.addColorStop(1, tint + '00')
  c.fillStyle = light
  c.globalAlpha = strength * 0.09
  for (let r = 16; r <= 121; r += 15) {
    c.beginPath()
    c.moveTo(-4, 0)
    c.lineTo(-r, 385)
    c.lineTo(r, 385)
    c.lineTo(4, 0)
    c.fill()
  }
  c.restore()
}

export const garage: Scene = (c, t, beat, _, [rehearsal, dust, lights]) => {
  const pulse = 0.32 * wave(6 * t) + beat * 0.64
  soft(c, 982, 117, 27, 25, '#ff200d', pulse + 0.22)
  soft(c, 456, 38, 86, 87, '#ff9917', 0.18 + (0.09 + 0.43 * lights) * wave(8 * t + cos(11 * t)))
  beam(c, 769, -8, 0.51 + 0.06 * sin(t), '#ffd080', 0.33 + 0.54 * dust)
  motes(c, t, 418, 22, 590, 277, '#ffd080', 0.42 + dust * 0.58)
  for (const [x, y] of [
    [517, 106],
    [715, 93],
    [732, 141],
    [852, 272],
  ]) {
    glint(
      c,
      x + 14 * sin(x + t * 2),
      y,
      29,
      '#ffca51',
      wave(x + t * 3.5) ** 5 * (0.47 + 0.53 * rehearsal),
    )
  }
  soft(c, 596, 227, 60, 67, '#ffb867', (0.25 + 0.36 * rehearsal) * pulse)
}

const bulbs = [
  [481, 203],
  [484, 178],
  [490, 152],
  [501, 127],
  [516, 103],
  [547, 79],
  [580, 71],
  [593, 50],
  [613, 32],
  [638, 19],
  [667, 12],
  [701, 16],
  [731, 23],
  [832, 21],
  [867, 11],
  [903, 14],
  [939, 24],
  [968, 39],
  [988, 55],
  [1008, 78],
  [1036, 96],
  [1054, 118],
  [1067, 144],
  [1076, 171],
  [1082, 201],
]

export const cabaret: Scene = (c, t, beat, _, [chase, solo, finale]) => {
  beam(c, 483, -32, -0.76 + 0.26 * sin(1.3 * t), '#ffb23d', 0.66 + solo * 0.32)
  beam(c, 1046, -38, 0.59 + 0.34 * cos(t), '#ff6a38', finale * 0.82)
  motes(c, t, 480, 1, 515, 308, '#ffe0a5', 0.35 + 0.53 * solo)
  bulbs.forEach(([x, y], i) => {
    const intensity = wave(i * 0.76 - t * 6.4) ** 3 * (0.56 + 0.44 * chase) + beat * 0.45
    soft(c, x, y, 26, 26, '#ffba36', intensity)
    soft(c, x, y, 9, 9, '#fffde5', intensity)
  })
  for (const [x, y] of [
    [752, 87],
    [839, 100],
    [741, 187],
    [825, 233],
  ]) {
    glint(c, x, y, 31, '#ffe8a2', wave(x + 2.8 * t) ** 9)
  }
}

export const vinyl: Scene = (c, t, beat, _, [sampler, lamp, coffee]) => {
  // A printed crescent and two marks revolve at 33⅓ rpm. Keep specular
  // reflections and the tonearm fixed relative to the lamp.
  c.save()
  c.translate(792, 190)
  c.scale(1, 0.797)
  c.rotate((t * tau) / 1.8)
  for (let i = 0; i < 12; i++) {
    const r = 57 + 6.7 * i
    c.beginPath()
    c.arc(0, 0, r, 0.13 * i, 0.13 * i + 0.54)
    c.strokeStyle = '#ffc17955'
    c.lineWidth = 0.84
    c.stroke()
  }
  c.beginPath()
  c.arc(0, 0, 45, 0, 2.18)
  c.strokeStyle = '#ffe7a6'
  c.lineWidth = 3
  c.stroke()
  oval(c, -36, 0, 9, 9, '#852516')
  oval(c, -34, 0, 5, 5, '#ffba66')
  c.restore()
  soft(c, 679, 135, 65, 38, '#ffba53', (0.22 + 0.5 * lamp) * wave(t * 3.49))
  for (let i = 0; i < 16; i++) {
    const col = i % 4
    const row = i >> 2
    const x = 489 + 26 * col - row * 11
    const y = 181 + 6 * col + 22 * row
    const on = wave(t * 6 - i * 1.12) ** 5
    soft(c, x, y, 17, 15, '#ffc628', on * (0.57 + sampler * 0.41) + beat * 0.34)
  }
  c.globalAlpha = coffee
  steam(c, t, 511, 84)
  c.globalAlpha = 1
  motes(c, t, 485, 16, 345, 173, '#ffde9d', lamp * 0.78)
}

export const jamaica: Scene = (c, t, beat, _, [gulls, surf, bass]) => {
  ripples(c, t, 552, 234, 237, 36, '#fff8b2')
  c.globalAlpha = gulls
  if (gulls) flock(c, t, 1086, 65, 11)
  c.globalAlpha = 1
  for (let i = 0; i < 52; i++) {
    const x = 296 + 373 * rand(i)
    const y = 300 - (x - 381) * 0.085 + 6 * sin(2.6 * t + 0.018 * x)
    soft(c, x, y, 19, 3 + surf * 4, '#fffcea', (0.34 + 0.5 * surf) * wave(4 * t + i))
  }
  // Bass cone highlights expand from the dust caps and die out at the surrounds.
  for (const [x, y, r] of [
    [731, 247, 29],
    [814, 249, 34],
    [915, 252, 44],
  ]) {
    const pulse = wave(8 * t + x * 0.03) ** 4 * (0.21 + 0.27 * bass) + beat * 0.64
    soft(c, x, y - 6, r, r, '#ffb639', pulse * 0.7)
    c.globalAlpha = pulse
    c.beginPath()
    c.ellipse(x, y, r * (0.61 + 0.31 * pulse), r * (0.77 + 0.25 * pulse), 0, 0, tau)
    c.strokeStyle = '#ffc563'
    c.lineWidth = 2
    c.stroke()
  }
  c.globalAlpha = 1
}

export const metal: Scene = (c, t, beat, _, [gold, blue, fog]) => {
  beam(c, 514, 16, -0.4 + 0.34 * sin(1.34 * t), '#ffbc44', 0.51 + 0.46 * gold)
  beam(c, 1055, 12, 0.49 + 0.36 * cos(1.72 * t), '#64ccff', 0.49 + 0.5 * blue)
  soft(c, 687, 113, 106, 129, '#ffa114', 0.17 + beat * 0.53)
  c.globalAlpha = 0.29 + 0.66 * fog
  haze(c, t * 2, 622, 298, 284, 67, '#ffe1b0')
  haze(c, t * 1.6, 845, 321, 265, 57, '#b8ddff')
  c.globalAlpha = 1
  glint(c, 813, 226, 27, '#fffac5', wave(t * 2.4) ** 7)
  glint(c, 935, 128, 36, '#ffe4a5', wave(t * 3.1 + 0.9) ** 8)
}

export const disco: Scene = (c, t, beat, _, [violet, cyan, gold]) => {
  beam(c, 446, -8, -0.64 + 0.3 * sin(t), '#3bdcff', 0.35 + cyan * 0.62)
  beam(c, 1061, -10, 0.68 + 0.27 * sin(t * 1.2), '#ff38a5', 0.31 + violet * 0.63)
  const colors = ['#ff5bca', '#69f5ff', '#ffdf8b']
  const weights = [violet, cyan, gold]
  c.globalCompositeOperation = 'screen'
  for (let i = 0; i < 126; i++) {
    const longitude = t * 0.81 + rand(i) * tau
    const latitude = (rand(i + 126) - 0.5) * 2.86
    const depth = cos(longitude) * cos(latitude)
    const tint = colors[i % 3]
    const intensity = (0.37 + weights[i % 3] * 0.54 + 0.32 * beat) * wave(i + 4 * t) ** 2
    if (depth > 0) {
      const x = 780 + 121 * sin(longitude) * cos(latitude)
      const y = 164 + 117 * sin(latitude)
      soft(c, x, y, 12 * depth, 11, tint, intensity)
      if (i % 5 === 0) glint(c, x, y, 26, tint, intensity * depth)
    }
    // Reflected spots sweep the floor in the opposite direction.
    const phase = fract(rand(i) - t * 0.15)
    const x = 161 + 949 * phase
    const y = 289 + 76 * rand(374 + i)
    soft(c, x, y, 16, 5, tint, intensity * sin(Math.PI * phase))
  }
  glint(c, 851, 73, 63, '#ffeaff', 0.36 + 0.33 * wave(t * 3) + beat * 0.31)
}
