import { type Scene, type Pen, sin, cos, wave, rand, fract, soft, oval, haze, flight } from './paint'

// The distant highway dips into the valley. Project the flat road from the
// point where it levels out, just below the far stretch painted in the sky.
const center = 443
const crest = 216
const focal = 94
const leftEdge = -3.27
const rightEdge = 3.91
const roadbed = new Path2D('M443 216 L925 338 L37 338 Z')

// A repeating strip of asphalt in road coordinates. Keep the fine grain low
// contrast so it doesn't strobe when the foreground passes the camera.
function asphalt() {
  const tile = document.createElement('canvas')
  tile.width = 1024
  tile.height = 512
  const brush = tile.getContext('2d')!
  const pixels = brush.createImageData(tile.width, tile.height)
  for (let x = 0; x < tile.width; x++) {
    const lane = (x - 448) / 128
    const wear = 8 * cos(lane * 4.2) + 4 * sin(lane * 13) + 10 * (rand(x) - 0.5)
    for (let y = 0; y < tile.height; y++) {
      const i = (y * tile.width + x) * 4
      const stone = rand(71 * x + 139 * (y >> 3))
      const grain = 21 * (rand(307 * y + x) - 0.5) + 30 * (stone - 0.5) + wear
      pixels.data[i] = 87 + grain
      pixels.data[i + 1] = 50 + grain * 0.63
      pixels.data[i + 2] = 43 + grain * 0.43
      pixels.data[i + 3] = 255
    }
  }
  brush.putImageData(pixels, 0, 0)
  return tile
}

let texture: HTMLCanvasElement | undefined
let pavement: Pen | undefined
function drive(c: Pen, travel: number) {
  texture ??= asphalt()
  if (!pavement) {
    const canvas = document.createElement('canvas')
    canvas.width = 764
    canvas.height = 337 - crest
    pavement = canvas.getContext('2d')!
  }
  // Sample at integer rows offscreen to avoid seams at thumbnail scale.
  // The same travelled distance drives the asphalt, paint and roadside.
  for (let row = 0; row < pavement.canvas.height; row++) {
    const d = row + 0.5
    const sourceY = fract(-(travel + focal / d) / 2) * texture.height
    pavement.drawImage(texture, 0, Math.floor(sourceY), 1024, 1, center - 3.5 * d, row, d * 8, 1)
  }
  c.save()
  c.clip(roadbed)
  c.drawImage(pavement.canvas, 0, crest)
  const mist = c.createLinearGradient(0, crest, 0, 337)
  mist.addColorStop(0, '#9d6144')
  mist.addColorStop(0.1, '#d482508f')
  mist.addColorStop(0.45, '#b05d342e')
  mist.addColorStop(1, '#19132438')
  c.fillStyle = mist
  c.fillRect(0, crest, 764, 121)

  for (const edge of [leftEdge, rightEdge]) {
    stripe(c, edge, 0.055, 1, 122, '#ffda98bc')
  }
  for (let i = 17; i >= 0; i--) {
    const distance = i + 1 - fract(travel)
    const far = focal / distance
    if (far > 121) continue
    const near = focal / (distance - 0.43)
    stripe(c, -0.14, 0.155, far, near, '#fba23ade')
  }
  soft(c, 606, 252, 215, 83, '#ffb864', 0.43)
  c.restore()
}

function stripe(c: Pen, lane: number, width: number, far: number, near: number, color: string) {
  c.fillStyle = color
  c.beginPath()
  const left = lane - width * 0.5
  const right = lane + width * 0.5
  c.moveTo(center + left * far, crest + far)
  c.lineTo(center + right * far, crest + far)
  c.lineTo(center + right * near, crest + near)
  c.lineTo(center + left * near, crest + near)
  c.fill()
}

function shoulders(c: Pen, travel: number) {
  for (const side of [-1, 1]) {
    const edge = side < 0 ? leftEdge : rightEdge
    for (let i = 9; i >= 0; i--) {
      const d = focal / (2.6 * (i + 1 - fract(travel / 2.6)))
      const x = center + (edge + side * 0.42) * d
      const y = crest + d
      if (x < -8 || x > 805) continue
      const h = d * 0.44
      oval(c, x - h * 0.36, y, h * 0.43, h * 0.05, '#531e1788')
      c.fillStyle = '#532c23'
      c.fillRect(x, y - h, h * 0.09, h)
      c.fillStyle = '#f7b567'
      c.fillRect(x, y - h, h * 0.09, h * 0.24)
      c.fillStyle = '#ea652b'
      c.fillRect(x, y - h * 0.84, h * 0.09, h * 0.09)
    }
    for (let i = 0; i < 58; i++) {
      const seed = i + (side + 1) * 32
      const d = focal / (6 * fract(rand(seed) - travel / 6))
      const x = center + (edge + side * (0.23 + 7 * rand(seed + 250))) * d
      if (x < -30 || x > 794) continue
      const y = crest + d
      const size = (0.03 + 0.22 * rand(seed + 98) ** 3) * d
      c.globalAlpha = Math.min(0.85, (d - 15) / 18)
      oval(c, x - size * 0.38, y, size, size * 0.13, '#5a261f')
      for (let j = -5; j <= 5; j++) {
        const h = (0.32 + 0.68 * rand(seed * 13 + j)) * size
        c.fillStyle = j % 3 ? '#653521' : '#ffa74e'
        c.beginPath()
        c.moveTo(x + j * size * 0.08, y)
        c.lineTo(x + j * size * 0.19, y - h)
        c.lineTo(x + (j + 3) * size * 0.08, y)
        c.fill()
      }
    }
    c.globalAlpha = 1
  }
}

