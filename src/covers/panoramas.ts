import {
  type Scene,
  type Pen,
  sin,
  cos,
  fract,
  flock,
  haze,
  leaves,
  oval,
  rand,
  ripples,
  rain,
  soft,
  wave,
} from './paint'

// Both panoramas use a 1086 × 362 drawing plane.
function train(c: Pen, t: number, strength: number) {
  if (!strength) return
  const head = 414 + fract(t / 12 + 0.58) * 735
  c.save()
  c.globalAlpha = strength
  c.beginPath()
  c.rect(488, 253, 452, 42)
  c.clip()
  for (let car = 0; car < 5; car++) {
    const x = head - car * 31
    const angle = (x - 758) * 0.00022
    const y = 273.9 + (x - 758) ** 2 * 0.000103
    c.save()
    c.translate(x, y)
    c.rotate(angle)
    c.fillStyle = '#2c1437'
    c.beginPath()
    c.roundRect(-30, -6.2, 30, 6.6, [1, car === 0 ? 4 : 1, 1, 1])
    c.fill()
    c.fillStyle = '#f29b81'
    c.fillRect(-29, -6.2, 26, 0.6)
    c.fillStyle = '#ec5854'
    c.fillRect(-30, -1.8, 30, 0.8)
    for (let j = 0; j < 7; j++) {
      const left = -28 + j * 3.85
      c.fillStyle = rand(7 * car + j) > 0.22 ? '#ffe4a3' : '#ff967d'
      c.fillRect(left, -4.8, 2.65, 2.1)
    }
    if (car === 0) {
      soft(c, 1, -2, 19, 10, '#ff8a56', 0.9)
      soft(c, 0, -2, 6, 4, '#fff8ba', 1)
      oval(c, 0, -2, 1.6, 0.9, '#ffffd3')
    }
    if (car === 4) soft(c, -29, -2, 5, 4, '#ff4121', 1)
    c.restore()
    if (car === 0) {
      for (let i = 0; i < 18; i++) {
        c.fillStyle = '#ffcf9a'
        c.globalAlpha = strength * 0.32 * wave(i + 7 * t)
        c.fillRect(x - 4 + 4 * sin(i + 4 * t), 292 + i * 1.5, rand(i) * 10, 0.9)
      }
      c.globalAlpha = strength
    }
  }
  c.restore()
}

export const city: Scene = (c, t, beat, _, [commute, dusk, storm]) => {
  // Cloud banks cross the sun. Their shadows and reflections travel together.
  for (let i = 0; i < 3; i++) {
    const x = 440 + fract(0.5 + i * 0.32 + t * 0.026) * 620
    haze(c, t + i, x - 90, 125 + i * 31, 168, 6 + i * 2, '#c23b68')
  }
  for (let i = 0; i < 40; i++) {
    const x = 438 + rand(i + 85) * 592
    const y = 14 + rand(i + 90) * 93
    const a = wave(t * (1 + rand(i) * 2) + i * 5) ** 4
    if (x > 672 && x < 820 && y > 78) continue
    soft(c, x, y, 3.4, 3.4, '#ffe2ff', a * 0.62)
    oval(c, x, y, 0.6, 0.6, '#fff2e5')
  }
  for (const [x, y] of [
    [914, 120],
    [551, 183],
    [466, 202],
    [982, 202],
    [808, 221],
  ]) {
    const a = wave(3.14 * t + x) ** 6
    soft(c, x, y, 6, 6, '#ff433a', a)
    soft(c, x, y, 2, 2, '#ffd995', a)
  }
  // Tiny office windows in different towers switch on independently.
  for (const [x, y, w, h] of [
    [538, 188, 22, 56],
    [515, 211, 17, 36],
    [878, 220, 16, 33],
    [965, 207, 24, 45],
    [452, 205, 20, 40],
    [925, 228, 13, 25],
  ]) {
    for (let i = 0; i < 14; i++) {
      const k = i + Math.floor(x)
      const a = wave(t * 0.93 + rand(k) * 23) ** 5
      c.fillStyle = '#ffd791'
      c.globalAlpha = a * 0.92
      c.fillRect(
        x + Math.floor((rand(k + 10) * w) / 3) * 3,
        y + Math.floor((rand(k + 45) * h) / 3) * 3,
        1.6,
        1,
      )
    }
  }
  c.globalAlpha = dusk
  flock(c, t, 1086, 125, 10)
  c.globalAlpha = 1
  train(c, t, commute)
  ripples(c, t, 751, 280, 87, 58, '#ffd694')
  ripples(c, t * 0.85, 792, 296, 266, 37, '#ff8876')
  soft(c, 750, 309, 42, 41, '#ff6b46', 0.1 + 0.2 * beat)
  // Headlights on the return lane.
  for (let i = 0; i < 23; i++) {
    c.globalAlpha = i < 6 ? 1 : commute
    const x = 930 - fract(t * (0.09 + 0.05 * rand(i)) + rand(i + 47)) * 437
    const y = 274.9 + (x - 758) ** 2 * 0.000103
    soft(c, x, y, 6, 2.4, '#ffd182', 0.86)
    c.fillStyle = '#fff4bf'
    c.fillRect(x, y, 1.8, 0.9)
  }
  c.globalAlpha = 1
  rain(c, t, 1086, 362, storm)
}

