import { lmbMode, lmbName, lmbReady } from './engine'
import { graphicsPresets, matchesPreset } from './graphics-presets'
import { gameFileWarning, graphicsSummary } from './pages/play'
import { icons, pathsReady } from './controls'
import { firstRunPlayHint, firstRunReady } from './pages/first-run'
import { listSeparator, t } from './i18n'
import { updateShaderDrawer } from './pages/play'
import { playWhenDone, shadersReady } from './preparation'
import { el, formatDuration, tx } from './render'
import { state } from './state'
import { esc } from './ui'
import { updateMenu } from './updates'

function actionbar(): string {
  return `<footer class="actionbar">
    ${updateMenu()}
    <p class="vi-credit"><span>Akash Gupta</span><small>Based on VODKA by skuza · GPL-3.0</small></p>
    <button type="button" class="foot-status" id="foot-status" data-action="rail-status" title="${tx('Show details')}" hidden>
      <strong id="rail-status-text"></strong>
      <span id="rail-status-detail"></span>
    </button>
    <div class="shader-progress" id="shader-progress" hidden>
      <div><span id="shader-pct" class="shader-pct">…</span><span id="shader-eta"></span></div>
      <div class="progress-track indeterminate" id="shader-track" role="progressbar" aria-label="${tx('Shader preparation progress')}">
        <div class="progress-fill" id="shader-fill"></div>
      </div>
    </div>
    <label id="play-after-label" hidden>
      <input type="checkbox" id="play-after">${tx('Play when done')}
    </label>
    <div class="key-hints" id="key-hints"></div>
    <div class="engine-pick" id="engine-pick" role="group" aria-label="${tx('Game engine')}" hidden>
      <button type="button" data-action="engine-vodka" aria-pressed="true">VODKA</button>
      <button type="button" data-action="engine-lmb" aria-pressed="false">LMB</button>
    </div>
    <div class="launch-group">
      <button type="button" class="btn primary btn-launch" id="topbar-launch" data-action="topbar-launch" disabled>
        ${icons.play}<span>${tx('Play')}</span>
      </button>
      <button type="button" class="btn primary" id="launch-more" popovertarget="launch-menu" aria-label="${tx('More launch options')}" title="${tx('More launch options')}">${icons.chevron}</button>
      <div class="action-menu" popover id="launch-menu" role="group" aria-label="${tx('More launch options')}">
        <button type="button" data-process="play">${icons.play}<span id="launch-now">${tx('Play now (may stutter)')}</span></button>
        <button type="button" data-action="prepare-play" id="prepare-play">${icons.shaders}${tx('Prepare & play')}</button>
        <button type="button" data-process="shaders">${icons.shaders}${tx('Prepare shaders only')}</button>
        <button type="button" data-jump-settings="game">${icons.settings}${tx('Launch options')}</button>
        <button type="button" data-tab="Mods">${icons.mods}${tx('Mods')}</button>
      </div>
    </div>
  </footer>`
}

/** What the launcher is doing, then the setup a Play click would use. */
function statusText(): [string, string] {
  const activity = activityText()
  if (activity) return [activity, '']
  if (lmbMode()) {
    return lmbReady()
      ? [t('Ready to play'), t('{0} {1} · its own settings (LMB settings in Extras)', lmbName(), state.lmb.info!.version)]
      : [t('Finish the LarpMoreBetter setup in Settings → Extras → Game engine'), '']
  }
  if (!firstRunReady()) return [firstRunPlayHint(), '']
  const warning = gameFileWarning()
  if (warning) return [warning, [t('System'), t('Health')].join(' → ')]
  const preset = graphicsPresets().find(matchesPreset)
  return [t('Ready to play'), [preset ? t(preset.label) : t('Custom'), graphicsSummary()].join(listSeparator())]
}

function activityText(): string {
  if (state.stopping) return t('Stopping…')
  if (state.process?.active) {
    if (state.process.kind === 'profile') return t('NV Profile…')
    if (state.process.kind === 'shaders') return t('Preparing shaders')
    const start = state.telemetry.startedAt
    return t('Running · {0}', start ? formatDuration(Date.now() - start) : '00:00')
  }
  if (state.runtimeAuto?.canceling) return t('Canceling…')
  if (state.runtimeBusy || state.runtimeAuto?.active) {
    const progress = state.runtimeProgress
    if (!progress) return t('Installing runtimes…')
    const pkg = state.packages.find(item => item.id === progress.id)
    const label = state.starting && state.runtimeAuto?.active
      ? t('Installing… then starting')
      : t('Installing {0}…', pkg ? t(pkg.title) : progress.id)
    return progress.total && progress.total > 0
      ? label + ' · ' + Math.min(100, Math.round(progress.bytes * 100 / progress.total)) + '%'
      : label
  }
  return state.starting ? t('Starting…') : ''
}

