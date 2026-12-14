import { invoke } from '@tauri-apps/api/core'
import { feedback, language, t } from './i18n'
import type { Snapshot } from './onAir'

type Report = {
  port: number
  readiness: string
  installed: boolean
  audio: string | null
  disk: number | null
  recordings: number
  mpris: boolean
  llama: boolean
}

export function initDiagnostics(desktop: boolean, snapshot: () => Snapshot) {
  const dialog = document.querySelector<HTMLDialogElement>('#diagnostics')!
  const checks = document.getElementById('checks')!
  const retry = document.querySelector<HTMLButtonElement>('#recheck')!
  const speed = document.getElementById('speed')!

  function showSpeed() {
    if (!dialog.open) return
    const value = snapshot().speed
    const label = value === null ? '' : t('speed') + ' · ' + value.toLocaleString(language, { maximumFractionDigits: 2 }) + '×'
    if (label !== speed.textContent) speed.textContent = label
  }

  function row(title: string, text: string, good: boolean | null) {
    const item = document.createElement('div')
    item.className = good === null ? 'info' : good ? 'good' : 'warning'
    const label = document.createElement('strong')
    label.textContent = title
    const detail = document.createElement('p')
    detail.textContent = text
    item.append(label, detail)
    checks.append(item)
  }

  async function check() {
    if (retry.disabled) return
    if (!desktop) {
      checks.textContent = t('diagnosticPreview')
      return
    }
    retry.disabled = true
    checks.textContent = t('checking')
    try {
      const [r, models] = await Promise.all([
        invoke<Report>('diagnose'), invoke<string[]>('local_models').catch(() => [] as string[]),
      ])
      const { vocals } = snapshot()
      const online = !['offline', 'conflict'].includes(r.readiness)
      const service = online ? t('connected') : r.readiness === 'conflict' ? feedback('@portConflict')
        : r.installed ? t('startService') : t('installAce')
      checks.replaceChildren()
      row('ACE Music · 127.0.0.1:' + r.port, service, online)
      const ready = r.readiness === 'ready'
      const music = !online ? t('noCheck') : ready ? t('modelReady')
        : r.readiness === 'cold' ? t('cold') : r.readiness === 'warming' ? t('warming') : feedback('@checkModels')
      row(t('aceModels'), music, !online ? null : ready)
      row(t('audioOutput'), r.audio ?? t('noOutput'), !!r.audio)
      const model = vocals.model || models[0]
      const cliMissing = model?.startsWith('llama.cpp · ') && !r.llama
      const available = !!model && models.includes(model) && !cliMissing
      const message = available ? model : cliMissing ? t('missingCli') : vocals.model ? t('missing')
        : vocals.mode === 'never' ? t('noModel') : feedback('@installModel')
      row(t('llm'), message, !model && vocals.mode === 'never' ? null : available)
      row(t('sessionBus'), r.mpris ? t('connected') : t('noBus'), r.mpris)
      const usage = r.disk === null ? t('sizeUnknown') : (r.disk / 1048576).toLocaleString(language, {
        maximumFractionDigits: 1,
      }) + (language === 'ru' ? ' МиБ' : ' MiB')
      row(t('disk') + ' · ' + r.recordings, usage, null)
    } catch (e) {
      checks.textContent = feedback(e)
    } finally {
      retry.disabled = false
    }
  }

  document.getElementById('close-checks')!.onclick = () => dialog.close()
  retry.onclick = check
  document.getElementById('check-service')!.onclick = document.getElementById('connection')!.onclick = () => {
    dialog.showModal()
    showSpeed()
    void check()
  }
  return showSpeed
}
