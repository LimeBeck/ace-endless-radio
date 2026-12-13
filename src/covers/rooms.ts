import { type Scene, type Pen, cos, sin, tau, fract, wave, rand, soft, oval } from './paint'

function motes(c: Pen, t: number, x: number, y: number, w: number, h: number, color: string) {
  for (let i = 0; i < 68; i++) {
    const phase = rand(i + 49)
    const u = fract(rand(i) + t * (0.043 + 0.08 * phase))
    const px = x + w * rand(i + 90) + 12 * sin(t + 32 * phase)
    const py = y + h * (1 - u)
    const r = 0.5 + phase * 1.6
    c.globalAlpha = 0.87 * sin(Math.PI * u) * (0.48 + 0.52 * wave(i + t * 2))
    if (i % 4 === 0) soft(c, px, py, 4 * r, 4 * r, color, 0.55)
    oval(c, px, py, r, r, color)
  }
  c.globalAlpha = 1
}

// A rising, widening column of steam carried to the left by a light draft.
function steam(c: Pen, t: number) {
  for (let strand = 0; strand < 4; strand++) {
    for (let i = 0; i < 24; i++) {
      const v = fract(i / 24 + 0.33 * t)
      const x = 422 - 18 * v + 8 * sin(v * 11 - t * 3 + strand * 0.43) + strand * 2
      const y = 266 - 92 * v
      soft(c, x, y, 3 + v * 12, 7 + v * 7, '#fff9e0', 0.12 * (1 - v) ** 1.4)
    }
  }
}

function record(c: Pen, t: number) {
  c.save()
  c.translate(112, 247)
  c.transform(1, -0.013, 0, 0.168, 0, 0)
  c.rotate((t * tau * 33.33) / 60)
  for (let j = 0; j < 2; j++) {
    c.rotate(Math.PI)
    for (let r = 25; r < 62; r += 3) {
      c.beginPath()
      c.arc(0, 0, r, r * 0.009, r * 0.009 + 1.1)
      c.strokeStyle = '#ffdb8e55'
      c.lineWidth = 1.3
      c.stroke()
    }
  }
  c.fillStyle = '#692411'
  c.fillRect(-17, -3, 10, 4)
  oval(c, 15, 0, 3, 3, '#ffc965')
  c.restore()
  // The tone arm stays in place above the moving platter.
  c.strokeStyle = '#27160d'
  c.lineWidth = 3
  c.beginPath()
  c.moveTo(196, 239)
  c.lineTo(166, 235)
  c.lineTo(152, 241)
  c.stroke()
}

function catTail(c: Pen, t: number, alert: number) {
  // The painted tail already reaches the lip of the sill. Only the part below it moves.
  let x = 555.5
  let y = 235.5
  const phase = 1.32 * t + 0.3 * sin(0.51 * t)
  const swing = (0.25 + 0.27 * wave(0.67 * t + 0.8)) * (0.35 + 0.65 * alert)
  const curl = 1.09 + 0.18 * alert + 0.52 * wave(1.05 * t - 1.2) ** 8
  const tail = new Path2D()
  const right: number[] = []
  const strands = new Path2D()
  // Integrate the tangent in fixed steps. The tip follows the swing
  // with a delay, without stretching when the tail uncurls.
  for (let i = 0; i <= 20; i++) {
    const u = i / 20
    const free = 1 - Math.exp(-7 * u * u)
    const bend = Math.max(0, (u - 0.5) * 2)
    const angle =
      0.16 +
      0.08 * Math.exp(-6 * u) +
      free * swing * sin(phase - u) +
      bend * bend * (curl + 0.32 * sin(phase * 1.6 - 2 * u))
    const dx = -sin(angle)
    const dy = cos(angle)
    const radius = 5.35 - 0.85 * u - 1.4 * u ** 3
    tail.lineTo(x - dy * radius, y + dx * radius)
    right.push(x + dy * radius, y - dx * radius)
    if (i === 20) {
      tail.arc(x, y, radius, Math.PI + angle, angle, true)
      break
    }
    for (let j = 0; j < 4; j++) {
      const offset = (2 * rand(i * 4 + j) - 1) * radius
      const a = x + dy * offset
      const b = y - dx * offset
      strands.moveTo(a, b)
      strands.lineTo(a + dx * 3 + offset * 0.1, b + dy * 3)
    }
    x += dx * 1.8
    y += dy * 1.8
  }
  for (let i = right.length - 2; i >= 0; i -= 2) tail.lineTo(right[i], right[i + 1])
  tail.closePath()

  c.save()
  c.translate(1.7, 2.5)
  c.fillStyle = '#2b0e054d'
  c.fill(tail)
  c.restore()
  const fur = c.createLinearGradient(0, 235, 0, 272)
  fur.addColorStop(0, '#2a1c1000')
  fur.addColorStop(0.1, '#2a1c10')
  fur.addColorStop(0.33, '#24160e')
  fur.addColorStop(1, '#372015')
  c.fillStyle = fur
  c.fill(tail)
  c.strokeStyle = '#eb9c4916'
  c.lineWidth = 0.55
  c.stroke(strands)
}

