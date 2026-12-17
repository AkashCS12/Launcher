import { renderPins } from '../../runner-settings'
import {
  advancedEngineFields, advancedGroup, advancedGroups, advancedOverrideFields,
  extrasTabFields, gameTabLaunchFields, gameTabPathKeys, icons,
} from '../../controls'
import { LAUNCHER_LANGUAGES, t } from '../../i18n'
import {
  PALETTE_PRESETS, detectActivePreset, getPreset, hasCustomTokenOverrides, resolveEffectiveTokens,
} from '../../palette'
import { isNvidiaGpu, renderFieldByKey, renderPathSettingRow, tx } from '../../render'
import { renderUiScaleControl } from '../../scale'
import { state } from '../../state'
import { esc } from '../../ui'
import { renderKeybindsTab } from '../keybinds'
import { renderLauncherRows } from '../settings-launcher-rows'
import { communityRuntimes } from '../system'
import { renderDlssRuntimeCallouts, renderUpscalingPreset } from './presets'
import type { Section } from './sections'

function renderAppearanceSection(): string {
  const active = detectActivePreset(state.config.theme)
  const custom = hasCustomTokenOverrides(state.config.theme)
  const preset = getPreset(active)
  const resolved = resolveEffectiveTokens(state.config.theme)
  const chips = PALETTE_PRESETS.map(p => {
    const pressed = p.id === active && !custom
    return `<button type="button" class="theme-chip" data-preset="${p.id}" aria-pressed="${pressed}" title="${tx(p.tagline)}">
      <span class="theme-chip-dots" aria-hidden="true">
        <span style="background:${p.tokens.bg}"></span>
        <span style="background:${p.tokens.surface}"></span>
        <span style="background:${p.tokens.accent}"></span>
      </span>
      <span>${tx(p.name)}</span>
    </button>`
  }).join('')

  const currentLang = state.config.language
  const langSelectHtml = `
    <div class="select-wrap">
      <select id="launcher-language" class="select-native" data-launcher-language="1">
        ${LAUNCHER_LANGUAGES.map(([code, label]) => `<option value="${esc(code)}"${currentLang === code ? ' selected' : ''}>${esc(code === 'auto' ? t(label) : label)}</option>`).join('')}
      </select>
      <span class="select-chevron">${icons.chevron}</span>
    </div>`

  return `
    <div class="adv-section">
      <h3 class="adv-section-title">${esc(t('Appearance & Language'))}</h3>
      <div class="flat-rows">
        <div class="setting-row" data-row-key="language">
          <div class="setting-info">
            <div class="setting-label-row">
              <label class="setting-label" for="launcher-language">${esc(t('Launcher Language'))}</label>
            </div>
          </div>
          <div class="setting-control-cell wide">${langSelectHtml}</div>
        </div>
        <div class="setting-row" data-row-key="uiScale">
          <div class="setting-info">
            <div class="setting-label-row">
              <span class="setting-label">${esc(t('Interface size'))}</span>
            </div>
          </div>
          <div class="setting-control-cell">${renderUiScaleControl()}</div>
        </div>
        <div class="setting-row" data-row-key="theme">
          <div class="setting-info">
            <div class="setting-label-row">
              <span class="setting-label">${esc(t('Color Theme'))}</span>
            </div>
          </div>
          <div class="setting-control-cell">
            <div class="theme-presets-inline" role="group" aria-label="${tx('Color Theme')}">${chips}</div>
          </div>
        </div>
        <div class="setting-row" data-row-key="palette">
          <div class="setting-info">
            <div class="setting-label-row">
              <span class="setting-label">${esc(t('Palette Studio'))}</span>
            </div>
          </div>
          <div class="setting-control-cell">
            <button type="button" class="palette-trigger" id="palette-trigger"
              data-action="open-palette" aria-haspopup="dialog" aria-expanded="${state.paletteOpen}" aria-controls="palette-drawer">
              <span class="swatch-trio" id="palette-trigger-swatches" aria-hidden="true">
                ${[resolved.bg, resolved.surface, resolved.accent].map(c => `<span class="swatch-dot" style="background:${c}"></span>`).join('')}
              </span>
              <span id="palette-trigger-name">${esc(custom ? t('{0} (Custom)', t(preset.name)) : t(preset.name))}</span>
            </button>
          </div>
        </div>
      </div>
    </div>`
}

