import { backendText } from './backend-text'
import { refreshLmbView } from './engine'
import { icons } from './controls'
import { closeDropdown, dropdownTarget, syncDropdowns } from './dropdown'
import { setNotice } from './feedback'
import { t } from './i18n'
import { flushPendingWrites } from './pages/settings'
import { el, formatBytes, isBusyProcess, tx } from './render'
import { state } from './state'
import { type GithubUpdate, type LmbPackage, type SavedVersion, type UpdateInfo, type ZipUpdate } from './types'
import { esc } from './ui'
import { views } from './views'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'

const laterKey = 'vodka.updateLater'

function dismissUpdate(): void {
  const version = state.updateInfo?.latestVersion
  if (!version) return
  state.dismissedVersion = version
  try { localStorage.setItem(laterKey, version) } catch { /* session only */ }
  drawUpdateUi()
  el('rail-update-btn')?.focus({ preventScroll: true })
}

function updateBusy(): boolean {
  return state.editingProfile || isBusyProcess() || state.runtimeBusy || state.modsBusy || !!state.setupBusy || state.updateInstalling
}

function releaseSummary(info: UpdateInfo): string {
  const lines = info.notes.split(/\r?\n/).map(line => line.trim())
  const first = lines.find(line => line && !line.startsWith('#') && !line.startsWith('<!--'))
  return (first ?? info.releaseName).replace(/^[-*+]\s+/, '').replace(/\[([^\]]+)\]\([^)]+\)/g, '$1').replace(/[*\x60]/g, '')
}

function updateMenu(): string {
  return `<button type="button" class="rail-update-btn" id="rail-update-btn" popovertarget="update-menu"
      aria-label="${tx('VI version')}"></button>
    <div class="action-menu" popover id="update-menu" role="group" aria-label="${tx('VI update')}">
      <p>${tx('Installed v{0}', state.boot.appVersion)}</p>
      ${state.boot.platform?.updateMode === 'manual' ? `
      <p>${tx('VI Launcher never checks for updates online. It only goes online when you install a runtime.')}</p>
      ${state.boot.platform?.zipUpdate ? `<button type="button" data-action="update-from-github" id="menu-github">${icons.download}${tx('Check GitHub for updates')}</button>
      <button type="button" data-action="update-from-zip" id="menu-zip">${icons.upload}${tx('Update from ZIP…')}</button>
      <button type="button" data-action="choose-version" id="menu-choose-version">${icons.revert}${tx('Other versions')}</button>` : ''}` : `
      <button type="button" data-action="review-update" id="menu-update" hidden></button>
      <button type="button" data-action="check-update" id="menu-check">${icons.refresh}${tx('Check for updates')}</button>
      <button type="button" data-action="previous-versions" id="menu-versions">${icons.revert}${tx('Other versions')}</button>
      <p role="status" id="update-result" hidden></p>`}
    </div>`
}

export function positionUpdateMenu(): void {
  const menu = el('update-menu')
  const trigger = el('rail-update-btn')
  if (!menu?.matches(':popover-open') || !trigger) return
  const anchor = trigger.getBoundingClientRect()
  const { width, height } = menu.getBoundingClientRect()
  const margin = 12
  const gap = 6
  const left = document.documentElement.dir === 'rtl' ? anchor.right - width : anchor.left
  const above = anchor.top - height - gap
  const below = anchor.bottom + gap
  const top = above >= margin || anchor.top > window.innerHeight - anchor.bottom ? above : below
  menu.style.left = Math.max(margin, Math.min(left, window.innerWidth - width - margin)) + 'px'
  menu.style.top = Math.max(margin, Math.min(top, window.innerHeight - height - margin)) + 'px'
}