// Keep the tyres and undercarriage at road level. The sprung body rolls
// gently about the rear axle, with all six lamps in the same local space.
const tyres = new Path2D(
  'M477 241 L488 242 L493 231 L507 231 L646 246 L645 279 Q644 289 635 288 L624 288 L616 271 L520 274 Q520 287 515 288 L500 288 L496 278 L479 278 Z',
)
const body = new Path2D(
  'M474 233 L476 221 Q478 217 491 215 L483 214 L483 207 L492 207 L503 190 Q518 179 575 184 Q603 184 612 191 L632 210 Q650 212 652 221 L657 242 L646 264 L514 266 L503 243 Q492 217 494 264 L484 260 Z',
)

function coupe(c: Pen, image: HTMLImageElement, t: number, beat: number, wind: number) {
  c.fillStyle = '#1f1321b0'
  c.beginPath()
  c.moveTo(620, 289)
  c.bezierCurveTo(399, 301, 341, 273, 568, 271)
  c.lineTo(634, 276)
  c.fill()
  soft(c, 556, 282, 135, 15, '#100e19', 0.9)
  c.save()
  c.clip(tyres)
  c.drawImage(image, 0, 0)
  c.restore()

  const lift = sin(t * 6.8) * 0.51 + sin(t * 11.3) * 0.23
  c.save()
  c.translate(569, 268 + lift)
  c.rotate(0.0035 * sin(t * 3.3) + 0.0017 * cos(t * 6.8))
  c.scale(1.008, 1.012)
  c.translate(-569, -268)
  c.save()
  c.clip(body)
  c.drawImage(image, 0, 0)
  c.restore()
  for (const x of [523, 533, 542, 623, 633, 643]) {
    soft(c, x, 234, 8, 11, '#ff3310', 0.36 + 0.5 * beat)
    soft(c, x, 234, 3, 6, '#ffca70', 0.25 + 0.6 * beat)
  }
  soft(c, 552 + 28 * sin(0.8 * t), 186, 39, 4, '#fff59d', wave(t * 1.6))
  c.restore()

  // Dust trails start at the two rear contact patches, expanding as they
  // drift towards the camera and off to the sunlit side of the road.
  for (let i = 0; i < 83; i++) {
    const u = fract(rand(i) + t * (0.76 + rand(i + 124) * 0.45))
    const x = (i % 3 ? 634 : 509) + (rand(i + 106) - 0.27) * u * 159
    const y = 284 + u * (21 + 48 * rand(i + 183)) - sin(u * Math.PI) * (9 + 23 * rand(i + 29))
    const density = (i % 3 ? 0.56 : 0.17) * (0.42 + wind)
    soft(c, x, y, 7 + 52 * u, 4 + u * 34, '#ffb36e', density * sin(Math.PI * u) * (1 - u))
  }
}

export const road: Scene = (c, t, beat, image, [plane, wind, sunset]) => {
  const travel = t * 1.24
  haze(c, 0.85 * t, 311, 121, 451, 10, '#ffc063')
  c.save()
  c.translate(0, -44)
  flight(c, t, 764, plane)
  c.restore()
  drive(c, travel)
  shoulders(c, travel)
  if (wind) {
    // Blown sand moves across the far lane, behind the car.
    c.globalAlpha = wind
    haze(c, 5 * t, 231, 222, 492, 36, '#ffce8e')
    c.globalAlpha = 1
  }
  coupe(c, image, t, beat, wind)
  if (sunset) {
    const flare = sunset * (0.45 + 0.32 * wave(t * 1.7) + 0.21 * beat)
    soft(c, 541, 103, 141, 95, '#ffb460', 0.64 * flare)
    soft(c, 541, 103, 189, 4, '#ffe4af', flare)
    for (let i = 0; i < 5; i++) {
      const d = i * 47 + 84 + 9 * sin(t * 1.35)
      const radius = 7 + 28 * rand(i + 317)
      soft(c, 541 - d, 103 + d * 0.61, radius, radius, i % 2 ? '#ffe09e' : '#ff9160', 0.54 * flare)
    }
  }
}
