import { useTranslation } from '../i18n'
import { STEPS, isDamageStep } from './phaseSteps'
import type { StepDef } from './phaseSteps'
import './PhaseName.css'

/** The name of a step (both combat damage steps share one), or null for a step the game doesn't know. */
function stepNameKey(step: string): StepDef['nameKey'] | null {
  if (isDamageStep(step)) return 'combat_damage_title'
  return STEPS.find((s) => s.key === step)?.nameKey ?? null
}

export function PhaseName({ step }: { step: string }) {
  const { t } = useTranslation()
  const key = stepNameKey(step)
  if (!key) return null
  return (
    <span className="phase-name" data-testid="phase-name" aria-live="polite" key={step}>
      {t('game', key)}
    </span>
  )
}

/** A step's name as plain text, for messages ("turn 4 · Main Phase 1"): shown on every screen. */
export function StepName({ step }: { step: string }) {
  const { t } = useTranslation()
  const key = stepNameKey(step)
  if (!key) return null
  return <span className="step-name" data-testid="step-name">{t('game', key)}</span>
}
