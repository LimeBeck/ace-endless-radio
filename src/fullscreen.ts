import { getCurrentWindow } from '@tauri-apps/api/window'

export function initFullscreen(desktop: boolean, dialog: HTMLDialogElement, report: (s: string) => void) {
  const player = document.querySelector<HTMLElement>('.hero')!
  const toggle = document.querySelector<HTMLButtonElement>('#fullscreen')!
  const app = desktop ? getCurrentWindow() : null
  let active = false
  let switching = false
  let timer = 0
  let scroll = 0
  let previous: HTMLElement | null = null

  function reveal() {
    clearTimeout(timer)
    document.body.classList.remove('quiet')
    if (!active) return
    timer = window.setTimeout(() => {
      // Only hide the chrome when there is no keyboard target left on screen.
      if (player.querySelector('button:active, input:active, :focus-visible')) return
      document.body.classList.add('quiet')
    }, 3000)
  }

  function display(full: boolean) {
    if (full === active) return
    if (full) {
      scroll = window.scrollY
      previous = document.activeElement as HTMLElement | null
    }
    active = full
    document.body.classList.toggle('immersive', active)
    reveal()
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
  player.ondblclick = (e) => {
    if (!(e.target as Element).closest('button, input, .track')) void change()
  }
  for (const event of ['pointermove', 'pointerdown', 'pointerup', 'focusin', 'focusout']) {
    player.addEventListener(event, () => {
      if (active) reveal()
    })
  }
  window.addEventListener('keydown', (e) => {
    if (active) reveal()
    if (document.querySelector('dialog[open]') || e.altKey || e.metaKey || e.ctrlKey) return
    if (e.key === 'F11' || (active && e.key === 'Escape')) {
      e.preventDefault()
      if (!e.repeat) void change()
    }
  })
}