function drawUpdateUi(): void {
  const close = document.querySelector<HTMLButtonElement>('[data-action="win-close"]')
  if (close) close.disabled = updateLocksClose()
  const info = state.updateInfo
  const available = state.boot.platform?.updateMode !== 'manual' && info?.updateAvailable ? info : null
  const version = state.boot.appVersion
  const rail = el<HTMLButtonElement>('rail-update-btn')
  if (rail) {
    rail.disabled = state.updateInstalling
    rail.classList.toggle('has-update', !!available && !state.updateInstalling)
    const label = state.updateInstalling ? t('Updating…') : state.updateChecking ? t('Checking…')
      : available ? t('Update v{0}', available.latestVersion) : state.boot.platform?.updateMode === 'manual' ? t('Updates') : t('Check for updates')
    rail.innerHTML = `<bdi dir="ltr" class="rail-update-ver">v${esc(version)}</bdi><span class="rail-update-label">${esc(label)}</span>`
    rail.title = `VI Launcher v${version} · ${label}`
    rail.setAttribute('aria-label', rail.title)
  }
  const review = el<HTMLButtonElement>('menu-update')
  if (review) {
    review.hidden = !available
    review.disabled = updateBusy() || state.updateChecking
    if (available) review.innerHTML = icons.download + tx('Update v{0}', available.latestVersion)
  }
  const check = el<HTMLButtonElement>('menu-check')
  if (check) check.setAttribute('aria-disabled', String(state.updateChecking || state.updateInstalling))
  const versions = el<HTMLButtonElement>('menu-versions')
  if (versions) versions.disabled = updateBusy()
  const progress = el('update-progress')
  if (progress) {
    progress.hidden = !state.updateInstalling
    if (state.updateInstalling) drawInstallProgress(progress)
  }
  const banner = el('update-banner')
  if (!banner) return
  banner.hidden = !available || !state.ready || !!state.process?.active || state.updateInstalling ||
    available.latestVersion === state.dismissedVersion
  if (!available || banner.hidden) return
  if (banner.dataset.version !== available.latestVersion) {
    banner.dataset.version = available.latestVersion
    banner.innerHTML = `
      <div class="update-banner-head">
        ${icons.download}
        <div class="update-banner-copy">
          <strong>${tx('VI {0} is available', available.latestVersion)}</strong>
          <small>${esc(releaseSummary(available))}</small>
        </div>
        <div class="update-banner-actions">
          <button type="button" class="btn sm ghost" data-action="dismiss-update">${tx('Later')}</button>
          <button type="button" class="btn sm primary" data-action="review-update">${tx('Update')}</button>
        </div>
      </div>`
  }
  banner.querySelector<HTMLButtonElement>('[data-action="review-update"]')!.disabled = updateBusy() || state.updateChecking
}

function drawInstallProgress(banner: HTMLElement): void {
  const p = state.updateProgress
  const msg = p?.message ? backendText(p.message) : t('Preparing update…')
  const hasTotal = p?.total != null && p.total > 0
  const pct = hasTotal ? Math.min(100, Math.round((p!.bytes / p!.total!) * 100)) : null
  const detail =
    p?.stage === 'downloading' && hasTotal
      ? `${t('{0} / {1}', formatBytes(p.bytes), formatBytes(p.total!))} (${pct}%)`
      : p?.stage === 'downloading' && p.bytes > 0
        ? formatBytes(p.bytes)
        : ''
  banner.innerHTML = `
    <div class="update-banner-head">
      <div class="update-banner-copy">
        <strong>${esc(msg)}</strong>
        ${detail ? `<small>${esc(detail)}</small>` : ''}
      </div>
    </div>
    <div class="update-banner-track${pct == null ? ' indeterminate' : ''}">
      <div class="update-banner-fill" style="width:${pct ?? 35}%"></div>
    </div>`
}

function showCheckResult(text: string, error = false, pending = false): void {
  const result = el('update-result')
  if (!result) return
  result.hidden = false
  result.classList.toggle('error', error)
  result.textContent = text
  if (!pending && !el('update-menu')?.matches(':popover-open')) setNotice(text, error)
}

async function checkForUpdates(manual: boolean): Promise<void> {
  if (state.boot?.platform?.updateMode === 'manual') return
  if (state.updateChecking || state.updateInstalling || (!manual && state.updateInfo)) return
  state.updateChecking = true
  if (manual) showCheckResult(t('Checking…'), false, true)
  drawUpdateUi()
  try {
    const info = await invoke<UpdateInfo>('check_update')
    state.updateInfo = info
    if (!state.dismissedVersion) {
      try { state.dismissedVersion = localStorage.getItem(laterKey) ?? '' } catch { /* session only */ }
    }
    if (manual) showCheckResult(info.updateAvailable
      ? t('VI {0} is available', info.latestVersion)
      : t("You're up to date"))
  } catch (error) {
    if (manual) showCheckResult(backendText(String(error)), true)
  } finally {
    state.updateChecking = false
    drawUpdateUi()
  }
}

