import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const { waves, moods } = JSON.parse(readFileSync(new URL('../src/catalog.json', import.meta.url), 'utf8'))

test('every station has a distinct id and a local WebP cover', () => {
  const ids = new Set()
  for (const { id } of waves) {
    assert.ok(!ids.has(id), 'Duplicate station id: ' + id)
    ids.add(id)
    const art = readFileSync(new URL(`../public/art/${id}.webp`, import.meta.url))
    assert.equal(art.toString('ascii', 8, 12), 'WEBP', id)
  }
})

test('every station offers playable arrangements in every mood', () => {
  for (const wave of waves) {
    for (const choices of [wave.instruments, wave.rhythms, wave.titles]) {
      assert.ok(choices.length && choices.every((choice) => choice.trim()), wave.id)
    }
    assert.ok(wave.sound.split(',')[0].trim(), wave.id)
    for (const mood of moods) {
      // The generator borrows up to 8 BPM from likes and adds up to 6 BPM jitter.
      assert.ok(wave.bpm + mood.offset > 14, wave.id + '/' + mood.id)
    }
  }
})
