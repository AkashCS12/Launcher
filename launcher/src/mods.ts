import { icons } from './controls'
import { t } from './i18n'
import { esc, renderSwitch } from './ui'

type ModFile = { name: string; enabled: boolean; conflict: boolean }
type NativeMod = ModFile & { path: string; folder: string; shadowed: boolean; viaViceHook: boolean }
type Vise = {
  enabled: boolean; canToggle: boolean; pluginsDir: string; scriptsDir: string
  watch: boolean; plugins: ModFile[]; scripts: ModFile[]
}
export interface ModList {
  folders: { path: string; exists: boolean; default: boolean; fromEnv: boolean }[]
  mods: NativeMod[]
  noMods: boolean
  warnings: string[]
  vise: Vise | null
}

export interface LibraryMod {
  id: string; name: string; version: string; author: string; license: string; summary: string
  zip: string; size: number; source: 'github' | 'web' | 'zip'; page: string | null; installer: boolean
  installed: string | null; relayout: boolean; found: string | null; missing: string[]
}

export interface VanillaStatus { found: string[]; backup: string | null }

function megabytes(bytes: number): string {
  return bytes >= 1 << 20 ? `${(bytes / (1 << 20)).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`
}

/** One-click mods VI checked, above the folder lists. */
function renderVanilla(vanilla: VanillaStatus | null | undefined, busy: boolean): string {
  if (!vanilla) return ''
  const count = vanilla.found.length
  const text = count
    ? t('{0} mod files and folders are installed beside VI.exe. Remove all mods moves every one of them into a backup folder, so the game runs vanilla. Nothing is deleted.', count)
    : t('No mods are installed. The game runs vanilla.')
  const kept = vanilla.backup ? `<p>${esc(t('Mods removed earlier are kept in VI-mod-backups: {0}', vanilla.backup))}</p>` : ''
  return `<div class="mod-folder library-vanilla">
      <div><strong>${esc(t('Vanilla game'))}</strong><p>${esc(text)}</p>${kept}</div>
      <div class="mod-buttons">
        ${vanilla.backup ? `<button type="button" class="btn ghost" data-action="vanilla-restore" ${busy ? 'disabled' : ''}>${esc(t('Put mods back'))}</button>` : ''}
        ${count ? `<button type="button" class="btn danger" data-action="vanilla-strip" ${busy ? 'disabled' : ''}>${esc(t('Remove all mods'))}</button>` : ''}
      </div>
    </div>`
}