function updateTopbarLiveChip(): void {
  const status = el('foot-status')
  if (!status) return
  const [title, detail] = statusText()
  status.hidden = false
  status.title = detail || title
  el('rail-status-text')!.textContent = title
  el('rail-status-detail')!.textContent = detail.replace(/\d+×\d+/g, size => '⁦' + size + '⁩')
}

let focusAfterStart = false

function requestPlayAfterFocus(): void {
  focusAfterStart = true
}

function updateActionbar(): void {
  const main = el<HTMLButtonElement>('topbar-launch')
  if (!main) return
  const active = !!state.process?.active
  const playing = active && state.process?.kind === 'play'
  const preparing = active && state.process?.kind === 'shaders'
  // The Play handler joins an automatic download. Manual installs own the files exclusively.
  const joining = state.starting && !!state.runtimeAuto?.active && !state.runtimeAuto.canceling
  const blocked = state.editingProfile || state.stopping || (!joining && (state.starting || state.runtimeBusy)) ||
    state.updateInstalling || !!state.setupBusy || !!state.benchmarkActive
  const lmb = lmbMode()
  const label = active
    ? state.stopping ? (playing ? t('Stopping…') : t('Canceling…')) : playing ? t('Stop game') : t('Cancel')
    : joining ? t('Play now') : state.starting ? t('Starting…') : lmb ? t('Play LMB') : t('Play')
  main.innerHTML = `${active ? icons.stop : icons.play}<span>${esc(label)}</span>`
  main.classList.toggle('is-running', active)
  main.disabled = !!state.stopping || (active ? !!state.starting : !!blocked || (lmb ? !lmbReady() : !firstRunReady()))
  main.title = active ? '' : lmb ? (lmbReady() ? t('Starts {0} with its own settings', lmbName()) : t('Finish the LarpMoreBetter setup in Settings → Extras → Game engine'))
    : !firstRunReady() ? firstRunPlayHint() : ''

  // One click switches the engine Play starts. Shown once VI LMB (or any LMB) is found.
  const pick = el('engine-pick')
  if (pick) {
    pick.hidden = !state.lmb.info && !lmb
    for (const button of pick.querySelectorAll<HTMLButtonElement>('button')) {
      const on = (button.dataset.action === 'engine-lmb') === lmb
      button.setAttribute('aria-pressed', String(on))
      button.classList.toggle('is-on', on)
      button.disabled = active || !!blocked || !!state.starting
    }
  }
  const more = el<HTMLButtonElement>('launch-more')!
  // Shader preparation belongs to VODKA. LMB prepares its own shaders when it starts.
  more.hidden = active || lmb
  more.disabled = blocked
  more.classList.toggle('primary', !main.disabled)
  if (active) el('launch-menu')?.hidePopover()
  const now = el('launch-now')
  if (now) now.textContent = joining ? t('Play now') : shadersReady() ? t('Play') : t('Play now (may stutter)')
  el<HTMLButtonElement>('prepare-play')!.disabled = !!state.runtimeBusy || !!state.runtimeAuto?.active || blocked || active || !firstRunReady() || !pathsReady('shaders', state.pathStates)
  el('shader-progress')!.hidden = !preparing
  el('play-after-label')!.hidden = !preparing
  const after = el<HTMLInputElement>('play-after')!
  after.checked = playWhenDone()
  after.disabled = !firstRunReady() || state.stopping
  // The launcher can receive the first process event before or after start returns.
  if (focusAfterStart && preparing && !after.disabled) {
    focusAfterStart = false
    if (document.activeElement === document.body || document.activeElement === more) after.focus()
  } else if (!state.starting && !playWhenDone()) {
    focusAfterStart = false
  }
  updateTopbarLiveChip()
  if (preparing) updateShaderDrawer()
}

export { actionbar, requestPlayAfterFocus, updateActionbar, updateTopbarLiveChip }
