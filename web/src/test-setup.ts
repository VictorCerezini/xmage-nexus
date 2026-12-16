import { afterEach, beforeEach } from 'vitest'
import { cleanup } from '@testing-library/react'
import { ensureLocaleLoaded, setLanguage } from './i18n'
import { resetScryfallClient, setScryfallPacing } from './cards/scryfallClient'

function preferJsdomStorageOverNodeGlobal() {
  const dom = (globalThis as unknown as { jsdom?: { window: Window } }).jsdom
  if (!dom) return
  for (const name of ['localStorage', 'sessionStorage'] as const) {
    if (typeof globalThis[name]?.getItem !== 'function') {
      Object.defineProperty(globalThis, name, { value: dom.window[name], configurable: true, writable: true })
    }
  }
}

preferJsdomStorageOverNodeGlobal()

// Testing Library unmounts after each test on its own only when the framework's globals are on,
// and this config does not turn them on, so a file that never calls cleanup() leaves its tree
// mounted until the file ends. When React still has work queued at that point, its scheduler
// flushes it through setImmediate after vitest has torn the jsdom environment down, and the
// render lands in a bare Node context: "ReferenceError: window is not defined", an unhandled
// error that fails the unit job with every test passing. It made master red on the merge of #126
// and the CI of #129, both times reported against src/game/TriggerOrderDialog.test.tsx, which is
// one of the files that does not clean up. 163 of the 200 files that render already call
// cleanup(); doing it here covers the other 37 and anything written later, and calling it twice
// is a no-op for those that keep their own.
afterEach(() => {
  cleanup()
})

// The historical suite asserts Spanish UI text. The app defaults to English
// (getInitialLanguage), so tests start in Spanish unless the spec itself
// switches language with setLanguage().
//
// Each locale is its own chunk since they load on demand, so setting the
// language is not enough: its schema has to be in memory before rendering, or
// `t()` falls back to English and the spec fails on the wrong text.
beforeEach(async () => {
  setLanguage('es')
  await ensureLocaleLoaded('es')
  resetScryfallClient()
  setScryfallPacing({ spacingMs: 0, limitedSpacingMs: 0 })
})