function guardRepeat(event: KeyboardEvent): void {
  if (event.repeat && (event.key === 'Enter' || event.key === ' ')) event.preventDefault()
}

function showUpdate(): void {
  if (state.boot?.platform?.updateMode === 'manual') return
  const info = state.updateInfo
  if (!info?.updateAvailable || state.updateChecking || updateBusy() || document.querySelector('dialog.version-picker')) return
  const dialog = document.createElement('dialog')
  dialog.className = 'version-picker'
  dialog.setAttribute('aria-labelledby', 'version-title')
  const size = info.assetSize ? ` · ${formatBytes(info.assetSize)}` : ''
  dialog.innerHTML = `
    <h2 id="version-title">${tx('VI {0} is available', info.latestVersion)}${esc(size)}</h2>
    <p>${tx('Installed v{0}', info.currentVersion)}</p>
    <p>${tx('VI will verify the download against the SHA-256 checksum from {0}.', info.source ?? 'GitHub')}</p>
    <div class="release-notes" tabindex="0" dir="auto">${esc(info.notes.trim() || info.releaseName)}</div>
    <p>${tx('Your settings, saves and shader cache are kept.')}</p>
    <div class="version-actions">
      <button class="btn" type="button" autofocus>${tx('Cancel')}</button>
      <button class="btn primary" type="button">${tx('Update & Restart')}</button>
    </div>`
  const [cancel, next] = dialog.querySelectorAll('button')
  dialog.onkeydown = guardRepeat
  dialog.onclose = () => dialog.remove()
  cancel.onclick = () => dialog.close()
  next.onclick = event => {
    if (!dialog.open || event.detail > 1 || info.latestVersion !== state.updateInfo?.latestVersion) return
    dialog.close()
    void installUpdate()
  }
  document.querySelector('#app')!.append(dialog)
  dialog.showModal()
}

// Lock the editable regions, keeping the progress banner and window buttons
// available. A picker opened before the lock may return even after a failed
// update. Its result belongs to the previous revision and must be discarded.
function setUpdateEditingLocked(locked: boolean): void {
  state.updateInstalling = locked
  if (locked) {
    state.updateRevision++
    state.cacheEdit = undefined
    const cache = el<HTMLInputElement>('path-cacheDir')
    if (cache) cache.value = cache.title = state.config.paths.cacheDir
    state.capturingBind = null
  }
  for (const region of document.querySelectorAll<HTMLElement>('.rail, .page-head, #pane, .actionbar, #palette-drawer')) {
    region.inert = locked
  }
}

function updateLocksClose(): boolean {
  return state.updateInstalling && (state.updateProgress?.stage === 'installing' || state.updateProgress?.stage === 'restarting')
}