function gameRows(): string {
  return `
    ${renderAppearanceSection()}
    <div class="flat-rows">
      <div class="setting-row" data-row-key="version">
        <div class="setting-info">
          <span class="setting-label">VI Launcher</span>
          <p class="setting-desc"><bdi dir="ltr">v${esc(state.boot?.appVersion ?? '')} · Akash Gupta · Based on VODKA by skuza (GPL-3.0)</bdi></p>
        </div>
        <div class="setting-control-cell">
          <span class="runtime-tag" title="${tx('VI Launcher never checks for updates online. It only goes online when you install a runtime.')}">${tx('No auto-updates')}</span>
          ${state.boot?.platform?.zipUpdate ? `<button type="button" class="btn sm" data-action="update-from-github">${icons.download}${tx('Check GitHub for updates')}</button>
          <button type="button" class="btn sm" data-action="update-from-zip">${icons.upload}${tx('Update from ZIP…')}</button>
          <button type="button" class="btn sm" data-action="choose-version">${icons.revert}${tx('Other versions')}</button>` : ''}
        </div>
      </div>
      ${renderLauncherRows()}
      ${state.boot?.platform?.runnerChoices.length ? renderPins() : ''}
      ${gameTabLaunchFields.map(renderFieldByKey).join('')}
    </div>`
}

function extrasRows(): string {
  const busy = state.runtimeBusy ? ' disabled' : ''
  return `<p class="setting-desc extras-intro">${tx('Optional optimizations added by VI Launcher. Each one is safe to turn off; the game itself is not changed.')}</p>
    <div class="flat-rows">
      ${extrasTabFields.map(renderFieldByKey).join('')}
      <div class="setting-row" data-row-key="communityRuntimes">
        <div class="setting-info">
          <span class="setting-label">${tx('Include community runtimes')}</span>
          <p class="setting-desc">${tx('Unsigned files from community GitHub projects, checked against pinned SHA-256 hashes.')}</p>
        </div>
        <div class="setting-control-cell">
          <span class="switch"><input type="checkbox" role="switch" id="extras-community-runtimes" data-community-runtimes="1"
            aria-label="${tx('Include community runtimes')}"${communityRuntimes() ? ' checked' : ''}${busy}><span class="switch-track" aria-hidden="true"></span></span>
        </div>
      </div>
    </div>`
}

function folderRows(): string {
  return `<div class="flat-rows">
      ${gameTabPathKeys.map(renderPathSettingRow).join('')}
      <div class="setting-row" data-row-key="importSaves">
        <div class="setting-info">
          <span class="setting-label">${tx('Saves')}</span>
        </div>
        <div class="setting-control-cell">
          <button type="button" class="btn sm" data-tab="Saves">
            ${icons.folder}<span>${tx('Import saves')}</span>
          </button>
        </div>
      </div>
      ${state.boot?.platform?.profile !== false && isNvidiaGpu() ? `<div class="setting-row" data-row-key="driverProfile">
        <div class="setting-info">
          <div class="setting-label-row">
            <span class="setting-label">${tx('NVIDIA Driver Shader Profile')}</span>
          </div>
          <p class="setting-desc">${tx('Changes NVIDIA driver settings. May ask for administrator approval.')}</p>
        </div>
        <div class="setting-control-cell">
          <button type="button" class="btn sm" data-process="profile">${icons.spark}<span>${tx('Apply NV Profile')}</span></button>
        </div>
      </div>` : ''}
    </div>`
}

function fields(keys: string[]): string {
  return `<div class="flat-rows">${keys.map(renderFieldByKey).join('')}</div>`
}

function group(label: string, contents: string): string {
  return `<div class="adv-section"><h3 class="adv-section-title">${tx(label)}</h3>${contents}</div>`
}

export function renderSection(section: Section, filtering: boolean): string {
  switch (section.id) {
    case 'upscaling':
      return (filtering ? '' : renderUpscalingPreset() + renderDlssRuntimeCallouts()) + fields(section.keys)
    case 'keybinds':
      return renderKeybindsTab()
    case 'game':
      return gameRows()
    case 'extras':
      return extrasRows()
    case 'folders':
      return folderRows()
    case 'advanced':
      return `${filtering ? '' : `<button type="button" class="btn sm ghost reload-ini" data-action="reload-settings"
          title="${tx('Reload settings.ini from disk')}">${icons.refresh}<span>${tx('Reload INI')}</span></button>`}
        ${group('DLSS and performance', fields(advancedEngineFields))}
        ${group('Overrides & Entitlements', fields(advancedOverrideFields) + renderPathSettingRow('shaderReplace'))}`
    case 'experimental':
      return `<div class="experimental-warning" role="note">
          <strong>${tx('Untested engine settings')}</strong>
          ${tx('Untested on PC. May cause rendering errors.')}
        </div>` + advancedGroups.map(label => {
          const keys = section.keys.filter(key => advancedGroup(state.definitions.get(key)!) === label)
          return keys.length ? group(label, fields(keys)) : ''
        }).join('')
    default:
      return fields(section.keys)
  }
}
