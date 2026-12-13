import { invoke } from '@tauri-apps/api/core'

export type Vocals = {
  mode: 'always' | 'never' | 'sometimes'
  model: string
}

export function initVocals(desktop: boolean, save: (v: Vocals) => void) {
  const picker = document.querySelector<HTMLSelectElement>('#model')!
  const controls = document.getElementById('song-settings')!
  const modes = document.querySelectorAll<HTMLInputElement>('input[name=vocals]')
  const status = document.getElementById('models-status')!
  const refresh = document.querySelector<HTMLButtonElement>('#refresh-models')!
  let preferences: Vocals
  let models: string[] = []
  let error = ''

  function update() {
    for (const mode of modes) mode.checked = mode.value === preferences.mode
    controls.hidden = preferences.mode === 'never'
    const chosen = preferences.model || models[0] || ''
    const auto = models.length ? 'Авто · ' + models[0] : 'Авто'
    const missing = !!preferences.model && !models.includes(preferences.model)
    picker.replaceChildren(new Option(auto, ''), ...models.map((name) => new Option(name, name)))
    if (missing) picker.add(new Option(preferences.model, preferences.model))
    picker.value = preferences.model
    picker.title = chosen
    status.textContent = refresh.disabled
      ? 'Ищем локальные модели…'
      : error ||
        (missing
          ? 'Модель недоступна. Выберите другую.'
          : preferences.mode === 'sometimes'
            ? 'Вокал примерно в одном треке из трёх.'
            : 'Новый текст для каждой песни.')
  }

  async function load() {
    if (refresh.disabled || controls.hidden) return
    refresh.disabled = true
    update()
    try {
      models = desktop ? await invoke<string[]>('local_models') : []
      error = !desktop
        ? 'Модели доступны в приложении ACE Radio.'
        : models.length
          ? ''
          : 'Добавьте GGUF для llama.cpp или модель в Ollama.'
    } catch (e) {
      models = []
      error = String(e)
    } finally {
      refresh.disabled = false
      update()
    }
  }

  function change(next: Partial<Vocals>) {
    const wasOff = controls.hidden
    preferences = { ...preferences, ...next }
    update()
    save(preferences)
    if (wasOff && !controls.hidden) void load()
  }

  for (const mode of modes)
    mode.onchange = () => {
      if (mode.checked) change({ mode: mode.value as Vocals['mode'] })
    }
  picker.onchange = () => change({ model: picker.value })
  refresh.onclick = load

  return {
    open: load,
    render(next: Vocals) {
      if (preferences?.mode === next.mode && preferences.model === next.model) return
      preferences = next
      update()
    },
    showLyrics: initSong(() => preferences.model),
  }
}

function initSong(selectedModel: () => string) {
  const song = document.querySelector<HTMLDialogElement>('#song')!
  const words = document.getElementById('words')!
  const actions = document.getElementById('song-actions')!
  const status = document.getElementById('song-status')!
  const translate = document.querySelector<HTMLButtonElement>('#translate-song')!
  const translateLabel = translate.querySelector('span')!
  const copy = document.querySelector<HTMLButtonElement>('#copy-song')!
  const copyLabel = copy.querySelector('span')!
  const translations = new Map<string, Promise<string>>()
  let request = 0
  let original = ''
  let translated = false
  let copiedTimer = 0

  document.getElementById('close-song')!.onclick = () => song.close()
  song.onclose = () => {
    request++
  }

  function display(text: string, russian: boolean) {
    const fraction = song.scrollTop / Math.max(1, song.scrollHeight - song.clientHeight)
    translated = russian
    words.textContent = text
    copyLabel.textContent = 'Скопировать'
    translateLabel.textContent = russian ? 'Показать оригинал' : 'Перевести на русский'
    song.scrollTop = fraction * (song.scrollHeight - song.clientHeight)
  }

  translate.onclick = async () => {
    status.textContent = ''
    if (translated) return display(original, false)
    const current = request
    translate.disabled = true
    translateLabel.textContent = 'Переводим…'
    const key = JSON.stringify([selectedModel(), original])
    let pending = translations.get(key)
    if (!pending) {
      pending = invoke<string>('translate_lyrics', { text: original })
      translations.set(key, pending)
      if (translations.size > 12) translations.delete(translations.keys().next().value!)
    }
    try {
      const text = await pending
      if (request === current) display(text, true)
    } catch (e) {
      translations.delete(key)
      if (request === current) {
        translateLabel.textContent = 'Перевести на русский'
        status.textContent = String(e)
      }
    } finally {
      if (request === current) translate.disabled = false
    }
  }

  copy.onclick = async () => {
    const current = request
    const text = words.textContent!
    status.textContent = ''
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      // WebKitGTK may not grant the asynchronous Clipboard API in a webview.
      if (request !== current || words.textContent !== text) return
      const selection = window.getSelection()
      selection?.selectAllChildren(words)
      if (!selection || !document.execCommand('copy')) {
        status.textContent = 'Выделите текст и нажмите Ctrl+C.'
        return
      }
      selection.removeAllRanges()
    }
    if (request !== current || words.textContent !== text) return
    copyLabel.textContent = 'Скопировано'
    clearTimeout(copiedTimer)
    copiedTimer = window.setTimeout(() => {
      copyLabel.textContent = 'Скопировать'
    }, 1800)
  }

  return async (track: { title: string; id: string; vocal: { language: string | null } | null }) => {
    const current = ++request
    document.getElementById('song-title')!.textContent = track.title
    words.textContent = 'Открываем текст…'
    status.textContent = ''
    actions.hidden = true
    song.showModal()
    song.scrollTop = 0
    try {
      const text = await invoke<string>('song_lyrics', { id: track.id })
      if (request !== current) return
      original = text
      translate.disabled = false
      translate.hidden = track.vocal?.language === 'Russian'
      actions.hidden = false
      display(text, false)
    } catch (e) {
      if (request === current) words.textContent = String(e)
    }
  }
}