// Fetch only on request. Keep the selected tag local to this dialog, separate
// from the latest-version banner and any in-flight startup update check.
async function showPreviousVersions(): Promise<void> {
  if (state.boot?.platform?.updateMode === 'manual') return
  if (updateBusy() || document.querySelector('dialog.version-picker')) return
  const dialog = document.createElement('dialog')
  dialog.className = 'version-picker'
  dialog.setAttribute('aria-labelledby', 'version-title')
  dialog.innerHTML = `
    <h2 id="version-title">${tx('Previous versions')}</h2>
    <p role="status">${tx('Loading versions…')}</p>
    <div class="select-wrap" hidden>
      <select class="select-native" aria-label="${tx('Choose a version')}"></select>
      <span class="select-chevron">${icons.chevron}</span>
    </div>
    <div class="version-actions">
      <button class="btn" type="button" autofocus>${tx('Cancel')}</button>
      <button class="btn primary" type="button" hidden disabled>${tx('Roll back')}</button>
    </div>`
  const title = dialog.querySelector('h2')!
  const status = dialog.querySelector('p')!
  const picker = dialog.querySelector('select')!
  const [cancel, next] = dialog.querySelectorAll('button')
  dialog.onkeydown = guardRepeat
  cancel.onclick = () => dialog.close()
  dialog.onclose = () => {
    closeDropdown(dialog)
    dialog.remove()
  }
  document.querySelector('#app')!.append(dialog)
  dialog.showModal()
  try {
    const versions = await invoke<UpdateInfo[]>('previous_releases')
    if (!dialog.open) return
    if (!versions.length) {
      status.textContent = t('No older versions available.')
      return
    }
    status.textContent = t('Choose a version')
    picker.add(new Option(t('Choose a version'), '', true, true))
    for (const { latestVersion, assetSize } of versions) {
      const size = assetSize ? ' · ' + formatBytes(assetSize) : ''
      const option = new Option('v' + latestVersion + size, latestVersion)
      option.dir = 'ltr'
      picker.add(option)
    }
    picker.parentElement!.hidden = next.hidden = false
    picker.onchange = () => { next.disabled = !picker.value }
    syncDropdowns(picker)
    dropdownTarget(picker)?.focus()
    next.onclick = () => {
      const version = picker.value
      if (!versions.some(v => v.latestVersion === version)) return
      title.textContent = t('Install VI v{0}?', version)
      status.textContent = t('This replaces VI and its launcher. Your game and saves stay in place. Older versions may ignore newer settings.')
      closeDropdown(dialog)
      picker.parentElement!.hidden = true
      next.textContent = t('Install and restart')
      cancel.focus()
      next.onclick = event => {
        // A double-click on Roll back must not approve the replacement.
        if (!dialog.open || event.detail > 1) return
        dialog.close()
        void installUpdate('v' + version)
      }
    }
  } catch {
    status.textContent = t('Could not load previous versions. Check your connection and try again.')
  }
}

async function installUpdate(version?: string): Promise<void> {
  if (state.boot?.platform?.updateMode === 'manual') return
  if (state.updateInstalling) return
  if (state.editingProfile || state.modsBusy || state.setupBusy) {
    setNotice(t('Wait for the current task to finish before updating.'), true)
    return
  }
  if (isBusyProcess()) {
    setNotice(t('Stop VI before installing an update.'), true)
    return
  }
  if (state.runtimeBusy) {
    setNotice(t('Wait for runtime installation to finish before updating.'), true)
    return
  }
  setUpdateEditingLocked(true)
  state.updateProgress = { stage: 'checking', message: 'Starting update…', bytes: 0, total: null }
  views.updateChrome()
  try {
    if (state.runtimeAuto?.active) await state.runtimeAuto.stop()
    await flushPendingWrites()
    await invoke<UpdateInfo>('install_update', { larpExe: state.config.paths.larpExe, version: version ?? null })
  } catch (error) {
    setUpdateEditingLocked(false)
    state.updateProgress = undefined
    setNotice(error, true)
    views.updateChrome()
    state.runtimeAuto?.settled()
  }
}

function updateBlocked(): boolean {
  if (state.modsBusy || state.setupBusy) {
    setNotice(t('Wait for the current task to finish before updating.'), true)
  } else if (isBusyProcess()) {
    setNotice(t('Stop VI before installing an update.'), true)
  } else if (state.runtimeBusy) {
    setNotice(t('Wait for runtime installation to finish before updating.'), true)
  } else {
    return false
  }
  return true
}

// Install a VI Launcher ZIP the user picked. The backend validates the whole
// package first; nothing changes until the user confirms here.
async function updateFromZip(): Promise<void> {
  if (!state.boot?.platform?.zipUpdate || state.updateInstalling || document.querySelector('dialog.version-picker')) return
  if (updateBlocked()) return
  const picked = await open({
    title: t('Choose a VI Launcher ZIP'),
    multiple: false,
    filters: [{ name: 'ZIP', extensions: ['zip'] }],
  })
  const zip = Array.isArray(picked) ? picked[0] : picked
  if (!zip || state.updateInstalling) return
  let lmb: LmbPackage | null
  try {
    lmb = await invoke<LmbPackage | null>('inspect_lmb_zip', { config: state.config, zip })
  } catch (error) {
    setNotice(error, true)
    return
  }
  if (lmb) reviewLmbZip(zip, lmb)
  else await reviewZip(zip)
}

