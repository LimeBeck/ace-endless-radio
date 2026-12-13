import test from 'node:test'
import assert from 'node:assert/strict'
import { onAir } from '../src/onAir.ts'

const tokyo = { wave: 'citypop', mood: 'dream' }
const road = { wave: 'road', mood: 'calm' }
const current = { tune: tokyo, title: 'Токийский залив' }
const next = { tune: road, title: 'Магистраль' }
const live = { tune: tokyo, current, playing: true, phase: 'generating', changing: false }

function labels(changes) {
  const s = { ...live, ...changes }
  return onAir(s, s.tune.wave === 'road' ? 'Дальняя дорога' : 'Токио 80-х', 'Спокойное')
}

test('the hero follows the audible clip until the mixer promotes its successor', () => {
  const switching = { tune: road, changing: true, pending: next }
  for (const ready of [false, true]) {
    const waiting = labels({ ...switching, ready })
    assert.equal(waiting.stationId, 'citypop')
    assert.match(waiting.target, /Дальняя дорога/)
  }
  const promoted = labels({ tune: road, current: next })
  assert.equal(promoted.stationId, 'road')
  assert.equal(promoted.target, '')
  assert.equal(labels({ ...switching, playing: false }).air, 'На паузе')
})

test('a skip and a mood change do not announce a station change', () => {
  const skip = labels({ changing: true })
  assert.equal(skip.target, '')
  assert.equal(skip.caption, 'Ждём следующий трек…')
  const mood = labels({ changing: true, tune: { ...tokyo, mood: 'calm' } })
  assert.equal(mood.stationId, 'citypop')
  assert.equal(mood.target, 'Настроение · Спокойное')
  assert.equal(labels({ ready: true, pending: current }).caption, 'Далее · Токийский залив')
})

test('queue, retry and lyrics remain visible alongside the requested station', () => {
  for (const [phase, status] of [
    ['queued', 'В очереди ACE'],
    ['retry', 'Повторяем попытку'],
    ['lyrics', 'Пишем текст песни'],
    ['arranging', 'Продумываем аранжировку'],
  ]) {
    const result = labels({ phase, changing: true, tune: road })
    assert.match(result.target, /Дальняя дорога/)
    assert.equal(result.caption, status)
  }
})

test('streaming the current clip and generating the next one have distinct labels', () => {
  assert.equal(labels({ pending: null }).caption, 'ACE дописывает трек…')
  assert.equal(labels({ pending: next }).caption, 'ACE создаёт следующий трек…')
  assert.equal(labels({ pending: next, ready: true, tune: road }).caption, next.title)
})

test('initial preparation shows the requested wave and buffer without claiming it is live', () => {
  const starting = { tune: road, current: null, buffered: 4.9 }
  assert.deepEqual(labels(starting), {
    stationId: 'road',
    air: 'Создаём музыку',
    caption: 'Буферизация · 4 с',
    target: '',
  })
  assert.equal(labels({ ...starting, playing: false }).air, 'Моя волна')
})

test('paused playback keeps the current title and reports background preparation', () => {
  const paused = { playing: false, paused: true }
  assert.equal(labels({ ...paused, phase: 'lyrics' }).caption, 'Пишем текст песни')
  assert.equal(labels({ ...paused, phase: 'arranging' }).caption, 'Продумываем аранжировку')
  assert.equal(labels({ ...paused, pending: current }).caption, 'ACE создаёт следующий трек…')
  assert.equal(labels({ ...paused, pending: current, ready: true }).caption, 'Далее · ' + current.title)
})

test('silent retune shows the selected wave and its buffer without announcing playback', () => {
  const paused = { playing: false, paused: true, tune: road, current: null, pending: next }
  assert.deepEqual(labels({ ...paused, buffered: 3.75 }), {
    stationId: 'road', air: 'На паузе', caption: 'Буферизация · 3 с', target: '',
  })
  assert.equal(labels({ ...paused, phase: 'queued' }).caption, 'В очереди ACE')
  const ready = labels({ ...paused, ready: true, phase: 'ready' })
  assert.equal(ready.air, 'На паузе')
  assert.equal(ready.caption, 'Готово · Магистраль')
})
