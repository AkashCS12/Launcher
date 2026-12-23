import { setNotice } from '../feedback'
import { renderLibrary, renderMods, type LibraryMod, type ModChange, type ModList, type VanillaStatus } from '../mods'
import { saveConfig } from '../persistence'
import { el, isBusyProcess } from '../render'
import { t } from '../i18n'
import { confirmAction } from '../confirm'
import { esc } from '../ui'
import { state } from '../state'
import { type Page, views } from '../views'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'

function modsLocked(): boolean {
  return state.modsBusy || isBusyProcess() || state.stopping || state.runtimeBusy || state.updateInstalling
}

let library: LibraryMod[] | undefined
let firewall: boolean | null | undefined
let vanilla: VanillaStatus | null | undefined

async function refreshLibrary(): Promise<void> {
  try {
    library = await invoke<LibraryMod[]>('mod_library', { config: state.config })
  } catch {
    library = undefined
  }
  try {
    vanilla = await invoke<VanillaStatus>('vanilla_status', { config: state.config })
  } catch {
    vanilla = null
  }
  try {
    firewall = await invoke<boolean>('game_firewall', { config: state.config })
  } catch {
    firewall = null
  }
  if (state.tab === 'Mods') views.renderPane()
}

async function libraryAction(name: string, id: string): Promise<void> {
  const mod = library?.find(m => m.id === id)
  if (!mod) return
  if (name === 'library-remove') {
    const body = `<p>${esc(mod.installer
      ? t('VI opens the mod\'s own uninstaller, which puts back the game files it changed.')
      : t('VI removes the files it installed and puts back the files they had replaced.'))}</p>`
    if (!await confirmAction(t('Remove {0}?', mod.name), body, t('Remove'))) return
    await changeMods(async () => setNotice(await invoke<string>('remove_library_mod', { config: state.config, id })))
  } else {
    let zip: string | null = null
    if (name === 'library-pick') {
      const picked = await open({ multiple: false, filters: [{ name: 'ZIP', extensions: ['zip'] }] })
      if (typeof picked !== 'string') return
      zip = picked
    } else if (mod.source === 'zip') {
      zip = mod.found
    }
    setNotice(mod.source !== 'zip' && !zip ? t('Downloading {0} from GitHub…', mod.name) : t('Installing {0}…', mod.name))
    await changeMods(async () => setNotice(await invoke<string>('install_library_mod', { config: state.config, id, zip })))
  }
  await refreshLibrary()
}

type Outcome = { message: string; modsDir: string | null }

async function vanillaAction(strip: boolean): Promise<void> {
  const body = strip
    ? `<p>${esc(t('VI moves every mod into VI-mod-backups beside VI.exe: the mods folder, mod loaders, VISE and the clothes Leonida Outfitters added to the game folder. VI, its runtimes, shaders, settings and saves stay.'))}</p><p>${esc(t('Put mods back undoes it.'))}</p>`
    : `<p>${esc(t('VI moves the mods of the latest backup back to where they were. Files you added since then are kept.'))}</p>`
  if (!await confirmAction(strip ? t('Remove all mods?') : t('Put mods back?'), body, strip ? t('Remove all mods') : t('Put mods back'))) return
  setNotice(strip ? t('Removing all mods…') : t('Putting mods back…'))
  await changeMods(async () => {
    const outcome = await invoke<Outcome>(strip ? 'remove_all_mods' : 'restore_all_mods', { config: state.config })
    const extra = strip ? '' : outcome.modsDir ?? state.config.paths.modsDir
    if (extra !== state.config.paths.modsDir) {
      const old = state.config.paths.modsDir
      state.config.paths.modsDir = extra
      try { await saveConfig('Extra mods folder') } catch (error) { state.config.paths.modsDir = old; throw error }
    }
    setNotice(outcome.message)
  })
  await refreshLibrary()
}

async function refreshCatalog(): Promise<void> {
  setNotice(t('Checking GitHub for new mods…'))
  try {
    setNotice(await invoke<string>('refresh_mod_library'))
  } catch (error) {
    setNotice(error, true)
  }
  await refreshLibrary()
}

async function setFirewall(block: boolean): Promise<void> {
  try {
    firewall = await invoke<boolean>('set_game_firewall', { config: state.config, block })
    setNotice(firewall ? t('VI.exe is blocked from the internet.') : t('VI.exe may go online again.'))
  } catch (error) {
    setNotice(error, true)
  }
  if (state.tab === 'Mods') views.renderPane()
}