export function renderLibrary(mods: LibraryMod[] | undefined, firewall: boolean | null | undefined, busy: boolean, vanilla?: VanillaStatus | null): string {
  if (!mods) return renderVanilla(vanilla, busy)
  const rows = mods.map(mod => {
    const current = mod.installed === mod.version
    const where = mod.source === 'github'
      ? t('From GitHub')
      : mod.source === 'web' ? t('From its author\'s GitHub')
      : mod.found ? t('ZIP found in Downloads') : t('Needs the ZIP from its author: {0}', mod.zip)
    const status = mod.installed
      ? (mod.installer ? t('Installer opened') : current ? t('Installed') : t('Installed: {0}', mod.installed))
      : ''
    const clean = mod.missing.includes('Remove all mods first')
    const wanted = mod.missing.filter(m => m !== 'Remove all mods first')
    const needs = [clean ? t('Remove all mods first') : '', wanted.length ? t('Needs {0}', wanted.join(', ')) : ''].filter(Boolean).join(' · ')
    const blocked = clean || mod.missing.includes('VISE')
    const action = mod.installed && current && !mod.installer ? 'library-reinstall' : 'library-install'
    const label = mod.relayout ? t('Move to VISE') : mod.installed && !current ? t('Update') : mod.installed && !mod.installer ? t('Reinstall') : t('Install')
    return `<div class="library-row" data-library-id="${esc(mod.id)}">
      <div class="library-info">
        <strong><bdi>${esc(mod.name)}</bdi> <span class="library-version"><bdi dir="ltr">${esc(mod.version)}</bdi></span></strong>
        <p>${esc(t(mod.summary))}</p>
        <small><bdi>${esc(mod.author)}</bdi> · <bdi>${esc(t(mod.license))}</bdi> · ${esc(megabytes(mod.size))} · ${esc(where)}${status ? ` · <b>${esc(status)}</b>` : ''}${needs ? ` · <span class="library-needs">${esc(needs)}</span>` : ''}</small>
      </div>
      <div class="mod-buttons">
        ${mod.installed ? `<button type="button" class="btn ghost" data-action="library-remove" data-library="${esc(mod.id)}" ${busy ? 'disabled' : ''}>${esc(t('Remove'))}</button>` : ''}
        ${mod.source === 'zip' ? `<button type="button" class="btn ghost" data-action="library-pick" data-library="${esc(mod.id)}" ${busy ? 'disabled' : ''}>${esc(t('Choose ZIP'))}</button>` : ''}
        <button type="button" class="btn" data-action="${action}" data-library="${esc(mod.id)}" ${busy || (mod.source === 'zip' && !mod.found) || blocked ? 'disabled' : ''}>${esc(label)}</button>
      </div>
    </div>`
  }).join('')
  const wall = firewall == null ? '' : `<div class="mod-folder library-firewall">
      <div><strong>${esc(t('Keep the game offline'))}</strong>
        <p>${esc(firewall
          ? t('Windows Firewall blocks VI.exe, so no mod inside the game can go online.')
          : t('Some mods check for updates online. A Windows Firewall rule can block VI.exe and every mod inside it. Windows asks for permission once.'))}</p></div>
      <button type="button" class="btn${firewall ? ' ghost' : ''}" data-action="${firewall ? 'firewall-off' : 'firewall-on'}" ${busy ? 'disabled' : ''}>${esc(firewall ? t('Allow online') : t('Block online'))}</button>
    </div>`
  return `<section class="mod-group library">
    <div class="library-head"><h2>${esc(t('Mod library'))}</h2>
      <button type="button" class="btn ghost" data-action="library-refresh" ${busy ? 'disabled' : ''}>${esc(t('Check for new mods'))}</button></div>
    <p class="mod-note">${esc(t('Checked by VI and pinned to one release each. Install puts the files beside VI.exe and backs up anything it replaces; Remove puts it back.'))}</p>
    ${renderVanilla(vanilla, busy)}
    ${rows}
    ${wall}
  </section>`
}

// Each row is bound to the exact file shown. A rescan or reordering never
// retargets a click to another file at the same position.
export type ModChange =
  | { kind: 'native' | 'vise' }
  | { kind: 'file'; path: string }
  | { kind: 'plugin' | 'script'; name: string }

