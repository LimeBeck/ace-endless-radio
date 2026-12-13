import { feedback, language, t } from './i18n'
import { invoke } from '@tauri-apps/api/core'

export type Vocals = {
  mode: 'always' | 'never' | 'sometimes'
  model: string
}

export function initVocals(desktop: boolean, save: (v: Vocals) => void) {
  const picker = document.querySelector<HTMLSelectElement>('#model')!
  const modes = document.querySelectorAll<HTMLInputElement>('input[name=vocals]')
  const status = document.getElementById('models-status')!
  const refresh = document.querySelector<HTMLButtonElement>('#refresh-models')!
  let preferences: Vocals
  let models: string[] = []
  let error = ''
  let renderedLanguage = language

  function update() {
    renderedLanguage = language
    for (const mode of modes) mode.checked = mode.value === preferences.mode
    const chosen = preferences.model || models[0] || ''
    const auto = models.length ? t('auto') + ' · ' + models[0] : t('auto')
    const missing = !!preferences.model && !models.includes(preferences.model)
    picker.replaceChildren(new Option(auto, ''), ...models.map((name) => new Option(name, name)))
    if (missing) picker.add(new Option(preferences.model, preferences.model))
    picker.value = preferences.model
    picker.title = chosen
    status.textContent = refresh.disabled
      ? t('scanning')
      : feedback(error) ||
        (!desktop ? t('desktopModels') : !models.length ? t('noModel') : '') ||
        (missing
          ? t('missing')
          : preferences.mode === 'sometimes'
            ? t('occasional')
            : t('arrangingHint'))
  }

  async function load() {
    if (refresh.disabled) return
    refresh.disabled = true
    update()
    try {
      models = desktop ? await invoke<string[]>('local_models') : []
      error = ''
    } catch (e) {
      models = []
      error = String(e)
    } finally {
      refresh.disabled = false
      update()
    }
  }

  function change(next: Partial<Vocals>) {
    preferences = { ...preferences, ...next }
    update()
    save(preferences)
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
      if (renderedLanguage === language && preferences?.mode === next.mode && preferences.model === next.model) return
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

  function display(text: string, isTranslation: boolean) {
    const fraction = song.scrollTop / Math.max(1, song.scrollHeight - song.clientHeight)
    translated = isTranslation
    words.textContent = text
    copyLabel.textContent = t('copy')
    translateLabel.textContent = isTranslation ? t('original') : t('translate')
    song.scrollTop = fraction * (song.scrollHeight - song.clientHeight)
  }

  translate.onclick = async () => {
    status.textContent = ''
    if (translated) return display(original, false)
    const current = request
    translate.disabled = true
    translateLabel.textContent = t('translating')
    const key = JSON.stringify([language, selectedModel(), original])
    let pending = translations.get(key)
    if (!pending) {
      pending = invoke<string>('translate_lyrics', { text: original, language })
      translations.set(key, pending)
      if (translations.size > 12) translations.delete(translations.keys().next().value!)
    }
    try {
      const text = await pending
      if (request === current) display(text, true)
    } catch (e) {
      translations.delete(key)
      if (request === current) {
        translateLabel.textContent = t('translate')
        status.textContent = feedback(e)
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
        status.textContent = t('copyHint')
        return
      }
      selection.removeAllRanges()
    }
    if (request !== current || words.textContent !== text) return
    copyLabel.textContent = t('copied')
    clearTimeout(copiedTimer)
    copiedTimer = window.setTimeout(() => {
      copyLabel.textContent = t('copy')
    }, 1800)
  }

  return async (track: { title: string; id: string; vocal: { language: string | null } | null }) => {
    const current = ++request
    document.getElementById('song-title')!.textContent = track.title
    words.textContent = t('opening')
    status.textContent = ''
    actions.hidden = true
    song.showModal()
    song.scrollTop = 0
    try {
      const text = await invoke<string>('song_lyrics', { id: track.id })
      if (request !== current) return
      original = text
      translate.disabled = false
      translate.hidden = track.vocal?.language === (language === 'ru' ? 'Russian' : 'English')
      actions.hidden = false
      display(text, false)
    } catch (e) {
      if (request === current) words.textContent = feedback(e)
    }
  }
}