// VI LMB installs beside VI without a restart. Its settings, saves and shader cache stay.
function reviewLmbZip(zip: string, lmb: LmbPackage): void {
  choose(
    tx('Install VI LMB v{0}?', lmb.version),
    `<p><bdi dir="ltr">${esc(lmb.dir)}</bdi></p>
    <p>${lmb.installed === lmb.tree ? tx('This VI LMB build is already installed. Installing it again repairs its files.') : tx('Its files are checked against the hashes inside the package first. Your LMB settings, saves and shader cache stay.')}</p>`,
    tx('Install'),
    () => void installLmbZip(zip),
  )
}

async function installLmbZip(zip: string): Promise<void> {
  if (state.updateInstalling || updateBlocked()) return
  setUpdateEditingLocked(true)
  state.updateProgress = { stage: 'installing', message: 'Installing VI LMB…', bytes: 0, total: null }
  views.updateChrome()
  try {
    const done = await invoke<LmbPackage>('install_lmb_zip', { config: state.config, zip })
    lmbInstalled(done)
  } catch (error) {
    setNotice(error, true)
  } finally {
    setUpdateEditingLocked(false)
    state.updateProgress = undefined
    views.updateChrome()
  }
}

function lmbInstalled(done: LmbPackage): void {
  setNotice(t('VI LMB v{0} is installed.', done.version))
  void refreshLmbView()
}

function changeNote(info: ZipUpdate): string {
  if (!info.runtimeChanged && !info.launcherChanged) return tx('This is the build you already have. Installing it again repairs the program files.')
  if (!info.runtimeChanged) return tx('Only the launcher changes. VI.exe stays the same, so your shader cache stays warm.')
  return tx('This build updates VI.exe, so the first start takes longer while shaders are checked again.')
}

function choose(title: string, body: string, confirm: string, onConfirm: () => void): void {
  const dialog = document.createElement('dialog')
  dialog.className = 'version-picker'
  dialog.setAttribute('aria-labelledby', 'version-title')
  dialog.innerHTML = `
    <h2 id="version-title">${title}</h2>
    ${body}
    <div class="version-actions">
      <button class="btn" type="button" autofocus>${tx('Cancel')}</button>
      <button class="btn primary" type="button">${confirm}</button>
    </div>`
  const [cancel, next] = dialog.querySelectorAll('button')
  dialog.onkeydown = guardRepeat
  dialog.onclose = () => dialog.remove()
  cancel.onclick = () => dialog.close()
  next.onclick = event => {
    if (!dialog.open || event.detail > 1) return
    dialog.close()
    onConfirm()
  }
  document.querySelector('#app')!.append(dialog)
  dialog.showModal()
}

// Change notes are plain text from the backend: "- " lines are list items.
function notesHtml(notes: string | null): string {
  if (!notes) return `<p class="version-notes-empty">${tx('No change notes for this build.')}</p>`
  let html = ''
  let list = false
  for (const line of notes.split('\n')) {
    const item = line.startsWith('- ') ? line.slice(2) : null
    if (item !== null && !list) { html += '<ul>'; list = true }
    if (item === null && list) { html += '</ul>'; list = false }
    if (item !== null) html += `<li>${esc(item)}</li>`
    else if (line.trim()) html += `<h3>${esc(line)}</h3>`
  }
  return html + (list ? '</ul>' : '')
}

function versionDate(value: number | string | null): string {
  if (value === null) return ''
  const date = new Date(typeof value === 'number' ? value * 1000 : value)
  return Number.isNaN(date.getTime()) ? '' : date.toLocaleDateString()
}

function versionRow(index: number, title: string, detail: string, current: boolean): string {
  return `<li class="version-row${current ? ' current' : ''}" data-version-index="${index}" tabindex="0">
      <span class="version-name"><bdi dir="ltr">${esc(title)}</bdi>${current ? ` <span class="runtime-tag">${tx('Current')}</span>` : ''}</span>
      <span class="version-detail"><bdi dir="ltr">${esc(detail)}</bdi></span>
      <button type="button" class="btn sm">${tx('Install')}</button>
    </li>`
}

