import assert from 'node:assert/strict'
import test from 'node:test'
import { variations } from '../src/covers/variations.ts'

test('a transition blends only the two selected accents, with no jump at either end', () => {
  const mix = variations(() => 0)
  assert.deepEqual(mix(0), [1, 0, 0])
  assert.deepEqual(mix(12), [1, 0, 0])
  assert.ok(mix(12.001)[1] < 0.000001)
  assert.deepEqual(mix(14), [0.5, 0.5, 0])
  assert.ok(mix(15.999)[0] < 0.000001)
  assert.deepEqual(mix(16), [0, 1, 0])
  assert.deepEqual(mix(30), [0, 0.5, 0.5])
})

test('the same frame in multiple views cannot advance the random sequence', () => {
  const draws = [0.8, 0.9, 0, 0.5, 0.1, 0.9, 0.2]
  const mix = variations(() => draws.shift())
  // Start on the third accent, move back to the second, then hold for longer.
  for (const time of [0, 12, 15, 18, 19, 35]) {
    const first = [...mix(time)]
    assert.deepEqual(mix(time), first)
    assert.equal(first[0] + first[1] + first[2], 1)
  }
  assert.deepEqual(mix(36), [0, 1, 0])
  assert.equal(draws.length, 0)
})