export const morning: Scene = (c, t, beat, _, [quiet, garden, breeze]) => {
  record(c, t)
  steam(c, t)
  catTail(c, t, garden + breeze * 0.55)
  soft(c, 511, 146, 160, 170, '#ffe497', 0.09 + 0.09 * wave(t * 1.5) + 0.21 * quiet)
  soft(c, 146, 101, 79, 80, '#ffb432', 0.19 + 0.21 * beat)
  motes(c, t, 119, 24, 482, 273, '#ffe79c')

  for (let i = 0; breeze && i < 24; i++) {
    const u = fract(rand(i + 12) + t * (0.079 + 0.071 * rand(i)))
    const phase = t * 2.9 + i * 1.6
    c.save()
    c.globalAlpha = breeze * sin(Math.PI * u)
    c.translate(420 + 92 * sin(i) + 267 * u + 19 * sin(phase), 238 * u + 5 * cos(phase))
    c.rotate(phase)
    oval(c, 0, 0, 2 + 3 * rand(i + 87), 0.3 + 2 * wave(phase * 2), i % 2 ? '#ffc5b7' : '#fff1e4')
    c.restore()
  }
  // Butterflies circle the hydrangeas, with different near/far wing phases.
  for (let i = 0; garden && i < 3; i++) {
    const u = t * 0.66 + i * 2.09
    const x = 618 + 83 * cos(u) + 17 * cos(3 * u)
    const y = 118 + 47 * sin(2 * u) + 8 * sin(6 * u) + i * 7
    c.save()
    c.globalAlpha = garden
    c.translate(x, y)
    c.rotate(cos(u) * 0.55)
    for (const dir of [-1, 1]) {
      c.save()
      c.scale(dir * (0.12 + 0.88 * wave(t * 14 + i)), 0.89)
      c.fillStyle = i === 1 ? '#ffe4ab' : '#ffad39'
      c.strokeStyle = '#813209'
      c.lineWidth = 0.83
      c.beginPath()
      c.moveTo(0, 0)
      c.bezierCurveTo(10, -10, 10, -2, 5, 0)
      c.bezierCurveTo(8, 6, 2, 6, 0, 1)
      c.fill()
      c.stroke()
      c.restore()
    }
    c.restore()
  }
}

function spotlight(c: Pen, x: number, y: number, angle: number, size: number, alpha: number) {
  c.save()
  c.translate(x, y)
  c.rotate(angle)
  c.globalAlpha = alpha
  const light = c.createLinearGradient(0, 0, 0, 320)
  light.addColorStop(0, '#fff7b9')
  light.addColorStop(0.55, '#ffc46988')
  light.addColorStop(1, '#ffca5c00')
  c.fillStyle = light
  c.beginPath()
  c.moveTo(-8, 0)
  c.lineTo(8, 0)
  c.lineTo(size, 326)
  c.lineTo(-size, 326)
  c.fill()
  soft(c, 0, 295, size * 1.05, 17, '#ffbc54', 0.8)
  c.restore()
}

