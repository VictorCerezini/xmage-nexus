// first: the house settings (SET-17) must be saved before any module reads the settings
import './setup/applyHouseSettings'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import App from './App'
import ErrorBoundary from './ui/ErrorBoundary'
import { preloadInitialLocale } from './i18n'
import { installErrorCapture } from './system/errorLog'
import { loadFriendsJoin } from './state/friendsJoin'
import { installFlagEmojiFont } from './system/flagEmoji'
import { installCloseGuard } from './system/closeGuard'
import { publishDigitShift } from './ui/digitShift'
import './system/webFonts.css'
import './styles.css'

installErrorCapture()
installFlagEmojiFont()
// outside React: the close button still closes if the app's screen crashed
installCloseGuard()

// BRD-55: the badges centre their numbers on the ink, which depends on the font that ends up
// loading, so it is measured here and again once the web fonts are in.
publishDigitShift()
document.fonts?.ready.then(() => publishDigitShift()).catch(() => {})

// The nine locales are separate chunks; only the one this player reads is fetched, and the
// render below starts immediately in English if it has not arrived yet.
preloadInitialLocale()

async function start() {
  // before the first render: the reload reconnect and the login both read the answer
  await loadFriendsJoin()
  createRoot(document.getElementById('root')!).render(
    <StrictMode>
      <ErrorBoundary>
        <App />
      </ErrorBoundary>
    </StrictMode>,
  )
}

void start()