export const china: Scene = (c, t, beat, _, [cranes, autumn, lanterns]) => {
  haze(c, t * 0.58, 360, 178, 323, 30, '#fdf3db')
  haze(c, t * 0.8 + 3, 274, 228, 365, 26, '#d9ece1')
  ripples(c, t, 562, 296, 54, 65, '#fff2ae')
  ripples(c, t * 0.8, 737, 212, 47, 9, '#fff6dc')
  // Water clears the lip with horizontal momentum and accelerates downward.
  c.lineCap = 'round'
  for (let i = 0; i < 86; i++) {
    const age = fract(t * (0.85 + 0.33 * rand(i)) + rand(i + 111))
    const bank = rand(i + 157)
    const x = 730 + bank * 25 - (17 + rand(i) * 5) * (1 - Math.exp(-age * 2.7)) + (bank - 0.5) * 9 * age
    const y = 222 + 109 * age * age
    const a = 0.34 * age * (0.25 + rand(i + 126))
    c.globalAlpha = 0.32 + 0.49 * rand(i + 90)
    c.lineWidth = 0.6 + rand(i + 9) * 1.7
    c.strokeStyle = i % 6 === 0 ? '#78a7ae' : '#fffef4'
    c.beginPath()
    c.moveTo(x, y)
    c.lineTo(x - 0.5, y + 1 + 26 * a)
    c.stroke()
  }
  c.globalAlpha = 1
  for (let i = 0; i < 56; i++) {
    const u = fract(t * 1.16 + rand(i))
    const x = 728 + (rand(i + 70) - 0.5) * (28 + u * 72)
    const y = 333 - 72 * u * (1 - u) * rand(i + 131)
    c.globalAlpha = 1 - u
    oval(c, x, y, 0.3 + rand(i + 231) * 0.86, 0.82, '#fffdec')
  }
  c.globalAlpha = 1
  haze(c, t * 5, 653, 332, 134, 21, '#fffbef')
  for (const [x, y] of [
    [777, 166],
    [795, 172],
    [853, 159],
    [924, 165],
    [801, 133],
    [965, 141],
  ]) {
    const a = 0.55 + 0.12 * sin(t * 3 + x) + 0.24 * beat
    soft(c, x, y, 20, 21, '#ff8116', a)
    soft(c, x, y, 5, 7, '#fff091', a + 0.12)
  }
  // Paper lanterns drift away from the temple, receding as they rise.
  for (let i = 0; lanterns && i < 13; i++) {
    const u = fract(rand(i + 101) + t * (0.041 + 0.026 * rand(i + 173)))
    const size = 0.58 + 0.75 * rand(i + 56) - u * 0.33
    const x = 716 + 192 * rand(i) - 176 * u + 11 * sin(t + i)
    c.save()
    c.globalAlpha = lanterns * Math.min(1, u * 7)
    c.translate(x, 184 - u * 212)
    c.scale(size, size)
    c.rotate(0.19 * sin(t * 1.6 + i))
    soft(c, 0, 0, 18, 21, '#ff942b', 0.72)
    c.fillStyle = '#d65318'
    c.beginPath()
    c.roundRect(-4, -6, 8, 11, 2)
    c.fill()
    soft(c, 0, 1, 5, 6, '#ffcf6b', 1)
    oval(c, 0, 4, 2.1, 1, '#fff2b1')
    c.restore()
  }
  c.globalAlpha = cranes
  flock(c, t, 1086, 142, 18, true)
  c.globalAlpha = 0.16 + 0.84 * autumn
  leaves(c, t, 1086, 362, true)
}
