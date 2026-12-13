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

  const song = document.querySelector<HTMLDialogElement>('#song')!
  const words = document.getElementById('words')!
  document.getElementById('close-song')!.onclick = () => song.close()
  let request = 0
  return {
    open: load,
    render(next: Vocals) {
      if (preferences?.mode === next.mode && preferences.model === next.model) return
      preferences = next
      update()
    },
    async showLyrics(track: { title: string; id: string }) {
      const current = ++request
      document.getElementById('song-title')!.textContent = track.title
      words.textContent = 'Открываем текст…'
      song.showModal()
      song.scrollTop = 0
      try {
        const text = await invoke<string>('song_lyrics', { id: track.id })
        if (request === current) words.textContent = text
      } catch (e) {
        if (request === current) words.textContent = String(e)
      }
    },
  }
}