// Roll back to a build saved on this PC, or pick any build on GitHub. Each
// build's changes show beside the list when it is pointed at or focused.
async function chooseVersion(): Promise<void> {
  if (!state.boot?.platform?.zipUpdate || state.updateInstalling || document.querySelector('dialog.version-picker')) return
  if (updateBlocked()) return
  const dialog = document.createElement('dialog')
  dialog.className = 'version-picker version-browser'
  dialog.setAttribute('aria-labelledby', 'version-title')
  dialog.innerHTML = `
    <h2 id="version-title">${tx('Other versions')}</h2>
    <div class="version-columns">
      <div class="version-lists">
        <h3>${tx('Saved on this PC')}</h3>
        <ul class="version-list" id="version-saved"><li class="version-empty">${tx('Loading versions…')}</li></ul>
        <h3>${tx('On GitHub')}</h3>
        <ul class="version-list" id="version-github"></ul>
        <button type="button" class="btn sm" id="version-load-github">${icons.download}${tx('Load builds from GitHub')}</button>
      </div>
      <div class="version-notes" id="version-notes" aria-live="polite"><p>${tx('Point at a version to see what it changed.')}</p></div>
    </div>
    <div class="version-actions">
      <button class="btn" type="button" autofocus>${tx('Close')}</button>
    </div>`
  const notesPane = dialog.querySelector<HTMLElement>('#version-notes')!
  const savedList = dialog.querySelector<HTMLElement>('#version-saved')!
  const githubList = dialog.querySelector<HTMLElement>('#version-github')!
  const loadGithub = dialog.querySelector<HTMLButtonElement>('#version-load-github')!
  const close = dialog.querySelector<HTMLButtonElement>('.version-actions .btn')!
  dialog.onkeydown = guardRepeat
  dialog.onclose = () => dialog.remove()
  close.onclick = () => dialog.close()
  document.querySelector('#app')!.append(dialog)
  dialog.showModal()

  const wire = (list: HTMLElement, notes: (index: number) => string | null, install: (index: number) => void) => {
    for (const row of list.querySelectorAll<HTMLElement>('.version-row')) {
      const index = Number(row.dataset.versionIndex)
      const show = () => {
        list.closest('.version-lists')!.querySelectorAll('.version-row.active').forEach(r => r.classList.remove('active'))
        row.classList.add('active')
        notesPane.innerHTML = notesHtml(notes(index))
        notesPane.scrollTop = 0
      }
      row.onmouseenter = show
      row.onfocus = show
      row.querySelector<HTMLButtonElement>('button')!.onclick = event => {
        if (!dialog.open || event.detail > 1) return
        dialog.close()
        install(index)
      }
    }
  }

  try {
    const saved = await invoke<SavedVersion[]>('saved_versions', { larpExe: state.config.paths.larpExe })
    if (!dialog.open) return
    savedList.innerHTML = saved.length
      ? saved.map((v, i) => versionRow(i, 'v' + v.version, [v.build, versionDate(v.saved), formatBytes(v.size)].filter(Boolean).join(' · '), v.installed)).join('')
      : `<li class="version-empty">${tx('No saved builds yet. The installed build is saved before each update, so you can roll back offline.')}</li>`
    wire(savedList, i => saved[i]?.notes ?? null, i => { if (saved[i]) void reviewZip(saved[i].zip) })
  } catch (error) {
    savedList.innerHTML = `<li class="version-empty">${esc(backendText(String(error)))}</li>`
  }

  loadGithub.onclick = async () => {
    if (!dialog.open || loadGithub.disabled) return
    loadGithub.disabled = true
    githubList.innerHTML = `<li class="version-empty">${tx('Loading versions…')}</li>`
    try {
      const builds = await invoke<GithubUpdate[]>('github_versions')
      if (!dialog.open) return
      loadGithub.hidden = true
      githubList.innerHTML = builds.length
        ? builds.map((b, i) => versionRow(i, b.title, formatBytes(b.size), !b.available)).join('')
        : `<li class="version-empty">${tx('No older versions available.')}</li>`
      wire(githubList, i => builds[i]?.notes ?? null, i => { if (builds[i]) void downloadGithub(builds[i].tag) })
    } catch (error) {
      githubList.innerHTML = `<li class="version-empty">${esc(backendText(String(error)))}</li>`
      loadGithub.disabled = false
    }
  }
}

