// Three weights for the accents of a scene. The underlying motion never restarts.
export type Mix = readonly [number, number, number]

export function variations(random = Math.random) {
  const weights: [number, number, number] = [0, 0, 0]
  let to = Math.floor(random() * 3)
  let from = to
  let start = 0
  let end = 0
  return (time: number): Mix => {
    if (time >= end) {
      from = to
      to = (from + 1 + Math.floor(random() * 2)) % 3
      // A minimum hold followed by an exponential wait, independent of FPS.
      start = time + 12 - 14 * Math.log1p(-random())
      end = start + 4 + 4 * random()
      weights.fill(0)
    }
    const u = Math.max(0, (time - start) / (end - start))
    const fade = u * u * (3 - 2 * u)
    weights[from] = 1 - fade
    weights[to] = fade
    return weights
  }
}
