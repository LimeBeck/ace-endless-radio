import { musicBand } from '../visualizer'
import {
  type Scene,
  type Pen,
  tau,
  sin,
  cos,
  wave,
  soft,
  glint,
  fract,
  rand,
  rain,
  ripples,
  haze,
} from './paint'

export const vapor: Scene = (c, t, beat, _, [tape, stars, pool]) => {
  ripples(c, t, 660, 241, 101, 121, '#ffeead')
  ripples(c, t, 819, 311, 281, 51, '#fd9adf')
  soft(c, 662, 198, 124, 128, '#ffb475', 0.16 + 0.4 * beat + 0.1 * sin(2 * t))
  // Travelling analogue tracking bands and reflected rings of neon.
  for (let i = 0; i < 3; i++) {
    const y = 440 * fract(t * 0.17 + i * 0.38) - 38
    soft(c, 746, y, 500, 14, i === 1 ? '#fe70d7' : '#73faff', tape * 0.3)
    c.fillStyle = '#ffdffa'
    c.globalAlpha = tape * 0.28
    c.fillRect(350, y, 736, 0.75)
    c.globalAlpha = 1
    const u = fract(t * 0.24 + i / 3)
    c.globalAlpha = (0.19 + pool * 0.68) * sin(Math.PI * u)
    c.beginPath()
    c.ellipse(853, 298, 116 + 195 * u, 5 + u * 42, 0, 0, Math.PI)
    c.strokeStyle = '#75fbff'
    c.lineWidth = 1.5
    c.stroke()
    c.globalAlpha = 1
  }
  for (let i = 0; i < 30; i++) {
    const x = 475 + rand(i) * 538
    const y = 228 - 248 * fract(t * 0.064 + rand(i + 41))
    glint(c, x, y, 8 + rand(i + 120) * 14, '#ffe1fe', wave(i + 2.6 * t) ** 5 * (0.32 + stars * 0.68))
  }
}

const screen = new Path2D('M730 109 Q808 102 886 108 L884 217 Q799 220 725 214 Q723 160 730 109')
export const noughties: Scene = (c, t, beat, _, [aqua, lime, pink]) => {
  c.save()
  c.clip(screen)
  const tint = Math.round(183 * aqua + 104 * lime + 312 * pink)
  c.fillStyle = '#05162b'
  c.fillRect(719, 96, 180, 132)
  const glow = 'hsl(' + tint + ' 100% 64%)'
  c.fillStyle = glow
  for (let i = 0; i < 14; i++) {
    const x = 735 + 10 * i
    const demo = 0.12 + 0.34 * wave(i * 0.43 - t * 4) + 0.3 * wave(i + 7 * t)
    const level = musicBand(i / 13) ?? demo
    const rows = 1 + Math.round(18 * level)
    for (let j = 0; j < rows; j++) c.fillRect(x, 200 - j * 4, 8, 2.8)
    c.fillRect(x, 194 - rows * 4, 8, 1.2)
  }
  soft(c, 804, 184, 106, 64, '#0fefff', 0.19 + beat * 0.21)
  soft(c, 804, 100 + 127 * fract(t / 3), 161, 16, '#c3fff3', 0.17)
  c.restore()
  glint(c, 590 + 25 * cos(t * 2.2), 307 + 6 * sin(t * 2.2), 19, '#baf5ff', wave(2.2 * t) ** 4)
  soft(c, 869, 237, 10, 9, '#caff56', wave(t * 8))
}

const projection = new Path2D(
  'M735 0 H995 V101 L851 170 L868 270 H774 L746 196 L684 185 L676 169 L685 136 L681 93 L710 80Z',
)
export const cyberpunk: Scene = (c, t, beat, _, [traffic, storm, signal]) => {
  c.save()
  c.clip(projection)
  for (let i = 0; i < 70; i++) {
    const y = i * 4 + 4 * fract(t * 1.6)
    c.globalAlpha = 0.09 + signal * 0.17 * wave(i * 0.4 - 5 * t)
    c.fillStyle = '#77ffff'
    c.fillRect(659, y, 336, 1)
  }
  c.globalAlpha = 1
  soft(c, 789, 315 * fract(0.33 * t) - 20, 252, 22, '#74f5ff', 0.33 + signal * 0.42)
  soft(c, 827, 256, 106, 78, '#ff1da2', 0.28 + beat * 0.6)
  c.restore()
  for (let i = 0; i < 18; i++) {
    const u = fract(rand(i) + t * (0.086 + 0.07 * rand(i + 22)))
    const dx = i % 2 ? 1 : -1
    const x = 514 + 351 * (u - 0.5) * dx
    const y = 110 + 95 * rand(i + 36) + 0.14 * (x - 470)
    c.save()
    c.translate(x, y)
    c.rotate(0.14)
    c.globalAlpha = sin(Math.PI * u) * (0.31 + 0.69 * traffic)
    soft(c, -dx * 9, 0, 22, 2.8, dx === 1 ? '#ff336d' : '#5deaff', 1)
    c.fillStyle = '#faffff'
    c.fillRect(-2, -1, 4, 2)
    c.restore()
  }
  haze(c, t, 589, 328, 387, 47, '#de308c')
  rain(c, t, 1086, 362, 0.12 + storm * 0.68)
}

// Project segments from depth. The near ends reach the viewer first and stretch
// outwards while the curved lanes share a vanishing point on the bend.
function streak(c: Pen, angle: number, depth: number, tint: string, width: number) {
  c.strokeStyle = tint
  c.lineWidth = width
  c.beginPath()
  for (let i = 0; i <= 5; i++) {
    const r = 38 / (0.053 + depth + i * 0.02)
    c.lineTo(762 + (r - 32) * cos(angle) - 42 * sin(r * 0.01), 212 + (r - 32) * sin(angle))
  }
  c.stroke()
}

const streakColors = ['#beff12', '#efffff', '#53daff']
export const adrenaline: Scene = (c, t, beat, _, mix) => {
  c.globalCompositeOperation = 'screen'
  soft(c, 761, 211, 128, 77, '#ccff4c', 0.23 + beat * 0.59 + 0.11 * sin(8 * t))
  for (let i = 0; i < 95; i++) {
    const d = 1 - fract(t * (0.71 + rand(i + 82) * 0.42) + rand(i))
    const angle = tau * rand(141 + i)
    c.globalAlpha = (1 - d) * (0.23 + 0.6 * mix[i % 3])
    streak(c, angle, d, streakColors[i % 3], (0.8 + 1.6 * beat) * (1 - d))
  }
}