export function renderMods(list: ModList | undefined, extra: string, nativeOff: boolean, busy: boolean, library = '') {
  const refresh = `<button type="button" class="btn" id="mods-refresh" data-action="mods-refresh">${icons.refresh}${esc(t('Refresh'))}</button>`
  if (!list) return refresh
  const openButton = (kind: string, label: string, style = '') =>
    `<button type="button" class="btn ${style}" data-action="mods-open" data-folder="${kind}" id="mods-open-${kind}">${icons.folder}${esc(label)}</button>`
  function folder(kind: string, path: string, title: string) {
    return `<div class="mod-folder">
      <div><strong>${esc(title)}</strong><bdi class="mod-path" dir="ltr">${esc(path)}</bdi></div>
      ${openButton(kind, t('Open folder'), 'ghost')}
    </div>`
  }
  function row(label: string, change: ModChange, checked: boolean, note = '', locked = false) {
    const key = encodeURIComponent(JSON.stringify(change))
    const path = change.kind === 'file' ? change.path : ''
    return `<label class="mod-row"${path ? ` title="${esc(path)}"` : ''}><span><bdi>${esc(label)}</bdi>${note ? `<small>${esc(note)}</small>` : ''}</span>
      ${renderSwitch('mod', key, label, checked, busy || locked)}</label>`
  }
  const disabled = nativeOff || list.noMods
  const paused = t('Inactive')
  const conflict = t('File conflict')
  const native = list.folders.map(dir => {
    const kind = dir.default ? 'default' : 'extra'
    const title = dir.fromEnv ? 'LARP_MODS_DIR' : dir.default ? t('Mods folder') : t('Extra mods folder')
    const files = list.mods.filter(file => file.folder === dir.path)
    // The side panel opens the default folder, so its files need no heading.
    return (dir.default ? '' : folder(kind, dir.path, title)) + files.map(file => {
      const note = file.conflict ? conflict : file.shadowed ? t('Duplicate name') : disabled ? paused : file.viaViceHook ? 'ViceHook' : ''
      return row(file.name, { kind: 'file', path: file.path }, file.enabled, note, file.conflict)
    }).join('')
  }).join('')
  const vise = list.vise
  function group(kind: 'plugin' | 'script', path: string, files: ModFile[]) {
    const title = kind === 'plugin' ? t('Plugins') : t('Scripts')
    const inactive = !vise?.enabled || (kind === 'script' &&
      !vise.plugins.some(file => file.enabled && file.name.toLowerCase() === 'vise-luau.asi'))
    return folder(kind + 's', path, title) + files.map(file =>
      row(file.name, { kind, name: file.name }, file.enabled, file.conflict ? conflict : inactive ? paused : '', file.conflict),
    ).join('')
  }
  const visePanel = vise ? `
    <section class="mod-group">
      ${row('VISE', { kind: 'vise' }, vise.enabled, vise.canToggle ? '' : t('Check the VISE installation.'), !vise.canToggle)}
      ${group('plugin', vise.pluginsDir, vise.plugins)}
      ${group('script', vise.scriptsDir, vise.scripts)}
      ${vise.scripts.length ? `<p class="mod-note">${esc(t('Scripts require vise-luau.asi.'))} ${vise.watch ? '' : esc(t('Live reload is off.'))}</p>` : ''}
    </section>` : ''
  const on = list.mods.filter(file => file.enabled && !file.conflict && !file.shadowed).length
  return `<div class="mods-page">
    <div class="page-head">
      <div><h1>${esc(!list.mods.length ? t('No native mods found.') : disabled ? t('Mods are off') : t('{0} of {1} mods are on', on, list.mods.length))}</h1>
        <p>${esc(t('Changes apply the next time you play.'))}</p></div>
      ${row(t('Native mods'), { kind: 'native' }, !disabled, list.noMods ? 'LARP_NO_MODS=1' : '', list.noMods)}
    </div>
    <div class="page-cols"><div class="page-main mod-list">
    ${busy ? `<p class="callout" role="status">${esc(t('Stop the current operation before changing mods.'))}</p>` : ''}
    ${library}
    ${list.warnings.length ? `<details class="mod-warning"><summary>${esc(t('Check your mod folders.'))}</summary>
      ${list.warnings.map(warning => `<bdi class="mod-path">${esc(warning)}</bdi>`).join('')}</details>` : ''}
    <section class="mod-group${disabled ? ' is-off' : ''}">
      ${list.folders.length ? native : `<p class="mod-note">${esc(t('Check the game folder and VI core in Settings → Launcher → Folders.'))}</p>`}
    </section>
    ${visePanel}
    <div class="mod-folder extra-folder">
      <div><strong>${esc(t('Extra mods folder'))}</strong>
        <p>${esc(t('Optional. Mods here load first.'))}</p>
        ${extra && !list.folders.some(f => f.path === extra) ? `<bdi class="mod-path" dir="ltr">${esc(extra)}</bdi>` : ''}
      </div>
      <div class="mod-buttons">
        ${extra ? `<button type="button" id="mods-clear" class="btn ghost" data-action="mods-clear" ${busy ? 'disabled' : ''}>${esc(t('Clear'))}</button>` : ''}
        <button type="button" id="mods-browse" class="btn" data-action="mods-browse" ${busy ? 'disabled' : ''}>${esc(t('Browse'))}</button>
      </div>
    </div>
    <div class="mod-folder"><p>${esc(t('Check Logs for mods that failed to load.'))}</p>
      <button type="button" class="btn" data-tab="Logs">${esc(t('Logs'))}</button></div>
    </div>
    <aside class="side-card">
      <h2>${esc(t('Add a mod'))}</h2>
      <p>${esc(t('Only add mods you trust. Copy .dll or .asi files directly into the mods folder.'))}</p>
      ${list.folders.some(dir => dir.default) ? openButton('default', t('Open mods folder')) : ''}
      ${refresh}
    </aside></div>
  </div>`
}
