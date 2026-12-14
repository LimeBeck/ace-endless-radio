import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import test from 'node:test'
import { feedback, language, preferredLanguage, setLanguage, t } from '../src/i18n.ts'
import { onAir } from '../src/onAir.ts'

const read = (path) => readFileSync(new URL('../' + path, import.meta.url), 'utf8')

test('the settings link and the desktop launcher use the same GitHub repository', () => {
  const repository = read('src-tauri/Cargo.toml').match(/^repository = "([^"]+)"/m)?.[1]
  const link = read('index.html').match(/<a id="github"[^>]*href="([^"]+)"/)?.[1]
  assert.match(repository, /^https:\/\/github\.com\/[\w.-]+\/[\w.-]+$/)
  assert.equal(link, repository)
})

test('the player, compact controls, credits and download pages credit the music engine', () => {
  const html = read('index.html')
  for (const [start, end] of [['<header>', '</header>'], ['id="dock"', '</div>'], ['id="about"', '</dialog>']]) {
    const section = html.split(start)[1]?.split(end)[0]
    assert.match(section, /<a [^>]*href="https:\/\/acemusic\.ai"[^>]*>\s*ACE Music\s*</)
  }
  for (const file of ['README.md', 'README.ru.md', '.github/workflows/ci.yml']) {
    assert.ok(read(file).includes('[ACE Music](https://acemusic.ai)'), file)
    assert.ok(read(file).includes('ACE-Music-V1-Flash/blob/main/LICENSE'), file)
  }
})

test('a saved language takes priority, and unsupported locales fall back to English', () => {
  assert.equal(preferredLanguage('en', 'ru-RU'), 'en')
  assert.equal(preferredLanguage('ru', 'en-US'), 'ru')
  assert.equal(preferredLanguage(null, 'ru'), 'ru')
  assert.equal(preferredLanguage('invalid', 'ru_RU'), 'ru')
  assert.equal(preferredLanguage(null, 'ja-JP'), 'en')
})

test('both languages cover the HTML labels, tooltips and native feedback IDs', (context) => {
  const previous = language
  context.after(() => setLanguage(previous))
  const labels = [...read('index.html').matchAll(/data-(?:label|title|text)="(\w+)"/g)]
  const native = readdirSync(new URL('../src-tauri/src', import.meta.url))
    .filter((path) => path.endsWith('.rs'))
    .flatMap((path) => read('src-tauri/src/' + path).match(/@\w+/g) || [])
  assert.ok(labels.length && native.length)
  for (const language of ['ru', 'en']) {
    setLanguage(language)
    for (const [, key] of labels) assert.ok(t(key).trim(), key)
    for (const id of native) assert.notEqual(feedback(id), id)
  }
})

test('changing language updates a live transition and its error details', (context) => {
  const previous = language
  context.after(() => setLanguage(previous))
  const state = { playing: true, current: { tune: { wave: 'china' } }, tune: { wave: 'city' }, phase: 'queued' }
  setLanguage('ru')
  assert.equal(onAir(state, 'Ночной город', 'Фокус').caption, 'В очереди ACE')
  assert.equal(feedback('@loadAudio • HTTP 404'), 'Ошибка загрузки звука • HTTP 404')
  setLanguage('en')
  assert.deepEqual(onAir(state, 'City at Night', 'Focus'), {
    stationId: 'china', air: 'On air', caption: 'Queued in ACE', target: 'Up next · City at Night',
  })
  assert.equal(feedback('@loadAudio • HTTP 404'), 'Could not load audio • HTTP 404')
  assert.equal(feedback('ACE Music • HTTP 400'), 'ACE Music • HTTP 400')
  assert.equal(t('translate'), 'Translate to English')
})
