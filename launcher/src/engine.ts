// LarpMoreBetter as a second engine. VI starts it through LMB's own launcher, which keeps
// its settings, saves and shader cache in its own folders, so switching never rebuilds either.
import { icons } from './controls'
import { setNotice } from './feedback'
import { t } from './i18n'
import { saveConfig } from './persistence'
import { tx } from './render'
import { state } from './state'
import type { LmbInfo, PlayStats } from './types'
import { esc } from './ui'
import { views } from './views'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'

export function lmbMode(): boolean {
  return state.config.launch.engine === 'lmb'
}

/** LMB is set up well enough for its own launcher to start the game. */
export function lmbReady(): boolean {
  return !!state.lmb.info && !state.lmb.error
}

export function engineLabel(): string {
  return lmbMode() ? 'LarpMoreBetter' : 'VODKA'
}

export async function refreshLmb(): Promise<void> {
  try {
    state.playStats = await invoke<PlayStats>('play_stats')
  } catch { /* play time is optional */ }
  try {
    state.lmb = { info: await invoke<LmbInfo>('lmb_info', { config: state.config }) }
  } catch (error) {
    state.lmb = { error: String(error) }
  }
}

function redraw(): void {
  if (state.tab === 'Settings') views.refreshSettingsViewPreservingFocus()
  views.updateChrome()
}

export async function refreshLmbView(): Promise<void> {
  await refreshLmb()
  redraw()
}

export async function setEngine(lmb: boolean): Promise<void> {
  const before = state.config.launch.engine
  state.config.launch.engine = lmb ? 'lmb' : 'vodka'
  try {
    await saveConfig('Game engine')
  } catch (error) {
    state.config.launch.engine = before
    setNotice(error, true)
  }
  if (lmb) await refreshLmb()
  redraw()
}

export async function setShareSaves(on: boolean): Promise<void> {
  const before = state.config.launch.shareSaves
  state.config.launch.shareSaves = on
  try {
    await saveConfig('Share game saves')
  } catch (error) {
    state.config.launch.shareSaves = before
    setNotice(error, true)
  }
  redraw()
}

export async function chooseLmbFolder(): Promise<void> {
  const chosen = await open({
    title: t('Select the LarpMoreBetter folder'),
    directory: true,
    multiple: false,
    defaultPath: state.config.paths.lmbDir || undefined,
  })
  if (typeof chosen !== 'string') return
  const before = state.config.paths.lmbDir
  state.config.paths.lmbDir = chosen
  try {
    // Check before saving so a wrong folder never replaces a working one.
    await invoke<LmbInfo>('lmb_info', { config: state.config })
    await saveConfig('LarpMoreBetter folder')
  } catch (error) {
    state.config.paths.lmbDir = before
    setNotice(error, true)
  }
  await refreshLmb()
  redraw()
}

export async function openLmbSettings(): Promise<void> {
  try {
    await invoke<void>('open_lmb_settings', { config: state.config })
    // Picking the game folder in LMB creates lmb.toml. Look again when the user comes back.
    window.addEventListener('focus', () => void refreshLmbView(), { once: true })
  } catch (error) {
    setNotice(error, true)
  }
}

export function lmbName(): string {
  return state.lmb.info?.vi ? 'VI LMB' : 'LarpMoreBetter'
}

function lmbStatus(): string {
  const { info, error } = state.lmb
  if (error) return state.config.paths.lmbDir ? error : t('Not installed yet. Check GitHub for updates installs VI LMB, or choose a LarpMoreBetter folder.')
  if (!info) return t('Checking…')
  return info.vi ? t('VI LMB {0} is ready.', info.version) : t('LarpMoreBetter {0} is ready.', info.version)
}

export function renderEngineRows(): string {
  const lmb = lmbMode()
  const tone = lmbReady() ? 'ok' : state.lmb.error && state.config.paths.lmbDir ? 'danger' : 'warn'
  return `<div class="setting-row" data-row-key="engine">
      <div class="setting-info">
        <span class="setting-label">${tx('Play with LarpMoreBetter')}</span>
        <p class="setting-desc">${tx('Off: Play starts VODKA (VI.exe). On: Play starts LarpMoreBetter with its own settings. VI remembers your choice.')}</p>
      </div>
      <div class="setting-control-cell">
        <span class="switch"><input type="checkbox" role="switch" id="extras-engine" data-engine-switch="1"
          aria-label="${tx('Play with LarpMoreBetter')}"${lmb ? ' checked' : ''}${state.process?.active ? ' disabled' : ''}><span class="switch-track" aria-hidden="true"></span></span>
      </div>
    </div>
    <div class="setting-row" data-row-key="lmbDir">
      <div class="setting-info">
        <span class="setting-label">${tx('LarpMoreBetter folder')}</span>
        <small class="engine-status is-${tone}" title="${esc(state.lmb.info?.dir ?? state.config.paths.lmbDir ?? '')}"><bdi>${esc(lmbStatus())}</bdi></small>
        <p class="setting-desc">${tx('Choose the folder you extracted LarpMoreBetter into.')}</p>
      </div>
      <div class="setting-control-cell engine-actions">
        <button type="button" class="btn sm" data-action="choose-lmb">${icons.folder}<span>${tx('Choose…')}</span></button>
        <button type="button" class="btn sm" data-action="open-lmb"${state.lmb.info ? '' : ' disabled'}>${tx('LMB settings')}</button>
      </div>
    </div>
    <div class="setting-row" data-row-key="shareSaves">
      <div class="setting-info">
        <span class="setting-label">${tx('Share game saves')}</span>
        <p class="setting-desc">${tx('Before and after every game, VI copies the newer saves to the other engine, so story progress carries over. What it replaces is kept as a backup in Saves.')}</p>
      </div>
      <div class="setting-control-cell">
        <span class="switch"><input type="checkbox" role="switch" id="extras-share-saves" data-share-saves="1"
          aria-label="${tx('Share game saves')}"${state.config.launch.shareSaves !== false ? ' checked' : ''}${state.process?.active ? ' disabled' : ''}><span class="switch-track" aria-hidden="true"></span></span>
      </div>
    </div>
    ${engineTimes() ? `<p class="setting-desc engine-note"><bdi>${esc(t('Played: {0}', engineTimes()))}</bdi></p>` : ''}
    <p class="setting-desc engine-note">${tx('Each engine keeps its own shader cache and settings, so switching never compiles pipelines again.')}</p>`
}

function hours(seconds: number): string {
  const minutes = Math.floor(seconds / 60)
  return minutes >= 60 ? t('{0} h {1} min', Math.floor(minutes / 60), minutes % 60) : t('{0} min', minutes)
}

/** Play-time split, for comparing the two engines. */
export function engineTimes(format: (seconds: number) => string = hours): string {
  const engines = state.playStats?.engines
  if (!engines?.lmb) return ''
  return [['vodka', 'VODKA'], ['lmb', 'LMB']]
    .filter(([id]) => engines[id])
    .map(([id, name]) => `${name} ${format(engines[id].seconds)}`)
    .join(' · ')
}