async function refreshMods(): Promise<void> {
  void refreshLibrary()
  const id = ++state.modsRequest
  const root = state.config.paths.larpExe
  const extra = state.config.paths.modsDir
  try {
    const next = await invoke<ModList>('list_mods', { config: state.config })
    if (id !== state.modsRequest || root !== state.config.paths.larpExe || extra !== state.config.paths.modsDir) return
    state.mods = next
    if (state.tab === 'Mods') views.renderPane()
  } catch (error) {
    if (id === state.modsRequest && state.tab === 'Mods') setNotice(error, true)
  }
}

async function changeMods(action: () => Promise<unknown>): Promise<void> {
  if (modsLocked()) { views.renderPane(); return }
  state.modsBusy = true
  ++state.modsRequest
  const focusId = document.activeElement?.id
  if (state.tab === 'Mods') views.renderPane()
  try {
    await action()
  } catch (error) {
    setNotice(error, true)
  } finally {
    state.modsBusy = false
    state.runtimeAuto?.settled()
    await refreshMods()
    if (state.tab === 'Mods' && focusId && document.activeElement === document.body) el(focusId)?.focus({ preventScroll: true })
  }
}

async function setMod(change: ModChange, enabled: boolean): Promise<void> {
  switch (change.kind) {
    case 'native': {
      const previous = state.config.launch.disableNativeMods
      state.config.launch.disableNativeMods = !enabled
      try { await saveConfig('Native mods') }
      catch (error) { state.config.launch.disableNativeMods = previous; throw error }
      break
    }
    case 'file':
      await invoke('toggle_mod', { config: state.config, path: change.path, enabled })
      break
    case 'vise':
      await invoke('toggle_vise', { config: state.config, enabled })
      break
    case 'plugin':
    case 'script':
      await invoke('toggle_vise_item', { config: state.config, kind: change.kind, name: change.name, enabled })
  }
}

async function chooseModFolder(clear: boolean): Promise<void> {
  const old = state.config.paths.modsDir
  const selected = clear ? '' : await open({ directory: true, multiple: false, defaultPath: old || undefined })
  if (typeof selected !== 'string') return
  state.config.paths.modsDir = selected ? await invoke<string>('check_mods_dir', { config: state.config, path: selected }) : ''
  try { await saveConfig('Extra mods folder') }
  catch (error) { state.config.paths.modsDir = old; throw error }
}

function renderModsPage(): string {
  return renderMods(state.mods, state.config.paths.modsDir, state.config.launch.disableNativeMods, modsLocked(),
    renderLibrary(library, firewall, modsLocked(), vanilla))
}

function wireModKeys(): void {
  for (const row of document.querySelectorAll<HTMLElement>('.mods-page .mod-row')) {
    row.onkeydown = event => {
      if (event.key === 'ArrowLeft' || event.key === 'ArrowRight' || event.key === 'Enter') {
        event.preventDefault()
        row.querySelector('input')?.click()
      } else if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
        event.preventDefault()
        const controls = [...document.querySelectorAll<HTMLInputElement>('.mods-page [data-mod]:enabled')]
        const index = controls.indexOf(event.target as HTMLInputElement)
        controls[(index + (event.key === 'ArrowUp' ? -1 : 1) + controls.length) % controls.length]?.focus()
      }
    }
  }
}

const modsPage: Page = {
  render: renderModsPage, restoreFocus: true, mounted: wireModKeys,
}

async function runModAction(name: string, triggerBtn?: HTMLButtonElement): Promise<void> {
  switch (name) {
    case 'mods-refresh':
      await refreshMods()
      break
    case 'mods-open':
      await invoke('open_mods_folder', { config: state.config, kind: triggerBtn?.dataset.folder })
      break
    case 'library-install':
    case 'library-reinstall':
    case 'library-pick':
    case 'library-remove':
      if (triggerBtn?.dataset.library) await libraryAction(name, triggerBtn.dataset.library)
      break
    case 'firewall-on':
    case 'firewall-off':
      await setFirewall(name === 'firewall-on')
      break
    case 'vanilla-strip':
    case 'vanilla-restore':
      await vanillaAction(name === 'vanilla-strip')
      break
    case 'library-refresh':
      await refreshCatalog()
      break
    case 'mods-clear':
    case 'mods-browse':
      await changeMods(() => chooseModFolder(name === 'mods-clear'))
      break
  }
}

export { changeMods, modsPage, refreshMods, runModAction, setMod }
