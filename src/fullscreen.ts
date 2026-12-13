import { getCurrentWindow } from '@tauri-apps/api/window'

export function initFullscreen(desktop: boolean, dialog: HTMLDialogElement, report: (s: string) => void) {
  const player = document.querySelector<HTMLElement>('.hero')!
  const toggle = document.querySelector<HTMLButtonElement>('#fullscreen')!
  const hide = document.querySelector<HTMLButtonElement>('#hide-interface')!
  const app = desktop ? getCurrentWindow() : null
  let active = false
  let switching = false
  let scroll = 0
  let previous: HTMLElement | null = null

  function setHidden(hidden: boolean) {
    if (hidden) player.focus({ preventScroll: true })
    document.body.classList.toggle('quiet', hidden)
  }

  function display(full: boolean) {
    if (full === active) return
    if (full) {
      scroll = window.scrollY
      previous = document.activeElement as HTMLElement | null
    }
    active = full
    document.body.classList.toggle('immersive', active)
    setHidden(false)
    const label = full ? 'Выйти из полноэкранного режима' : 'На весь экран'
    toggle.setAttribute('aria-label', label)
    toggle.title = label + (full ? ' (Esc)' : ' (F11)')
    if (full) player.focus({ preventScroll: true })
    else {
      window.scrollTo(0, scroll)
      previous?.focus({ preventScroll: true })
    }
  }

  async function change() {
    if (switching || dialog.open) return
    switching = true
    try {
      if (app) {
        await app.setFullscreen(!active)
        display(!active)
      } else if (document.fullscreenElement) await document.exitFullscreen()
      else await document.documentElement.requestFullscreen()
    } catch (error) {
      report('Не удалось переключить полноэкранный режим. ' + String(error))
    } finally {
      switching = false
    }
  }

  // Keep the layout in sync if the window manager or browser exits fullscreen.
  if (app) {
    const sync = async () => {
      const full = await app.isFullscreen()
      if (!switching) display(full)
    }
    void sync()
    window.addEventListener('resize', sync)
  } else {
    document.addEventListener('fullscreenchange', () => display(!!document.fullscreenElement))
  }
  toggle.onclick = change
  hide.onclick = (e) => {
    e.stopPropagation()
    setHidden(true)
  }
  player.addEventListener('click', () => {
    if (active && document.body.classList.contains('quiet')) setHidden(false)
  })
  player.ondblclick = (e) => {
    if (!(e.target as Element).closest('button, input, .track')) void change()
  }
  window.addEventListener('keydown', (e) => {
    if (document.querySelector('dialog[open]') || e.altKey || e.metaKey || e.ctrlKey) return
    if (active && e.code === 'KeyH') {
      e.preventDefault()
      if (!e.repeat) setHidden(!document.body.classList.contains('quiet'))
    }
    if (active && e.key === 'Tab') setHidden(false)
    if (e.key === 'F11' || (active && e.key === 'Escape')) {
      e.preventDefault()
      if (!e.repeat) void change()
    }
  })
}
