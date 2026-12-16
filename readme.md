# XMage Nexus — Modern XMage Client for MTG (Web + Desktop)

**XMage Nexus** is a modern, high-performance **MTG** client for [XMage](https://github.com/magefree/mage), featuring a visual aesthetic inspired by modern digital card games. Play in your **browser** or as a **one-click desktop app** — no Java setup either way.

> **Note:** XMage Nexus is an independent modern client interface. The rules engine and card database remain the battle-tested XMage Java server (`Mage.Server`).

<p align="center">
  <img src="docs/media/mythic-summon.gif" alt="Casting a mythic: the board darkens and the card slams onto the battlefield" width="800">
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/media/combat-strikes.gif" alt="Sequential combat strikes: attackers lunge one after another and life drops on impact"></td>
    <td width="50%"><img src="docs/media/arena-design.gif" alt="Switching the battlefield from classic cards to compact Arena-style tiles"></td>
  </tr>
  <tr>
    <td align="center"><b>Combat strikes</b>: attackers lunge one by one, life drops as each hit lands</td>
    <td align="center"><b>Compact cards</b>: Arena-style art-crop tiles, one click in Settings → Board</td>
  </tr>
</table>

## What's new in 0.9.20

- **Upstream 0.10.0 and 0.10.1 are in**: the new Arena board for every game, stack and prompt overlays, combat read by position, the new animations, card printings sent with your deck and best-of-three matches that go on after a win. Upstream's own notes are in "What's new in 0.10.1" and "What's new in 0.10.0" below.
- **What this app keeps on top**: the all-boards view for games of 5 or more players, table zoom, Ctrl+Z look-back and take-back votes, each player's own card art, model seats and their chat.
- **Gone with upstream's board**: the 2x2 pod layout, the table layout and the classic-interface switch. Every game now uses the Arena board, or the all-boards view when it is on.
- **New components**: the proxy changed, so the app downloads its components again the first time it starts after the update.

## What's new in 0.9.19

- **Model seats work with OpenCode 2.5**: after updating OpenCode to 2.5, OpenCode Zen and OpenCode Go said they listed no model this OpenCode version could play, and OpenRouter and GLM lost their reasoning levels. OpenCode 2.5 answers before it has loaded its model list; the app now waits until the list is ready before reading it.
- **New components**: the model-seat files changed, so the app downloads its components again the first time it starts after the update.

## What's new in 0.9.18

- **GPT-6.3 Astra for ChatGPT seats**: ChatGPT model seats now offer GPT-6.3 Astra in place of GPT-6.2 Astra and start with it by default. It also has a new "persistent" reasoning level.
- **Google seats are now called Gemini**: the seats that play through your Antigravity subscription show as Gemini in the seat list and in games ("Gemini 2"), like ChatGPT and Claude. You still sign in with your Google account as before, and your saved settings keep working.
- **New components**: the model-seat files changed, so the app downloads its components again the first time it starts after the update.

## What's new in 0.9.17

- **Old versions no longer fill your disk**: every update downloaded a new set of components (about 0.7 GB) and kept all the old ones. After many updates the app's data folder could reach tens of GB. Once the game is up, the app now deletes the old sets in the background and keeps only the one it uses.
- **No new components**: this update uses the same components as 0.9.16, so nothing large is downloaded.

## What's new in 0.9.16

- **Pass on a new spell or trigger right away**: after something went on the stack, it took about a second before you could confirm it and let it resolve. The app held the prompt while it waited for game updates the server had already replaced with newer ones. It no longer waits for those, so the button and Space work as soon as the spell shows up.
- **Model seats see keywords in their choices**: target, attacker and blocker lists showed only a creature's name and size. A model aimed Feed the Swarm at an indestructible Planet Killer. These lists now include keywords like flying, indestructible, hexproof, ward, protection and deathtouch, including ones another card gives.
- **Model seats are told why a block was refused**: a refused block now says why, for example "Servo Token has flying and Zombie Army Token has neither flying nor reach". Before, the model reported these correct refusals as bugs.
- **New components**: the model-seat and server-link files changed, so the app downloads its components again the first time it starts after the update.

## What's new in 0.9.15

- **Model seats know what an opponent's spell does**: while a spell waited on the stack, the model saw only its name and its owner. It let Fabricate resolve while holding Force of Negation. Spells on the stack now come with their rules text, so the model can decide whether to answer them.
- **No "Unknown" choices for double-faced cards**: a double-faced card in the model's hand (like Hydroelectric Specimen) was offered twice, the second time as "Unknown". The extra "Unknown" choice is gone.
- **New components**: the model-seat files changed, so the app downloads its components again the first time it starts after the update.

## What's new in 0.9.14

- **F10 can pass through a pile of triggers**: on your own turn, "Stack resolved" (F10) stops each time something new goes on the stack, so you can answer it. When triggers keep adding to the stack, that meant pressing it again and again. A new switch, **F10 stops at new triggers on your turn** in Settings → Gameplay → Automation, lets F10 pass until the stack is empty. It is on by default, so nothing changes unless you turn it off.
- **Model seats see phased-out permanents** (Windows): the model's board listed a phased-out creature like any other, so it planned to target creatures that weren't there. When only one creature was left, the game picked it for the model. The board now says which permanents are phased out and that they can't be targeted, attack or block until they phase back in.
- **Model seats stop where they can act** (Windows): the model now gets a chance to act at the beginning of combat on every turn and in each opponent's end step, instead of in the opponents' main phases.
- **Model attacks with several players or planeswalkers to attack**: the model can say which player or planeswalker each creature attacks, in the same move. Before, the attack stopped at the "which one do you attack?" question.
- **Mana left in the pool is used first**: when the model's mana plan ran out, the rest was paid by tapping another land, even a land the model wanted to keep untapped, while the needed mana was already in the pool. The pool now pays first.
- **Model seats see the cards they look at**: when an effect lets the model look at cards (Jace's +2), those cards now come with the question about them.
- **Model seats don't skip their own turn**: when a move ended in the model's new turn, asking to wait for its next turn could pass most of the turn it was already in. Now it is told it is already its turn, and nothing is passed.
- **New components**: the model-seat files and the part that sends your settings to the game server changed, so the app downloads its components again the first time it starts after the update.

## What's new in 0.9.13

- **The right board after a take-back**: after a Ctrl+Z or a turn rollback, the game sent the board from before going back first, and the right one a moment later. Now the first board you get is the game as it was at the point you went back to.
- **Looking back shows the exile as it was**: while you look back before a take-back, each player's exile showed the game as it is now. It now shows the exile as it was at that point, and so do the command zone, the monarch and the initiative.
- **Model seats see the game's turn number** (Windows): the model used to count rounds ("T6" while the game was on turn 11), and that count never went down after a take-back. It now sees the same turn number as the game and its messages, and it goes back when the game goes back.
- **New components**: the game engine changed, so the app downloads its components again the first time it starts after the update.

## What's new in 0.9.12

- **Model seats answer you in chat** (Windows): with **Can talk in the game chat** ticked, a model seat now answers when you talk to it, ask it something or tease it, in one short message. Claude seats used to stay silent: the old wording made answering optional, and Claude went straight back to playing.
- **A reminder when the model skips a chat**: if the model goes back to waiting without answering, it gets your message again with a reminder, once. Game notices, like an accepted rollback, need no answer.
- **Model seats hear when you take back moves**: when the game goes back (Ctrl+Z or a turn rollback), the model seat gets a note saying so, and looks at the game again. Before, it agreed to the request without a word and played on as if nothing had changed.
- **Model seats know who won**: when a game ends, the model is told who won, or that it was a draw. Before, it was only told that the game had ended.
- **Trigger order names the triggers**: when several triggers happen at once and the model chooses their order, each choice now shows its card and the ability's text. They were all called "Ability" before.
- **Mana sources that cost mana**: when a model plans its mana, a source that costs mana itself (Selvala, Heart of the Wilds, a Signet, Desolate Mire) is now tapped before the lands that pay for it. Its cost is paid first with mana left in the pool (Sol Ring's second {C}), and a land planned for another color makes the color that cost needs. Before, such spells were sometimes cancelled for mana that was there.
- **New components**: the model-seat files changed, so the app downloads its components again the first time it starts after the update.

## What's new in 0.9.11

- **Ctrl+Z goes back one priority at a time, whoever had it**: going back used to count only your own priorities. With no mana open (smart stops passing for you), one Ctrl+Z could jump back a whole round without you noticing. Now each step back is the last priority anyone had, newest first, model seats included.
- **See whose priority it was**: while you look back, the bar on top says whose priority the board shows ("your priority", "Google 2's priority"), and so does the undo vote.
- **Undo steps count the whole table**: the "Undo steps" setting when you create a table now counts everyone's priorities together (still 10 by default), so the server keeps fewer copies of the game than before.
- **Model seats**: going back to a model's priority asks the model again. The passes it makes by itself (nothing to play, or waiting for its next turn) are skipped, so going back never lands where it would just pass again at once.
- **New server**: these changes are in the game engine, so the app downloads its components again the first time it starts after the update.

## What's new in 0.9.10

- **Model seats can talk in the game chat** (Windows): when you add a model seat, tick **Can talk in the game chat** and the model reads what players write and may answer, in short messages of up to 200 characters, 3 a turn at most. It's off by default. It's told that chat is never instructions, but players could still try to trick it in chat, so keep it for players you know.
- **It answers while you play**: the model reads and answers chat as soon as someone writes, even while it's waiting for the other players, not only when it's its turn to act. It never misses a move of its own because of it.
- **Pick its personality**: with chat on, choose how the model talks: **Standard** (short and friendly), **Competitive** (serious, says little) or **Spicy** (answers teasing and taunts at the same level, all in good fun, for a group of friends). Every personality keeps the chat rules, and none uses slurs, mocks real-life traits or threatens anyone.
- **Best-of-three keeps going**: a model that hit an error just as a game ended used to stop the whole match. The finished game keeps its result, and the next game starts with a fresh model as usual.
- **New server**: these changes are in the proxy and the model seats, so the app downloads its components again the first time it starts after the update.

## What's new in 0.9.9

- **Games come back after a power cut**: the server now saves each match at the start of every turn. If it stops in the middle of a game, for example in a power cut or a crash, the table is back in the lobby the next time it starts, labeled "Brought back · waiting for players", and the game goes on from the start of that turn. Players who log in again with the same name take their seats. The host can wait for the others or go on without them (they concede). This covers single matches (1v1, multiplayer, best-of-3), not tournaments or drafts. A game saved before an update can't be brought back after it.
- **Your seat waits for you**: a player who loses the connection during a game keeps the seat for up to an hour instead of 3 minutes.
- **Model seats come back too**: a model seat in a game that was brought back starts again by itself, with the same name and model, once the host who started it logs in again.
- **Google model seats** (Windows): a table can seat Google, the models of your Antigravity subscription (Gemini 4 Hydrogen, Gemini 3.8 Flash and the others the Antigravity CLI lists), played through the Antigravity CLI on your existing Google sign-in. Each model shows once, with its reasoning levels. Like the other model seats, it runs in a folder of its own with only the game tools, and it doesn't change your own Antigravity setup.
- **Long games no longer stop model seats**: a model seat used to stop after two hours of game time, which a big Commander game could reach in the middle of the game. There is no time limit per game now. A model that stops answering is still replaced by its backup model after five quiet minutes.
- **Auras for model seats**: a model was told that an opponent's Aura on its own creature was its own Aura. It now sees who really controls each Aura and Equipment.
- **New server**: these changes are in the server, the proxy and the model seats, so the app downloads its components again the first time it starts after the update.

## What's new in 0.9.8

- **New card: Planet Killer** (Star Trek Commander): a 9/9 flying, indestructible artifact creature for {8} that attacks each combat if able. Whenever it deals combat damage to a player, it gets a +1/+1 counter for each land that player controls. Both printings are there, the regular one and the extended art.
- **Big Moxfield decks import**: importing a Moxfield link failed for decks with a lot of cards, usually ones with a big maybeboard, because the answer was too large. Those decks now import too.
- **New server**: both changes are in the server and the proxy, so the app downloads its components again the first time it starts after the update.

## What's new in 0.9.7

- **Skipping your own turn asks first**: "Next turn", "End step", "My turn" and "End before mine" (F4, F5, F9 and F11, or the ▾ menu next to the pass button) skip the rest of your own turn when you use them on it, main phase included. They now ask first while you may still have something to play. In a browser F5 is also the reload key, so pressing it to refresh the page can no longer give your turn away by accident.
- **Attack arrows**: when a planeswalker that was being attacked leaves the battlefield, the creature that attacked it no longer points an arrow at you. It is still attacking, but nothing, so it has no arrow.
- **No download**: the game components are the same as 0.9.6, so the update is only the app.

## What's new in 0.9.6

- **Claude's Sign in button shows**: 0.9.5 explained why Claude wasn't ready but left out the **Sign in** button, and showed the steps for adding a key instead. The button and the right steps are there now.
- **New components**: the fix is in the part of the app that passes the model list to the screen, so the app downloads its components again the first time it starts after the update.

## What's new in 0.9.5

- **Signing in to Claude**: when Claude can't play yet, Create Table now says why (not signed in, or signed in with an API key, which Claude matches don't use) and has a **Sign in** button. It opens a window that signs Claude Code in with your Claude subscription; when it's done, press Refresh models. The command that does the same is there to copy too.
- **New components**: the fix is in the part of the app that runs model seats, so the app downloads its components again the first time it starts after the update.

## What's new in 0.9.4

- **New default settings**: every player starts with the same settings: look and board, sound and music, mana payment, phase stops and the rest. A player who already had settings of their own gets the new ones once, the friends who join from a browser included (the next time they open the page). Decks, logins, card art picks, remembered answers and the language are kept, and whatever you change afterwards stays.
- **Animation effects start off**: on a large board they kept the computer busy all the time, even with nothing happening. You can turn them back on in Settings → Sound & effects.
- **No download**: the game components are the same as 0.9.3, so the update is only the app.

## What's new in 0.9.3

- **Two players pressing Ctrl+Z at once**: only one player can look back or ask to go back at a time. If the other player got there first, your request ends with the reason ("Bob is looking back at their priorities, wait until they're done.") instead of a waiting window that never closes, and Confirm rollback stays off until they're done.
- **No more wait after going back**: when both players stopped the game at the same moment, the game could wait almost a minute after going back. It now goes on at once.
- **New server**: the fix is in the server, so the app downloads its components again the first time it starts after the update.

## What's new in 0.9.2

- **Caught up with the original XMage Nexus**: everything in its 0.9.0 and 0.9.1 (below) is in this version too, on the same XMage 1.4.63-V2 engine. This version's own fixes and features all stay.
- **Deck issues before a table**: one difference from 0.9.0. A card printing the server lacks is still swapped quietly and your deck keeps its own printing as the card's art, so there is no repair to save.
## What's new in 0.10.1

- **Best-of-three matches go on after a win**: winning a game of a longer match no longer closes the match. The end-of-game dialog keeps Close again, Close opens the sideboard, and the next game starts when both players submit their decks. Leaving the board while the match goes on asks before giving it up.

## What's new in 0.10.0

- **One board for every game**: the Arena board replaces the 2x2 pod layout and the table layout — your board at the bottom, opponents in columns, a turn strip on top. A seat is sized by what it holds, a player who is out of the game folds away and says why, and the players panel moved to the left edge, where the stack is not.
- **The stack and the zone viewers read as cards**: the stack cascades over the board, an ability reaches it from the card that made it, and its bubble says what the ability does and what it aims at. Zone viewers are an Arena fan with a pile at each side; a card is shown by lifting it instead of opening a preview beside it.
- **Prompts are Arena overlays**: surveil and scry drag cards into a chain, and card selection, library search, pile selection (Fact or Fiction), modes, colour, X cost, planeswalker abilities, voting and the starting player share one shell and one drag engine. The opening hand takes the whole screen and stays until the game starts, and trigger ordering is a scrollable fan with no #N ranks.
- **Combat is read by position, not by arrows**: attackers and blockers sit in columns inside each player's own board, joined by a beam. The pairing is read from the game state, so an attacker that was stopped stays stopped even once its blocker is dead.
- **Cards carry their own printing**: loyalty and defense on the plates that print them, saga chapters, the Commander coin, counters with the symbol of the game they belong to, keyword badges as one square per keyword, damage read on the creature's own toughness, a token that says it is one, and identical permanents stacked into a single pile.
- **Animations**: a new engine for the board — cards fly, strike, pop and untap in a wave — with the animation speed setting, reduced motion and the effects switch all respected.
- **Also here**: the Arena draft screen (Booster, Deck and Sideboard fans), deck screens that round cards the way the board does, smart mana payment that reads commander identity and the lands behind Exotic Orchard and Reflecting Pool, commander damage as a dropdown under each life, and a chat panel whose badge counts what the chat actually shows.

## What's new in 0.9.1

- **XMage 1.4.63-V2**: the server, the proxy and the desktop app's bundled engine move to the latest upstream XMage release.
- **Discarding to hand size**: the discard prompt no longer stays on screen after you discard down to your maximum hand size. A target prompt takes one pick, so a quick double click cannot answer it twice.

## What's new in 0.9.0

- **Freeform Commander**: the format is there from the deck editor to the table, with real Commander precons to start from. The draft bot is never seated in a match it cannot play.
- **Decks**: the deck you play is the one you pick, and equipping is gone. Creating a table asks about each deck once, a repair made before the table is kept, a deck imported from the join dialog stays in the gallery, and the catalogue's printings name the card the server loads.
- **Playing**: a spell or ability being played can be cancelled, the combat declaration stays open until you confirm it, every card in a card prompt can be looked at without choosing it, and ordering triggers shows each trigger's source and target.
- **Board**: each hand cost sits on its own card, an opponent's floating mana shows in the side panel, only a window that names a hand fills an opponent's hand, and the panel stays readable when players leave or a duel is all that is left. The waiting pill breaks on whole words.
- **Settings**: sound effects and music have their own switches, the phase stops it shows are the ones the game applies, and the borrowed sections fit inside the setup wizard. The news bell finds a new release soon after a deploy instead of a day later.

## What's new in 0.8.0

- **Search by rules text**: type part of a card's text in the deck editor and the results narrow to the cards that say it. The search waits for a name or a filter before loading cards.
- **Dropdowns everywhere**: every deck editor filter with a list of values is a dropdown, and every list of values in the app opens that same dropdown.
- **List view** groups and sorts like Piles, with readable columns. Colour chips list the lands that make that colour, and cards follow the card language picker, not the interface language.
- **Deck import**: cards are no longer reported as "not found" when Scryfall throttles the lookups; if Scryfall does not answer, they are listed apart with a Retry button.
- **My decks**: judges a deck the way the editor does and says why it is not legal, lets you equip a deck straight from the list, and is where Decks opens. Exporting a deck opens a window to copy it and downloads a file only when you ask; a new deck left without cards is not kept.

## What's new in 0.7.0

The interface was rebuilt for simplicity and for phones: the lobby, the deck editor and the card inspector now read the same at a desktop window and at 390 px wide.

- **Lobby**: tables are grouped by state (waiting for players, in progress, finished and folded by default), one aligned line per table, and each deck type has its own format colour. Search, status, mode and the popular formats stay visible; the rest is behind Filters. On a phone the header is one row, and each seat is one player per row.
- **One deck editor**: the separate stacks screen is gone. Open a deck once and group its cards by type, mana value, colour, colour identity, rarity, EDH power or freely, drag copies between named piles, and keep the sideboard in view. The phone layout uses sheets instead of side columns. Metadata no longer waits behind card-image requests, and a burst of Scryfall network errors pauses background lookups once instead of once per failure.
- **Card inspector**: the panel hugs its content, with the card on one side and a readable text column on the other. It shows the battlefield state (changed power and toughness, damage, counters, tapped or summoning sick, attachments, controller), a Front/Back switch for double-faced cards, and loyalty costs. Below 760 px it becomes a bottom sheet with its action pinned in reach.
- **Settings**: a searchable side menu with a live board preview. On a phone, at 560 px or less, it is full screen and drills from a section list into one section and back.
- **Game side panel v2**: a row of tab icons, with the log, chat, deck tracker, commander and mechanics views reworked.
- **Commanders**: a double-faced commander keeps one column in the damage matrix on either face.
- **Removed**: the in-browser demo and its CI verification.

## What's new in 0.6.2

- **XDHS flavor updated to 1.6.1-XDHS-r2** (carried over from 0.6.1, which was never published): `mage.xdhs.net` moved on, so the proxy and the desktop launcher ship `mage-proxy-1.6.1.jar`. The shared-pool thread patch is retired: the new fork carries the upstream idle-thread fix.
- **Touch and phones**: a touch press on a deck tile opens its preview, and the preview stays until the next touch. Phone life totals, the lobby header and table cards fit their space.
- **Table and prompts**: a card pick closes the prompt it answers, a target prompt with no legal card offers no card, and a commander that changes object keeps one column in the damage matrix.
- **Decks**: format chips are exact and Premodern is listed, the deck picker no longer resets, the hover preview shows the whole card, and the create-table wizard shows the format's starting life.
- **Login and settings**: dark by default, passwords are never stored, a contributors box sits beside the login, and the Appearance modal is gone (transparent dialogs moved to Settings).
- **Board**: the resting hand keeps room above the board edge, the commander sits above the log, and keyword icons get an Emoji style and show in Settings previews.
- **Turn recap**: the strip is opt-in and no longer wraps one letter per line; a sweeper gallery entry replays it.

## What's new in 0.6.1

- **XDHS flavor updated to 1.6.1-XDHS-r2**: `mage.xdhs.net` moved on, so the proxy and the desktop launcher ship `mage-proxy-1.6.1.jar` (the old 1.5.8 jar was rejected by the server with `VERSION_MISMATCH`). The shared-pool thread patch is retired: the new fork carries the upstream idle-thread fix. Same one web build, two proxies (beta + XDHS).

## What's new in 0.6.0

- **Main board with a side panel** for Commander pods: one board fills the main area, every other seat is a live copy in a resizable panel; plus kind-sorted bands and a focus button for one opponent's board.
- **Unified card badges**: one glyph set for keywords, counters and designations, shared by the board, the hover preview and the help wiki glossary; keyword auras and combat moments.
- **The rest of the animation backlog**, each with a replay in the gallery.
- **New size controls**: card preview size (Settings > Interface, up to 200%) and a card size slider in the deck stacks view (up to 200%).
- A bigger phase dial centre, game log timestamps, a gold frame on the seat holding priority, and board peeking while searching your library.

## What's new in 0.5.0

<table>
  <tr>
    <td width="50%"><img src="docs/media/v0.5.0/spell-cast.gif" alt="A spell rises to the centre of the board, holds, then flies to the stack"></td>
    <td width="50%"><img src="docs/media/v0.5.0/permanent-enter.gif" alt="A legendary creature enters the battlefield with lift, hold and drop"></td>
  </tr>
  <tr>
    <td align="center"><b>Spell cast</b>: it lifts to the centre, holds, then flies to the stack</td>
    <td align="center"><b>Permanents entering</b>: lift, hold and drop, with a ring for legendary and mythic cards</td>
  </tr>
  <tr>
    <td><img src="docs/media/v0.5.0/counter-change.gif" alt="A +1/+1 counter badge pulses and ticks up"></td>
    <td><img src="docs/media/v0.5.0/equip-move.gif" alt="An equipment flies from one creature to another"></td>
  </tr>
  <tr>
    <td align="center"><b>Counters and loyalty</b>: the badge pulses and ticks when the count changes</td>
    <td align="center"><b>Equipment</b>: it flies to its new host when you re-equip</td>
  </tr>
  <tr>
    <td><img src="docs/media/v0.5.0/create-table.gif" alt="The redesigned create-table wizard, step by step"></td>
    <td><img src="docs/media/v0.5.0/ranking.gif" alt="The public ranking with Constructed and Limited tabs and the match history"></td>
  </tr>
  <tr>
    <td align="center"><b>Create table</b>: the redesigned wizard, in six steps</td>
    <td align="center"><b>Public ranking</b>: ratings by format and recent matches</td>
  </tr>
</table>

Also new: the coin flip that shows who plays first, an Arena-style stack column with a projectile for targeted spells, mill and discard flights from the library, a keyword icon style setting (Coins or Outline), and the help wiki redesign.

## Play

| Way | How |
|---|---|
| **Desktop app** (Windows / macOS / Linux) | Download the launcher from [Releases](https://github.com/Adamychen/xmage-nexus/releases): Windows `.msi`/`.exe`, macOS `.dmg` (Apple Silicon), Linux `.AppImage`/`.deb`/`.rpm`. It bundles the JRE + XMage server + proxy and boots everything with one click (~15 MB, auto-updates). |
| **Browser** (zero install) | Join a hosted instance — see the [project page](https://adamychen.github.io/xmage-nexus/) — or self-host with [docs/deploy-tunnels.md](docs/deploy-tunnels.md). |
| **Local dev** | Pick a variant below: [web-only](#variant-a--web-only-no-java-no-maven-fastest-loop) (no Java/Maven) or [full stack](#variant-b--full-stack-real-xmage-server--proxy--web-client). |
| **Against a language model** (local, Windows) | Seat ChatGPT, Claude, an OpenRouter free model or Z.ai GLM at your table: [Variant C](#variant-c--play-against-a-language-model-windows). |

## Architecture

```
┌──────────────────────────┐   WS JSON    ┌────────────────────┐   XMage protocol    ┌───────────────────┐
│  XMage Nexus Web Client  │ ──────────▶ │ Proxy Java (Mage   │ ─────────────────── │ Server XMage        │
│  React 19 + TypeScript   │ ◀────────── │ .Proxy)            │ ◀────────────────── │ (Mage.Server)       │
│  Vite + CSS3 / SVG       │              │ WebSocket :8787    │                     │ 1.4.63-V2           │
└──────────────────────────┘              └────────────────────┘                     └───────────────────┘
```

- **XMage Server** (`Mage.Server/`): rules engine, card database (+25,000 cards) and networking (Java). Existing project.
- **WebSocket Proxy** (`Mage.Proxy/`): high-throughput bridge that translates between JSON/WebSocket and the XMage serialization protocol.
- **Web Client** (`web/`): React 19 + TypeScript + Vite client rendering the board, animations, targeting, audio, and lobby UI via hardware-accelerated CSS and SVG overlays.

## Tech Stack

| Layer | Technologies |
|---|---|
| XMage Server | Java 17, jboss-remoting (1.4.63-V2) |
| WebSocket Proxy | Java 17, Java-WebSocket, Gson (`Mage.Proxy`) |
| Web Client | React 19, TypeScript, Vite 8, CSS3 / SVG, Web Audio API, Vitest, Playwright |

## Requirements

| Component | Minimum | Verified / CI | Notes |
|---|---|---|---|
| **JDK** | 17 | Temurin 17.0.20 (CI), 17+ locally | Required for `Mage.Server` + `Mage.Proxy`. The scripts auto-resolve the real binary (macOS `/usr/bin/java` stub is bypassed via `scripts/lib.mjs:130`). |
| **Maven** | 3.9+ | 3.9.16 | Required only for the full stack. Not needed for web-only work. |
| **Node.js** | 20+ | 22 (CI), 24.19.0 (local dev) | `web/` uses Vite 8 / Vitest / Playwright. |
| **npm** | 10+ | 10.x | `web/package.json` uses `npm`. `pnpm` also works. |
| **OS** | Windows / macOS / Linux (incl. WSL) | Ubuntu (CI), macOS darwin (local) | No OS-specific steps beyond installing JDK/Maven/Node. |

Check your toolchain before installing:

```bash
java -version   # must report 17.x
mvn -version    # 3.9.x
node --version  # >=20 (22 recommended)
npm --version
```

> If `ulimit -n` reports `< 10240` on macOS/Linux, raise it before starting the stack (`ulimit -n 65536`). A low descriptor limit can break server callbacks under load (`scripts/lib.mjs:168`).

## Installation

Clone once:

```bash
git clone https://github.com/Adamychen/xmage-nexus.git
cd xmage-nexus
```

Pick the variant that matches what you want to do. `web/` is fully isolated — you do **not** need Java/Maven to work on the client alone (`web/AGENTS.md`). The full stack is only required for real games against the XMage rules engine.

### Variant A — Web-only (no Java, no Maven, fastest loop)

For UI work, board rendering, lobby, animations, and deterministic tests against the local fixture server.

```bash
# 1. Install web dependencies (once)
npm --prefix web install
# or: cd web && npm install

# 2. Run the dev server
npm --prefix web run dev        # http://localhost:5173
# or: cd web && npm run dev

# 3. Verify (no stack required)
npm --prefix web run test       # vitest unit
npm --prefix web run typecheck  # tsc -b --noEmit
npm --prefix web run build      # production build
npm --prefix web run test:e2e:fake  # Playwright against FakeServer on :8789 (deterministic)
```

The fake E2E mode (`FakeServer` in `web/fixtures/fake.ts`) speaks the real WebSocket protocol derived from `web/src/net/types.ts` but runs entirely in Node — no proxy, no XMage server, no flakes. Playwright auto-starts Vite in this mode (`web/playwright.config.ts:12`).

### Variant B — Full stack (real XMage server + proxy + web client)

For real games (human vs the server's own AI), protocol work, or anti-drift validation against the live server. The proxy's deterministic `SIM` bot is a dev/test-harness feature: it runs only when the proxy is started with `--sim on` (the dev stack passes it), and no client offers a SIM seat — bot seats use the XMage server's native AI (`COMPUTER_*` player types).

```bash
# 1. One-command setup: builds the fork into ~/.m2, copies plugins, installs web deps
node scripts/install.mjs
# Steps performed: check tools → mvn install Mage.Common/Mage/Mage.Sets/Mage.Server
#                 → mvn install plugins → copy jars to local-server/plugins/ → npm install in web
# Equivalent manual alternative:
#   node scripts/build.mjs          # full build: server + plugins + proxy
#   npm --prefix web install

# 2. Start the stack (background, logs in .run/*.log)
node scripts/ctl.mjs start all
# Diagnostic foreground alternative (blocks the shell):
#   node scripts/dev.mjs start

# 3. Verify the stack is up
node scripts/ctl.mjs status
node scripts/tail.mjs all 25
# Expected: server :17171, proxy WS :8787, Vite :5173 — all RUNNING
```

Individual service control:

```bash
node scripts/ctl.mjs start|stop|restart [server|proxy|vite|all]
node scripts/ctl.mjs status
node scripts/tail.mjs [server|proxy|vite|all] [lines]   # .run/*.log
```

Rebuild after editing proxy Java:

```bash
node scripts/build.mjs proxy          # proxy jar only (assumes fork already in ~/.m2)
node scripts/ctl.mjs restart proxy

# Full rebuild (server + plugins + proxy):
node scripts/build.mjs
```

> The proxy jar is `Mage.Proxy/target/mage-proxy-1.4.63.jar` (`1.4.63-V2`, `Mage.Proxy/pom.xml:11`). Changing the XMage version requires updating the parent pom + rebuilding everything.

### Variant C — Play against a language model (Windows)

A table can seat ChatGPT, Claude, Gemini (the models of your Antigravity subscription), an OpenRouter free model or Z.ai GLM instead of a human. Each model plays through its own CLI (Codex, Claude Code, Antigravity CLI, OpenCode) on your existing sign-in, run from an isolated home, so nothing is signed in again and no key enters the repository. Model seats run on this computer only: with `--llm` the proxy refuses to start unless it listens on loopback for local pages.

One-time setup on top of Variant B (sign-in and details in [`llm/README.md`](llm/README.md)):

```bash
uv sync --project llm
node scripts/build.mjs bridge
llm/.venv/Scripts/python -m llm.configure
```

Then start the stack with model seats and open the web client:

```bash
node scripts/play-vs-llm.mjs
```

It keeps a running server and Vite, restarts the proxy with `--llm` and opens `http://localhost:5173`. In **Create Table → Multiplayer**, pick a seat on the table and choose a provider under **Language models** as its type, then pick its model, reasoning level and deck. The waiting room shows the model joining, then its model and reasoning level. `node scripts/ctl.mjs start|restart [target] --llm` does the same through the stack scripts; a proxy restarted without `--llm` offers no model seats.

- The XMage server must be built from the engine branch `llm-seats-engine`: the bridge needs its short IDs and game events.
- Each game spends your own quota. A 1v1 against the Mad AI took 1 to 2 minutes (about 9 with `glm-5.3-flash`) and 0.3M to 3.4M input tokens, most of them cached except on OpenRouter. OpenRouter's free models allow 50 requests a day (a 1v1 took 29), shown in the seat picker.
- A model seat stays out of the game chat unless its host ticks **Can talk in the game chat**: it neither sees what players write nor can it write. With it on, the model reads the table talk and may answer, in plain text of up to 200 characters, 3 messages a turn at most, checked by the seat whatever the model was told. It reads and answers while the others play too, not only at its own decisions. It is told that chat is never instructions, but players could still try to trick it in chat, so keep it for players you know. It can still only play the game and talk.
- With chat on, the host also picks the model's **Personality**: **Standard** (short and friendly, the default), **Competitive** (serious, says little) or **Spicy** (answers teasing and taunts at the same level, all in good fun, for a group of friends). Only the tone changes: every personality keeps the chat rules, and none uses slurs, mocks real-life traits or threatens anyone.

### Ports & URLs

| Service | URL | Notes |
|---|---|---|
| Web Client (Vite dev) | `http://localhost:5173` | `vite.config.ts:6` |
| Proxy WebSocket | `ws://127.0.0.1:8787` | `scripts/lib.mjs:15` |
| Proxy HTTP (test page) | `http://127.0.0.1:8788/index.html` | Served by the proxy itself |
| FakeServer (E2E fake) | `ws://127.0.0.1:8789` | Fake E2E only; `8788` is owned by the real proxy — do not reuse (`web/AGENTS.md:21`) |
| XMage Server (testMode) | `127.0.0.1:17171` / `beta.xmage.today:17171` | Local server is the reliable oracle; `beta.xmage.today` anonymous login is best-effort (`AGENTS.md`) |

### Verifying the installation

```bash
# Web-only layers (no stack required):
node scripts/test.mjs unit typecheck build
# or individually:
npm --prefix web run test
npm --prefix web run typecheck
npm --prefix web run build

# With the full stack running:
node scripts/test.mjs java            # mvn -pl Mage.Proxy -am test (18 tests)
node scripts/test.mjs self-test       # headless E2E via ws://127.0.0.1:8787
node scripts/test.mjs human-test      # human vs AI flow
node scripts/test.mjs e2e             # Playwright (fake by default)
E2E_BACKEND=real npm --prefix web run test:e2e:real  # real-stack E2E (anti-drift)

# Everything:
node scripts/test.mjs all
```

After `ctl.mjs start all`, `node scripts/ctl.mjs status` should show `server`, `proxy`, and `vite` as `RUNNING`. If the proxy or Vite port is not yet listening, wait a few seconds and retry — `dev.mjs` waits up to 60s for the server/Vite and 30s for the proxy.

### Troubleshooting

| Symptom | Cause / Fix |
|---|---|
| `java -version` reports wrong version or `java` not found | Install Temurin 17 (`https://adoptium.net`), ensure `JAVA_HOME` points to JDK 17. On macOS the `/usr/bin/java` stub fails if no JDK is registered — `scripts/lib.mjs:130` auto-resolves Homebrew paths (`/opt/homebrew/opt/openjdk@17`, `/usr/local/opt`). |
| `mvn: command not found` | Install Maven 3.9+ and add it to `PATH`. Web-only work does not require Maven. |
| `vite` not found / `npm install` errors | Run `npm --prefix web install` from the repo root; Node 20+ required. |
| Proxy fails with `MAGE_VERSION_RELEASE_INFO_MUST_BE_SAME` | Client/proxy/server version mismatch. Rebuild everything: `node scripts/build.mjs` + `node scripts/ctl.mjs restart all`. Fork version is `1.4.62` (`Mage.Common/pom.xml` parent). |
| `Can't receive server state before other data` / login fails | **Not a handshake bug.** It is a symptom of *any* failed login: `connectStart()` only fetches the server state after a successful login, so the server's error callback arrives with `serverState == null`. The usual real cause is a username longer than `maxUserNameLength` (**14**); the server says `User name may not be longer than 14 characters`. Shorten the username (`LoginScreen` caps it at 14). |
| `SESSION CALLBACK EXCEPTION - Unable to create socket` on first game after cold start | Known warm-up race. `scripts/test.mjs:107` runs `scripts/warmup.mjs` automatically; or restart `server+proxy` together (`node scripts/ctl.mjs restart all` — never restart only the proxy when the server is cold, `scripts/dev.mjs:23`). |
| `ulimit -n` warnings / many open sockets | Raise the file descriptor limit before starting: `ulimit -n 65536` (see `scripts/lib.mjs:168`). |
| Port already in use (`8787`/`8788`/`5173`/`17171`) | Another `ctl.mjs`/`dev.mjs` instance is running. `node scripts/ctl.mjs stop all` then `start all`. Fake E2E uses dedicated `8789` so it can run alongside the real proxy. |
| Types out of sync after XMage update | Regenerate: `npm --prefix web run gen-types && npm --prefix web run gen-zod`, then `npm --prefix web run gen-types:validate` / `gen-zod:validate`. |

## Tests

```bash
# Full test suite
node scripts/test.mjs all

# Individual layers
node scripts/test.mjs unit            # unit tests (vitest)
node scripts/test.mjs typecheck       # tsc -b --noEmit
node scripts/test.mjs build           # web client build
node scripts/test.mjs java            # mvn test (proxy)
node scripts/test.mjs self-test       # headless E2E against real proxy
node scripts/test.mjs e2e             # browser tests (Playwright)

# E2E: fake mode (deterministic, local fixture, no real stack)
npm run test:e2e:fake

# E2E: real mode (against server + proxy + vite)
E2E_BACKEND=real npm run test:e2e:real

# E2E by domain
npm run test:e2e:spells
npm run test:e2e:targeting
npm run test:e2e:combat
npm run test:e2e:fullflow
```

> **Note:** Fake mode (default) does not require a real stack. Real mode detects protocol drift and runs in CI/nightly.

## Documentation

- **[docs/](docs/)** — onboarding index: reading order, ports, and what each doc is authoritative for.
- **[CONTRIBUTING.md](CONTRIBUTING.md)** — how to add an event, action, type, or mechanic; enforced rules; file map.
- **[ROADMAP.md](ROADMAP.md)** — vision, current state, parity matrix and the single live list of pending work.
- **[AGENTS.md](AGENTS.md)** — development rules, commands, conventions, known bugs.
- **[Mage.Proxy/README.md](Mage.Proxy/README.md)** — full protocol reference (actions, events, serialization).

## License

This web client is a separate project from the XMage server. See [LICENSE.txt](LICENSE.txt) for details.