export const jazz: Scene = (c, t, beat, _, [solo, notes, midnight]) => {
  spotlight(c, 369, 5, -0.3 + 0.32 * sin(t * 0.96), 87, 0.12 + 0.38 * solo + 0.14 * beat)
  spotlight(c, 680, -28, 0.44 + 0.27 * cos(0.79 * t), 83, 0.08 + 0.33 * solo + 0.23 * beat)
  if (midnight) {
    c.fillStyle = `rgba(29, 10, 62, ${0.28 * midnight})`
    c.fillRect(0, 0, 764, 337)
    soft(c, 538 + 96 * sin(t * 0.65), 111, 137, 166, '#8761ff', midnight * 0.43)
    for (let i = 0; i < 36; i++) {
      const u = fract(i / 36 + t * 0.096)
      const x = 339 + 37 * u + (4 + 24 * u) * sin(13 * u - 1.96 * t)
      soft(c, x, 183 - 190 * u, 8 + 31 * u, 13 + 21 * u, '#ffe4d9', midnight * 0.15 * sin(Math.PI * u))
    }
  }
  soft(c, 104, 256, 69, 71, '#ff7c20', 0.35 + 0.16 * wave(t * 3) + 0.2 * beat)
  motes(c, t, 268, 16, 417, 274, '#ffe5a9')
  c.save()
  c.translate(438, 186)
  c.rotate(-0.07)
  for (let i = 0; i < 37; i++) {
    const pressed = wave(t * 7 + 19 * rand(i + 68)) ** 7
    c.fillStyle = pressed > 0.28 ? '#af572e' : '#ffe798'
    c.fillRect(i * 2.65, -3.3 + pressed * 2, 2.35, 3.25)
    if (i % 7 !== 2 && i % 7 !== 6) {
      c.fillStyle = '#411c0e'
      c.fillRect(i * 2.65 + 1.8, -4, 1.4, 2.5)
    }
  }
  c.restore()
  soft(c, 492, 183, 67, 8, '#ffcf62', 0.4 + 0.46 * beat)
  soft(c, 341, 196, 26, 20, '#ffb52b', 0.12 + 0.47 * beat)
  // Gold notes lift out of the keyboard, following curling arcs over the lid.
  for (let i = 0; notes && i < 7; i++) {
    const u = fract(t * (0.16 + rand(i + 20) * 0.09) + i / 7)
    const x = 464 + rand(i) * 66 + 128 * u + 19 * sin(i + t * 1.7)
    const y = 178 - 153 * u + 8 * cos(t * 1.38 + i)
    c.save()
    c.translate(x, y)
    c.rotate(0.25 + 0.34 * cos(t + i))
    c.globalAlpha = notes * sin(Math.PI * u) * 0.87
    const r = 0.62 + 0.42 * rand(i + 97)
    c.scale(r, r)
    soft(c, 0, -5, 16, 16, '#ffb341', 0.5)
    oval(c, 0, 0, 3.7, 2.5, '#ffea9f')
    c.beginPath()
    c.moveTo(3, 0)
    c.lineTo(3, -14)
    if (i % 2) {
      c.lineTo(13, -17)
      c.lineTo(13, -3)
      c.strokeStyle = '#ffecad'
      c.lineWidth = 1.6
      c.stroke()
      oval(c, 10, -3, 3.7, 2.5, '#ffea9f')
    } else {
      c.quadraticCurveTo(4, -11, 9, -9)
      c.strokeStyle = '#ffecad'
      c.lineWidth = 1.6
      c.stroke()
    }
    c.restore()
  }
}
