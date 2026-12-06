// Export settings as the window shows them: what a clip exports with, which of it the clip sets
// itself, and the change the backend is asked for. No DOM, no framework.

import type { Clip, ExportSettings, Project, SettingsPatch } from './api'

export type Field = keyof ExportSettings

/** The settings `clip` exports with: its own where it sets one, else the project's. With no clip, the project's. */
export function effective(project: Project, clip?: Clip): ExportSettings {
  return { ...project.settings, ...clip?.settings }
}

/** Whether `clip` sets `field` itself. A null counts: for the size target and the crop it means "none for this clip". */
export const isOverridden = (clip: Clip | undefined, field: Field) => clip?.settings?.[field] !== undefined

/** The change that sets `field` to `value`; for the size target and the crop, null clears them. */
export function patchFor<F extends Field>(field: F, value: ExportSettings[F]): SettingsPatch {
  if (field === 'sizeTargetMb') return value === null ? { noSizeTarget: true } : { sizeTargetMb: value as number }
  if (field === 'crop') return value === null ? { noCrop: true } : { crop: value as NonNullable<ExportSettings['crop']> }
  return { [field]: value }
}

/** The change that gives `field` of a clip back to the project's. */
export const resetFor = (field: Field): SettingsPatch => ({ reset: [field === 'sizeTargetMb' ? 'size-target' : field] })