// Validates a ZIP in the backend, then asks before anything changes.
async function reviewZip(zip: string): Promise<void> {
  let info: ZipUpdate
  try {
    info = await invoke<ZipUpdate>('inspect_update_zip', { larpExe: state.config.paths.larpExe, zip })
  } catch (error) {
    setNotice(error, true)
    return
  }
  choose(
    tx('Install VI Launcher v{0}?', info.version ?? info.build),
    `<p><bdi dir="ltr">${esc(info.build)}</bdi><br>${tx('Installed v{0}', info.currentVersion)}${info.installedBuild ? ` · <bdi dir="ltr">${esc(info.installedBuild)}</bdi>` : ''}</p>
    <p>${changeNote(info)}</p>
    <p>${info.checksum === 'verified' ? tx('Checked against SHA256SUMS.txt.') : tx('No SHA256SUMS.txt beside this ZIP, so only its contents were validated.')}</p>
    <p>${tx('Your settings, saves, shader cache, runtimes and mods stay. If anything fails, the current version is put back.')}</p>
    ${info.notes ? `<h3>${tx('What changes')}</h3><div class="version-notes">${notesHtml(info.notes)}</div>` : ''}`,
    tx('Update & Restart'),
    () => void installZip(zip),
  )
}

// Asks GitHub for the latest published build. Nothing goes online unless the user presses Check.
async function updateFromGithub(): Promise<void> {
  if (!state.boot?.platform?.zipUpdate || state.updateInstalling || state.updateChecking ||
    document.querySelector('dialog.version-picker')) return
  if (updateBlocked()) return
  state.updateChecking = true
  drawUpdateUi()
  let found: GithubUpdate
  try {
    found = await invoke<GithubUpdate>('check_github_update', { config: state.config })
  } catch (error) {
    setNotice(error, true)
    return
  } finally {
    state.updateChecking = false
    drawUpdateUi()
  }
  const lmb = found.lmb
  if (!found.available && !lmb) {
    setNotice(t('You have the latest build ({0}).', found.title))
    return
  }
  const date = found.published ? new Date(found.published).toLocaleDateString() : ''
  const size = (found.available ? found.size : 0) + (lmb?.size ?? 0)
  const parts = [
    found.available ? tx('VI Launcher: a newer build.') : '',
    lmb ? (lmb.installed ? tx('VI LMB: a newer build, installed right away without a restart.') : tx('VI LMB: not installed yet. It is installed next to VI, right away.')) : '',
  ].filter(Boolean)
  choose(
    found.available ? tx('Download {0}?', found.title) : tx('Update VI LMB?'),
    `<p>${tx('A newer build is on GitHub.')} ${date ? esc(date) + ' · ' : ''}${esc(formatBytes(size))}</p>
    <ul>${parts.map(part => `<li>${part}</li>`).join('')}</ul>
    <p>${tx('It is checked against SHA256SUMS.txt from the same release before anything is installed.')}</p>`,
    tx('Download'),
    () => void downloadGithub(),
  )
}

async function downloadGithub(tag?: string): Promise<void> {
  if (state.updateInstalling || updateBlocked()) return
  setUpdateEditingLocked(true)
  state.updateProgress = { stage: 'downloading', message: 'Downloading update…', bytes: 0, total: null }
  views.updateChrome()
  let zip: string | null
  let lmb: LmbPackage | null = null
  try {
    if (tag) {
      zip = await invoke<string>('download_github_version', { tag })
    } else {
      const got = await invoke<{ zip: string | null; lmb: LmbPackage | null }>('download_github_update', { config: state.config })
      zip = got.zip
      lmb = got.lmb
    }
  } catch (error) {
    setNotice(error, true)
    return
  } finally {
    setUpdateEditingLocked(false)
    state.updateProgress = undefined
    views.updateChrome()
  }
  if (lmb) lmbInstalled(lmb)
  if (zip) await reviewZip(zip)
}

async function installZip(zip: string): Promise<void> {
  if (state.updateInstalling || updateBlocked()) return
  setUpdateEditingLocked(true)
  state.updateProgress = { stage: 'installing', message: 'Installing update…', bytes: 0, total: null }
  views.updateChrome()
  try {
    await flushPendingWrites()
    await invoke<ZipUpdate>('install_update_zip', { larpExe: state.config.paths.larpExe, zip })
  } catch (error) {
    setUpdateEditingLocked(false)
    state.updateProgress = undefined
    setNotice(error, true)
    views.updateChrome()
  }
}

export { checkForUpdates, chooseVersion, updateFromGithub, updateFromZip, dismissUpdate, drawUpdateUi, guardRepeat, showPreviousVersions, showUpdate, updateLocksClose, updateMenu }
