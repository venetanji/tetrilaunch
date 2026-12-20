import { initializeDesktopSave } from "./lib/desktop-save";
import "./styles/app.css";
import { Game, type GameStatus } from "./game/game";
import {
  recordBayAchievements, recordClearAchievements, recordRunAchievements, reconcileAchievements,
} from "./game/achievements";
import { syncSteamAchievements } from "./lib/steam";
import { isSchoolContract } from "./game/contracts";
import { chainRungsFor, makeBaseLevel } from "./game/level";
import {
  newRun, advanceRun, levelForRun, levelForGraduation, finalRunScore, refitAfterBay, finalDraftFor,
  baysUntilRefitFor, picksForRun, standingClauses, tracksLadder, retryBreaksSeal, sealStateFor,
  quitLosesProgress, bayRetryable, retryIsWholeRun,
  buyUpgrades, bayMusic, REFIT_EVERY, RUN_LEVELS, type RunState, type SealState,
} from "./game/run";
import { addGradeTally, STEP_MS, type GradeTally } from "./game/grades";
import { CLAUSE_COUNT, clauseArmingAt, skydeckRunFor } from "./game/skydeck";
import { finalById, finalsForTier, type FinalDef, type FinalId } from "./game/finals";
import {
  hazardOffers, hazardById, isMaterialDraft, togglePick, HAZARDS,
  type HazardDef, type HazardId, type Ratchets,
} from "./game/hazards";
import { previewRows } from "./game/preview";

/** A run's ratchets with a draft's tentative picks folded in — the map the
 *  next-bay projection is drawn from, and the same map onPickHazard's confirm
 *  banks. Written once so the preview can never disagree with what confirming
 *  actually does. */
function withPicks(ratchets: Ratchets, picks: HazardId[]): Ratchets {
  const out: Ratchets = { ...ratchets };
  for (const id of picks) out[id] = (out[id] ?? 0) + 1;
  return out;
}

/** A drill's seed, derived from its topic id.
 *
 *  Fixed rather than rolled, and that is the point: a drill is a lesson, and
 *  "Try Again" has to hand back the SAME bay — the same wind, the same 7-bag
 *  deal, the same standing wall — or the player is being asked to learn from an
 *  example that changes every time they look at it. Contracts make the same
 *  promise from their own seed (contracts.ts); a drill has no generator to take
 *  one from, so it hashes its own name.
 *
 *  FNV-1a, kept inside a uint32 because every seeded generator downstream
 *  (cannon.ts's bag, game.ts's wind) does uint32 arithmetic. */
function drillSeed(id: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < id.length; i++) {
    h ^= id.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h;
}

/** The 1-based BAY the run's next standing clause arms on, or null when they
 *  are all signed (and on every ladder run, which has none).
 *
 *  A function rather than an expression at the one call site because
 *  StandingClause.from is a 0-based levelIndex and the cell that reads this
 *  prints a bay NUMBER — an off-by-one that is invisible in review and glaring
 *  in play, which is the same reason run.ts states isFinalDraft as a predicate. */
function nextClauseBay(run: RunState): number | null {
  const next = run.skydeck?.clauses.find((c) => c.from > run.levelIndex);
  return next ? next.from + 1 : null;
}

/** A run's ratchets flattened to "axis:notches" for telemetry, in ladder order
 *  so two runs with the same build produce byte-identical strings. */
function axisNotchList(ratchets: Ratchets): string[] {
  return HAZARDS
    .filter((h) => (ratchets[h.id] ?? 0) > 0)
    .map((h) => `${h.id}:${ratchets[h.id]}`);
}
import {
  MAX_TIER, clearTrack, newTiers, orderRungs, orderSize, refitShelf, stageTier, upgradeById,
  type RefitOrder, type UpgradeId, type UpgradeTiers,
} from "./game/upgrades";
import {
  INSTALLS, MARK_COUNT, buyInstall, contractClaimed, installAvailable, licenceDone,
  schoolLength, schoolProgress, schoolNextStep, schoolStepOfFlight, schoolLadder, basicsDone,
  nextFlightAfter,
  GRADUATION_FLIGHT, SCHOOL_STEPS,
  markUnlocked, recordLesson, recordSystemDrillOffer, systemDrillOffered,
  markUnlockCelebrated, nextStep, nextStepIsNew, ackNextStep,
  pendingLadderRide, pendingSkydeck, pendingUnlockMark,
  recordContractClear, recordRunEnd, safeLoadout, sealBreakOwed, sealBreakShown,
  skydeckCelebrated, skydeckOpen, tierOpenableBy, tierProgressFor, unlockAvailable, unsealedMarks,
  unlockById, TIER_CONTRACTS_REQUIRED, buySlot, slotsFor, slotPrice, uprateCost, installById, toggleMount, isMounted, SLOT_CAP,
  FREE_TIER_LIMIT, tierIncluded, rigStarted, completeOnboarding, arriveAtHub, schoolStarted, schoolRescueOwed,
  tierUnlockReady, claimTierUnlock,
  type MetaState, type TierResult,
} from "./game/meta";
import {
  dailySeed, levelForContract, contractBed, variantSpec,
  availableContracts, canStartContract, claimedContractsOnDay, FREE_DAILY_CONTRACTS,
  SKYDECK_CONTRACT_TIER, isSkydeckBoard, schoolBoard,
  type Contract, type ContractBed, type ContractVariant,
} from "./game/contracts";
import {
  GUIDE_TOPICS, topicById, topicsIn, drillUnlocked, type ChapterId, type GuideTopic,
} from "./game/guide";
import { DRILLS, levelForDrill } from "./game/drills";
import {
  LESSON_COUNT, REVEAL, lessonAt, lessonHasEconomy, lessonSeed, levelForLesson,
  graduationSeed, type Lesson,
} from "./game/school";
import { SANDBOX } from "./lib/sandbox";
import { DEV_TAP_WINDOW_MS, TapStreak } from "./lib/devmode";
import { applyCheat, cheatRowHTML } from "./lib/sandbox-cheats";
import {
  applySandboxMaterials, bumpSandboxRatchet, finalFitsTier, maxedTiers, newSandbox,
  ratchetTotal, sandboxAxes, sandboxRunFor, SANDBOX_FINAL_BAY,
  type SandboxMaterial, type SandboxState,
} from "./game/sandbox";
import { sandboxContract, sandboxScreen } from "./ui/sandbox-screen";
import { Pulse, pulseMode } from "./game/pulse";
import { dprQueries, render, renderScale, scanlineMetrics } from "./game/render";
import { CHUTE_ROOF_BASE_Y, setChuteRoofY } from "./game/chute";
import { CELL, WALL_INNER, WORLD } from "./game/engine";
import { shipmentAura, shipmentColor, type Material } from "./game/theme";
import { AttractDemo, MENU_BAY, PREVIEW_BAY } from "./game/attract";
import * as telemetry from "./lib/telemetry";
import {
  computeLayout,
  getRailSlots,
  RAIL_GAP,
  RAIL_SLOTS_BASE,
  railSlotsFor,
  readingOf,
  setRailSlots,
  sizeChanged,
  viewportChanged,
  type ViewportReading,
} from "./game/layout";

import { InputController } from "./game/input";
import { MIN_FIRE_RATIO } from "./game/cannon";
import {
  isPauseKey, isShortcutChord, padFamilyFromId, profileForPointer, resetKeyBindings,
  resetPadBindings, setFullscreenKeys, setKeyBinding, setPadBinding, setPadFamily,
  type BindableAction, type InputProfile, type PadFamily,
} from "./game/bindings";
import { GamepadPoller } from "./game/gamepad";
import { setRailSide } from "./game/layout";
import { beltPieceHTML, beltBombHTML, beltSealedHTML, formatMMSS } from "./ui/components";
import {
  armActivate, armRelease, DISARMED, focusInitial, focusOn, focusTargets, moveFocus,
  PAD_BACK, PAD_CONFIRM, PAD_CONTROLS, PAD_NAV, pickInView, type ArmState,
  // F7: the inert seal both question panels take over their sibling.
  sealBehindScrim,
} from "./ui/padnav";
import { captureScroll, centreScroll, restoreScroll } from "./ui/scrollkeep";
import * as S from "./ui/screens";
import {
  BOARD_SANDBOX, BOARD_SKYDECK, BoardCache, boardDayForView, boardForView, DAY_NONE,
  fetchLeaderboard, isLadderBoard, submitScore, type ScoreEntry,
  type BoardDay, type BoardId, type BoardView,
} from "./lib/api";
import { compactorSpeedFor } from "./game/compactor";
import {
  loadSettings, saveSettings, loadName, saveName, loadBest, saveBest,
  loadMeta, saveMeta, loadBaysPlayed, bumpBaysPlayed, type Settings,
} from "./lib/store";
import {
  lockLandscape, isPortrait, isNative, isDesktop, tapHaptic, successHaptic, impactHaptic,
  readyHaptic, hapticsSupported,
  autoEnterFullscreenForRun, toggleFullscreen, isFullscreen, fullscreenSupported,
  fullscreenButtonShown, shellFullscreenKeys, applySafeAreaInsets, purgeNativeServiceWorker,
} from "./lib/platform";
import {
  initPurchases, purchasesReady, isUnlimited, onUnlimitedChange,
  presentPaywall, restorePurchases, identifyPurchasesUser, resetPurchasesUser,
} from "./lib/purchases";
import {
  accountLabel, appUserId, appUserIdFor, authState, deleteAccount, initAuth, isUserCancelled,
  onAuthChange,
  // F6: the retry the account screen's "Sign-in couldn't start" face offers.
  retryAuthInit,
  signIn, signOut, type AuthState,
} from "./lib/auth";
import {
  audioDiagnostics,
  unlockAudio, setAudioEnabled, playFx, playImpact, playLineClear, playBondBreak,
  playExplosion, playUiClick, playUiConfirm, playTimeTick, playCompactorStroke,
  startHoldCharge, stopHoldCharge, restoreBed, setWind, stopWind,
  playIncinerate, playCushionAbsorb, playRackMove,
  suspendMidBayStinger, resumeMidBayStinger, resetBayAudio,
  playMusic, playStinger, stopStinger, setCongestion, suspendAudio, resumeAudio, musicLevel,
  musicTapLive,
} from "./lib/audio";

type AppState =
  // "menu" is the streamlined front door (screens.ts's menuScreen); "tiers" is
  // the intermediate tier hub Play opens (tierHubScreen) — the tower, the recap,
  // Contracts and the Workshop. The double-gameplay UX split the old one-screen
  // menu into these two.
  | "splash" | "menu" | "tiers" | "tutorial-offer" | "howto" | "settings" | "account" | "account-delete"
  | "controls" | "leaderboard" | "workshop"
  | "playing" | "bayclear" | "refit" | "draft" | "paused" | "won" | "lost"
  | "contracts" | "contract-end" | "coach-fail" | "lesson-end" | "sys-drill-offer"
  // THE SHORTFALL CARD (screens.ts's salvageShortModal) — the Workshop's
  // answer to a price the player cannot pay, drawn over the shop exactly as
  // the drill offer is. A state for the same reason: the shop is re-rendered
  // under it, and the escape/back map has to know what "back" closes.
  | "ws-short"
  // THE FULL GAME PREVIEW (screens.ts's previewScreen) — the sheet that opens
  // where every "Buy Full Game" used to open the store's own. A state rather
  // than a modal over whatever asked for it, because it is reachable from the
  // menu, from Settings and from a tower floor, it runs a live physics demo of
  // its own, and it has to hand the player back to whichever of those they came
  // from (previewReturn).
  | "preview"
  // The one-time seal-break notice (screens.ts's sealBreakModal). Its own
  // state rather than a flag on "paused" or "lost" because it is reachable
  // from BOTH of those and has to know which one to hand back — and because
  // the game loop's gate is `state === "playing"`, so a state of its own is
  // also what freezes the bay behind it.
  | "seal-break"
  // A guide drill's result card (game/drills.ts). Its own state rather than a
  // flag on "contract-end": the two settle different things, and sharing a
  // state would mean every branch in that card asking which mode it is in.
  | "drill-end"
  // The GRADUATION FLIGHT's two ends (meta.ts's schoolLadder, step 10). Its own
  // pair rather than "bayclear"/"lost" with a flag, for the reason "drill-end"
  // gives: both of those settle a RUN — one advances a levelIndex into a refit
  // or a draft, the other files a score, ticks a tier and prices a seal — and
  // this bay is not one. Sharing either would mean every branch of the run's
  // bookkeeping asking whether it is really a run.
  | "exam-clear" | "exam-fail"
  // Developer sandbox. Present in the union unconditionally — a state name is
  // free, and a conditional type would mean every switch below needed a second
  // shape. Reaching it is what is gated (see SANDBOX).
  | "sandbox";

/** The states in which a Deep Run is being flown, or has just ended and is
 *  still on screen. `this.run` is NOT cleared on the way back to the menu (only
 *  starting a Contract nulls it), so "is there a run object" is not the same
 *  question as "is a run on screen" — which matters to boardTier, since a run
 *  that completed its tier leaves meta.mark one ahead of run.mark. */
const RUN_STATES: ReadonlySet<AppState> = new Set<AppState>([
  "playing", "bayclear", "refit", "draft", "paused", "won", "lost",
]);

const STEP = 1000 / 60;
/** Most physics steps one rendered frame may run to catch the simulation up
 *  to wall-clock time — see the loop() accumulator for why this is capped.
 *
 *  2, down from 4: profiled at a full bay (OnePlus 12, 2026-08-09), one step
 *  costs ~7.6ms, so a 4-step frame is ~30ms of physics before a pixel is
 *  drawn — deep enough that the catch-up itself keeps missing vsync and the
 *  loop LATCHES in multi-step frames until the pile shrinks. At 2 the worst
 *  frame owes ~15ms of physics: a device that falls behind dilates time a
 *  little sooner, but its frames stay short enough to recover next vsync,
 *  which reads as smooth-but-briefly-slow instead of stuttering. */
const MAX_CATCHUP_STEPS = 2;

/* ---------------------------------------------------------------------------
 * THE DIMENSION WATCHDOG — re-solve on disagreement, not on notification.
 *
 * Reported from the first real iOS device test (iPhone X, iOS 16.7, WKWebView
 * via Capacitor): "the missing ui elements have fallen below the visible
 * screen, below the hud". The field itself looked right.
 *
 * That asymmetry is the whole diagnosis. Two consumers read the solver, and
 * they read it on different clocks:
 *
 *   - the CANVAS re-derives its viewport EVERY FRAME, from live
 *     window.innerWidth/innerHeight (loop() -> render() -> computeViewport ->
 *     computeLayout), so it is self-healing by construction;
 *   - the DOM chrome reads --field-* / --gutter-* / --rail-btn / data-layout,
 *     and onResize is the only thing in this file that writes them.
 *
 * So a solve made against a stale viewport leaves the game looking correct
 * while every DOM-anchored element stays parked where the stale numbers put
 * it. And there is a stale reading to be had at boot: lockLandscape() is
 * asynchronous and nothing waited on it, so between "the WebView came up
 * portrait-sized" and "iOS finished the forced rotation" the app's picture of
 * the viewport is whatever the last event it happened to receive said. Solve
 * 375x812 (or any half-rotated intermediate: 812 wide by a not-yet-shrunk
 * height) and computeLayout takes the "tall" branch, reserving a bottom band
 * BELOW the real screen bottom. That is the reported symptom exactly.
 *
 * The old defence was three settle re-measures — visualViewport's resize plus
 * timers at 250ms and 1000ms — which is a bet on iOS firing an event, or on
 * the rotation finishing inside a second on a cold first launch. Both are bets
 * this side of the device cannot verify.
 *
 * The watchdog replaces the bet with a comparison. computeLayout is pure, so
 * the published layout is stale exactly when a fresh reading of its six inputs
 * disagrees with the reading it was made from (game/layout.ts's
 * viewportChanged). Checking that costs nothing and needs no event to fire.
 * Two clocks share the work, split by what each reading costs:
 *
 *   - w/h alone, EVERY FRAME, forever. loop() already reads both numbers to
 *     hand them to render(); comparing them against the last solve is two
 *     subtractions on top of that. This is the belt.
 *   - w/h AND the insets, on an interval, in bursts. Insets need a mounted
 *     probe and a getComputedStyle (lib/platform's applySafeAreaInsets), which
 *     is a forced style recalc — cheap at 5Hz, not something to do at 60. This
 *     is the suspenders, and it is what catches the cousin bug the settle
 *     timers were written for: insets that arrive late at a size that never
 *     changed.
 * ------------------------------------------------------------------------- */

/** How often an armed watchdog re-reads the viewport INCLUDING its insets. */
const WATCHDOG_TICK_MS = 200;
/** How long the boot burst stays armed. Ten seconds is chosen against the
 *  failure it covers rather than against a typical boot: a cold first launch
 *  that is still rotating past the old 1000ms settle timer is by definition a
 *  slow one, and the cost of being wrong in this direction is 50 style
 *  recalcs on a screen the player is still reading the splash on. */
const WATCHDOG_BOOT_MS = 10_000;
/** ...and how long a resume gets. Shorter because the app is already solved
 *  correctly for SOME size here; what this covers is iOS handing the WebView
 *  back at a different one (a call banner, Control Centre, the app switcher,
 *  a Split View resize on iPad) without a resize event the page believes. */
const WATCHDOG_RESUME_MS = 3_000;
/** A beat after lockLandscape() resolves, because the promise resolving is the
 *  OS ACCEPTING the lock, not the rotation being over — the interface
 *  animation is still running, and a measurement taken mid-animation reads an
 *  intermediate box. The watchdog would catch the settled size on its next
 *  tick anyway; this just gets there first, in one frame instead of five. */
const LOCK_SETTLE_MS = 400;
/** How long the menu's subtitle carries "store unavailable" after a tap on a
 *  paywalled floor before the parked floor's line comes back. */
const STORE_NOTE_MS = 2600;

/**
 * States whose overlay covers the canvas outright, so the field behind it is
 * not worth drawing — see the loop()'s render gate.
 *
 * Membership is a fact about the MARKUP, not a preference: every screen listed
 * here renders a `.screen.neon-backdrop` (ui/screens.ts), which is
 * `position: absolute; inset: 0` over a background that bottoms out at an
 * opaque `var(--bg)` (styles/tokens.css). Nothing behind one of them reaches a
 * pixel.
 *
 * The modal states are deliberately NOT here. `.modal-scrim` is
 * `rgba(4,4,10,0.72)` over a `backdrop-filter: blur(4px)` (styles/app.css), so
 * the bay really is visible through a pause card, a draft or a run-end panel,
 * and skipping the draw there would empty the canvas behind them.
 */
const COVERS_CANVAS = new Set<AppState>([
  "splash", "menu", "howto", "settings", "controls",
  // The preview sheet is a full-bleed `.screen` like the rest of this list —
  // and it runs a physics world of its own, so drawing the app's field behind
  // one that nothing can see through would be two simulations painting for one
  // viewer.
  "leaderboard", "workshop", "contracts", "sandbox", "preview",
  // THE HUB AND ITS DOOR, and they are the reason the docstring above now has
  // a pin behind it (sim/systems.ts). The double-gameplay split added both
  // states and neither was added here, so for a release the set was a
  // statement about 1.0.5's markup: `tierHubScreen` and `tutorialOfferModal`
  // each render the same `.screen.neon-backdrop` every other entry does, and
  // both were drawing a full bay underneath it.
  //
  // MEASURED by the 1.0.6 render lane in the real app (1280x720 at dpr 2,
  // drawImage counted on the 2D prototype, 150 rAF frames per state):
  // `tiers` and `tutorial-offer` both
  // 37.2 drawImage per frame and an rAF p95 of 50.0ms, against 0 and 16.7 for
  // `workshop` / `contracts` / `leaderboard` / `settings`. 37.2 is the
  // EMPTY-BAY floor — the shots landed no cubes — and a real pile adds a stamp
  // per cube, which sim/renderperf puts at a p95 of 63.8ms with every frame
  // over budget. `this.game` is never nulled and toHub() is both the
  // quit-from-bay door and the end cards' door, so the hub is normally entered
  // with a full pile in memory: the worst case is the common one.
  "tiers", "tutorial-offer",
  // THE ACCOUNT PANEL, pre-existing and the same fact: accountScreen is a
  // `.screen.neon-backdrop` too, and the deletion notice renders that screen
  // with a scrim on top of it — a scrim being translucent does not matter
  // when what it is translucent OVER is opaque. The same lane measured both
  // at the same 37.2 drawImage per frame.
  "account", "account-delete",
  // …AND THE TWO QUESTIONS ASKED OVER THE SHOP, on that same rule: both
  // render `workshopScreen` (already in this list) and append a scrim, so the
  // opaque shelf is still what every pixel behind the card resolves to. These
  // are the states a player reads a price on, which is not a moment to be
  // spending 22ms a frame on an invisible bay.
  "ws-short", "sys-drill-offer",
]);

/** How long the misfire guide stays up. One pass of the corrective animation
 *  (app.css's --hint-correct-dur) plus a beat to read the end pose. The
 *  onboarding loop runs 3400ms and repeats forever, which is right for an
 *  invitation and wrong for an answer to something the player just did. */
const MISFIRE_GUIDE_MS = 1750;
/** Matches --hint-show-dur (tokens.css's --dur-slow), the hint's own fade. */
const MISFIRE_GUIDE_FADE_MS = 260;
/** Quiet window between guides. A player fumbling repeatedly is fighting their
 *  grip, not failing to understand the gesture; replaying the lesson on every
 *  one of those turns an explanation into nagging. The sound still fires each
 *  time — that is the part that says "nothing was launched". */
const MISFIRE_GUIDE_MIN_GAP_MS = 4000;
/** Where the crest's heat ramp rests when there is no soundtrack to read —
 *  before the first gesture, with Web Audio missing, with music off, and under
 *  prefers-reduced-motion. MUST match app.css's own --crest-heat default: this
 *  is the value the follower converges on when the tap is dead, and if the two
 *  disagree the ring lurches the moment the first frame writes the property. */
const CREST_HEAT_REST = 0.45;


/**
 * How long the bonus bed keeps the menu after the car has landed.
 *
 * The ride is 3.0–4.8s (screens.ts's towerCelebrationMs), and cutting a piece
 * of music off at four seconds does not play it — it plays its first bar and
 * then apologises, which is worse than never starting it. So the bed outlives
 * the animation by a phrase and only then crossfades back to the lounge, which
 * is the shape the audio module is built for: playMusic loops beds and fades
 * between them (lib/audio.ts), it has no notion of a track ENDING, and the
 * one thing it does have that ends by itself — a stinger — reads from
 * audio/stingers and would mean moving the file out from under the Contract
 * roll that still needs it there.
 *
 * 6s, so the whole cue is 9–11s: long enough to be a piece of music, short
 * enough that a player who walks away from the menu does not come back to a
 * second soundtrack running under the home screen.
 */
const UNLOCK_MUSIC_TAIL_MS = 6000;

/** How long the destination panel stays flagged as just-arrived (app.css's
 *  `.base-bay.is-landed`).
 *
 *  620ms is two of the tower's own 300ms beats plus the frame that starts them
 *  — the same figure the locked-floor shake is dropped on, because the two are
 *  the same building answering the same tap and a panel still lit after the
 *  floor had finished shaking would read as a second event. Under
 *  prefers-reduced-motion nothing pulses and this is simply how long the panel
 *  holds the lit border, which is the whole reason the class comes off on a
 *  timer rather than on animationend. */
const BAY_LAND_MS = 620;

/** How long a pointer must stay pressed on a Bond Breaker trigger before the
 *  charge is actually spent (see startHold).
 *
 *  A Bond Breaker is the run's rarest consumable — one stock granted once for
 *  the whole ten-bay run, not a per-bay refill (run.ts's bondChargesFor) — and
 *  both of its triggers sit on the same glass a thumb is already dragging the
 *  slingshot across. A tap was enough to spend one, so a graze was too: a
 *  finger reaching for ⟲ and missing, or a hand resting on the bezel, could
 *  burn the charge the player was saving for bay 9. This is the same accident
 *  input.ts's MIN_FIRE_RATIO gate exists for, answered the same way — the
 *  press has to say it meant it.
 *
 *  1000ms is long enough that no graze survives it and short enough that a
 *  deliberate press does not feel like a wait. Published to CSS as
 *  `--bond-hold` when the hold starts, so the charge meter on the button and
 *  the timer that spends the charge are the same number and cannot drift. */
/** The presses that SPEND a currency, and therefore answer with the till from
 *  their own handlers instead of the generic press blip — see actionFeedback.
 *  Kept as action ids rather than a class because spending is a fact about what
 *  the button DOES, and a `.btn--primary` that happens to be styled that way is
 *  a fact about how it looks. */
const SPEND_ACTIONS = new Set(["buy-unlock", "buy-install", "buy-slot", "refit-done"]);

/**
 * How long a press has to survive before the charge cue starts.
 *
 * The ⏸ button does DOUBLE DUTY — a tap pauses, a hold restarts the bay — and
 * so does Bond Breaker's trigger. Both call startHold on pointerdown, because
 * the meter has to begin filling immediately for the gesture to feel counted.
 * Sounding the charge there too meant every ordinary TAP fired a rising cue for
 * a hold the player was never making.
 *
 * So the meter starts at once and the SOUND waits. 150ms rather than the 100 it
 * was first pitched at: a deliberate tap runs about 50-100ms, and a threshold
 * sitting on top of that range still catches the slow ones. The press is not
 * left silent in the meantime — tapHaptic fires immediately, and the tap's own
 * click feedback follows — so this delays a cue, not the confirmation.
 *
 * Its cost is paid back in the sample: holdCharge is pinned to end on its
 * climax at BOND_HOLD_MS, so its window is shortened by exactly this much (see
 * its OVERRIDES entry) and the peak still lands when the hold completes.
 */
const HOLD_CUE_DELAY_MS = 150;

const BOND_HOLD_MS = 1000;

/**
 * How far ahead of full advance the press cue STARTS, so the crush and the
 * sound are one event.
 *
 * Measured off the shipped sample: compactorStroke ramps in over ~0.12s, is
 * within 2dB of its maximum from 0.20, and holds that until ~0.60 before
 * decaying. The arithmetic peak is at 0.44 — and setting the lead to exactly
 * that was reported as still landing LATE.
 *
 * Which is the lesson in this number. The sample is a PLATEAU, not a spike, and
 * for a sustained sound the moment the ear assigns to it is not its numerical
 * maximum: the body has to be established BEFORE the visual event for the two
 * to fuse, because the eye takes the bar hitting the stop as instantaneous
 * while the ear is still integrating a hiss that has been running for 440ms.
 * Aligning the max to the stop therefore puts most of the sound after it.
 *
 * Tuned by ear across four passes — 440, 560, 760, 910 — and where it settled
 * says what this sample actually is. The shipped file is 880ms long, so at 910
 * the sound RUNS OUT about 30ms before the bar reaches the stop: the plateau
 * covers the approach, and what lands on the crush is the end of the decay.
 * This take is a hiss of hydraulics building and running out, and the bay wants
 * it to FINISH on the press rather than to peak on it.
 *
 * That also makes 910 the practical edge. Push the lead past the sample's own
 * 880ms length by any real margin and the cue stops overlapping the event
 * altogether — there would be audible silence between the sound ending and the
 * bar landing, which reads as two things rather than one. If it still wants to
 * be earlier than this, the answer is a longer or slower-building master, not a
 * bigger number here.
 *
 * And the number is a property of THIS master, not of the machine. Regenerate
 * compactorStroke and re-tune from scratch; do not carry 910 over. Each 40ms is
 * one bucket of the measured envelope, which is the unit to nudge it in.
 */
const COMPACTOR_CUE_LEAD_MS = 910;
/** How far a held thumb may wander outside its trigger before the hold is read
 *  as "moved off it" and cancelled. A press on a rail button is made with the
 *  fat part of a thumb and wobbles by a few px while it sits there; sliding
 *  deliberately away is the escape hatch, and 24px (~4mm) separates the two. */
const BOND_HOLD_SLOP = 24;
/** How long after a COMPLETED hold a click on the same button still counts as
 *  that hold's own release rather than a fresh tap (see holdFiredAt).
 *
 *  The synthesized click follows its pointerup within a frame here —
 *  index.html's viewport is `width=device-width, user-scalable=no` and app.css
 *  sets `touch-action: none` on body, which is exactly what retires mobile
 *  Chrome's legacy 300ms tap delay — so the window only has to outlast one
 *  frame; 400ms leaves that whole retired delay as headroom. It cannot eat a
 *  deliberate second press: startPauseHold zeroes the stamp on every new
 *  press, so the window only ever covers the press that fired. */
const HOLD_CLICK_MS = 400;
/** How long after the profile flips to gamepad a UI press still reads as the
 *  press that CAUSED the flip (see onPadUiButton). The real gap is one poll
 *  tick — sub-millisecond — so this only has to be comfortably above that and
 *  comfortably below any deliberate second press. */
const PAD_WAKE_MS = 50;

/** Whether a button sits inside something that actually scrolls, so a touch
 *  press on it is ambiguous — it may be the first millimetre of a scroll, not
 *  a press at all (see pressFeedback). Walks ancestors and tests REAL
 *  scrollability rather than `closest("[data-scroll]")`, because app.css also
 *  hands drags to scrollers that never opted into the attribute (`.modal`,
 *  `.draft__body`, the horizontal `.pl-mods` and `.guide__tabs`) — and a new
 *  scroller should not be able to reintroduce the scrolled-shelf blip by
 *  forgetting an attribute. Runs once per touch press over a handful of
 *  ancestors, so the getComputedStyle cost is not worth caching. */
function inScroller(el: HTMLElement): boolean {
  for (let n: HTMLElement | null = el; n && n !== document.body; n = n.parentElement) {
    const s = getComputedStyle(n);
    const yes = (o: string) => o === "auto" || o === "scroll";
    if (yes(s.overflowY) && n.scrollHeight > n.clientHeight) return true;
    if (yes(s.overflowX) && n.scrollWidth > n.clientWidth) return true;
  }
  return false;
}

/**
 * The screens the pad's Controls shortcut (padnav.ts's PAD_CONTROLS) may be
 * pressed on, each mapped to the `data-action` that returns to it — which is
 * also what the Controls screen renders on its own Back and Done, so the
 * shortcut is a round trip: press it on the Workshop, press B, and the
 * Workshop is what comes back.
 *
 * A LIST, not "anywhere", and the line it draws is padBackTarget's. Every
 * screen here is an out-of-run menu that can be re-entered exactly as it was
 * left — the tower, the guide, the boards, the shops, the Tier S bench (whose
 * configuration lives on the app, not in its markup). The states that are
 * absent are absent for the same reason they have no B: a draft and a refit
 * are the run's mandatory commitment screens, and the end modals are a choice
 * between exits. Leaving one of those for a settings screen is not a
 * shortcut, it is a decision made on the player's behalf — and there would be
 * nothing to click on the way back.
 *
 * "playing" is not here either, and could not be: the shortcut is consulted
 * only outside play (onPadUiButton's playing arm refuses everything but the
 * coach card), because a bay in flight is not a thing to walk away from
 * mid-shot. "paused" is the deliberate near-miss — the pause modal is a live
 * bay held still and has no door that re-opens it, so the card points at
 * Settings → Controls instead (pauseKeysHTML's note) and a pad player who
 * wants the screen mid-run quits to the menu and presses the button there.
 *
 * THE TOWER IS THE HUB, and the sentence above said so for a release while
 * this table did not. The double-gameplay split moved the building off the
 * front door onto a screen of its own ("tiers"), and the list kept the front
 * door alone — so the shortcut was dead on the screen a pad player lands on
 * after every Play press and every quit-from-bay, the one screen in the app
 * they sit on between runs. Under 1.0.5 that screen WAS `menu` and the
 * shortcut worked; this is the split's omission rather than a decision, and
 * it lands squarely on the platform the fixed nav buttons were written for.
 */
const PAD_CONTROLS_DOORS: Partial<Record<AppState, S.ControlsDoor>> = {
  menu: "menu",
  tiers: "tiers",
  howto: "howto",
  settings: "settings",
  leaderboard: "leaderboard",
  workshop: "workshop",
  contracts: "contracts",
  sandbox: "sandbox",
};

/**
 * THE AUDIO KNOCK — a permanent tester affordance, not a temporary hack.
 *
 * lib/audio.ts reports every way its effects path can fail, on the console, in
 * production builds, deliberately (its warnOnce note). None of that has ever
 * been read: the phone the audio bugs live on is an iPhone, and reaching a
 * WKWebView console means Safari's Web Inspector, which means a Mac, which the
 * owner of that phone does not have. A diagnostic nobody can open is a
 * diagnostic that does not exist, so this hands the same snapshot to the only
 * output every device has — its screen.
 *
 * Four flips of the SOUND toggle (off, on, off, on) inside AUDIO_KNOCK_MS. The
 * choice of gesture is not arbitrary:
 *
 *  - it is on the SETTINGS screen, which no one reaches mid-run and which
 *    already exists on every platform;
 *  - it is the toggle the diagnostic is ABOUT, so the tester is already there
 *    when they think to ask;
 *  - it is idempotent in even numbers: the knock leaves Sound exactly as it
 *    was found, so a player who fidgets with the switch has changed nothing
 *    and dismisses a panel;
 *  - it needs no new control, no new string to translate, and nothing in
 *    screens.ts or app.css — the overlay below builds and removes itself.
 *
 * Kept after the device bug is closed, on purpose. The next audio report from
 * a phone will arrive with the same three words ("no sound effects") and the
 * same absent console, and this is the difference between a week of guesses
 * and one screenshot.
 */
const AUDIO_KNOCK_FLIPS = 4;
const AUDIO_KNOCK_MS = 2000;

class App {
  private pulse?: Pulse;
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private overlay: HTMLElement;
  private guard: HTMLElement;
  /** Global keyboard and pad listeners outlive DOM inertness during save failures. */
  private saveQuiesced = false;

  private state: AppState = "splash";
  private auth: AuthState = authState();
  private offAuthChange: (() => void) | null = null;
  /** Developer sandbox settings. Constructed unconditionally (it is a plain
   *  object) but only ever READ behind SANDBOX — see lib/sandbox.ts. */
  private sandbox: SandboxState = newSandbox();
  private game: Game | null = null;
  /** The self-playing demo on the main menu (game/attract.ts). Owns its own
   *  Game, canvas and rAF loop, and only exists while the menu is up — see
   *  syncAttract. */
  private attract = new AttractDemo();
  /** Which floor the menu's tier tower has its car parked on — the Mark the
   *  next Deep Run flies, or screens.ts's SKYDECK_TIER.
   *
   *  Session state, not saved: it exists so a player can drop back down the
   *  ladder for a practice run, and the thing they want on the NEXT launch is
   *  the exam again. Null until the menu is first drawn, and re-clamped every
   *  time it is (see towerState) — the unlocked Mark moves under it whenever a
   *  tier completes, and a car parked on a floor that has since become the
   *  wrong one is worse than one that quietly went back to the top. */
  private pickedTier: number | null = null;
  /** The value of `meta.mark` that `pickedTier` was chosen against.
   *
   *  A pick is session state layered ON TOP of a ladder position, so when the
   *  ladder itself moves the pick belongs to a screen that no longer exists.
   *  Compared against `meta.mark` rather than against `markUnlocked`, because
   *  `mark` is the one number a tier completion actually moves and BOTH of the
   *  tower's gates derive from it — the unlocked Mark (`mark + 1`, saturating)
   *  and the Skydeck (`mark >= MARK_COUNT`). Keying on the derived unlock
   *  would miss the completion that opens the Skydeck, which is the single
   *  most significant one on the ladder. */
  private pickedAtMark: number | null = null;
  /** Set while the car is between floors. The Deep Run button is re-plated on
   *  ARRIVAL rather than on the tap, so the plate and the shaft never disagree
   *  about which floor is being described mid-flight. */
  private towerTravel: number | null = null;
  /** Clears the locked-floor shake. Held so a rapid second tap restarts it
   *  rather than being cut short by the first tap's timer. */
  private denyTimer = 0;
  /** The locked Unlock button's answer (onClick's "claim-tier"): the hub's owed
   *  halves wear `is-blink` for a beat. Its own clock rather than denyTimer's
   *  because the two can overlap — a tap on a locked floor and a press on the
   *  locked Unlock are different refusals on the same screen, and one clearing
   *  the other's class early would cut a shake or a blink short. */
  private blinkTimer = 0;
  /** noteStoreUnavailable's restore. Its own clock rather than denyTimer's:
   *  620ms is a shake, not a reading speed. */
  private storeNoteTimer = 0;
  /** Clears the destination panel's arrival flash. A timer rather than
   *  animationend for the same reason the shake's is one: under
   *  prefers-reduced-motion there is no animation, and the panel would stay
   *  lit forever. */
  private bayLandTimer = 0;
  /** The screen the seal-break notice was opened from, and the one "Keep the
   *  seal" hands back (see requestBayRetry). Only ever one of the two the
   *  panel can be reached from, so it is typed as those two rather than as an
   *  AppState — a notice that could return to the menu would be a way out of a
   *  live run with no run end filed. */
  private sealBreakBack: "paused" | "lost" = "paused";
  /** Whether the seal panel currently up is the LONG first-time explainer
   *  (screens.ts's sealBreakModal `explain`).
   *
   *  Held rather than re-derived at render time, and that is load-bearing:
   *  requestBayRetry burns the watermark on show, so by the time renderOverlay
   *  runs `sealBreakOwed` is already false and asking it again would draw the
   *  short panel on the one occasion the long one is owed. */
  private sealBreakExplain = false;
  /**
   * THE PURCHASE THE ACCOUNT SCREEN INTERRUPTED, and the screen it interrupted.
   *
   * The web tier-3 gate sends a signed-out player to the account screen before
   * the paywall (onPaywall) — "accounts-before-purchase", because a purchase
   * should land on a durable identity rather than on an anonymous customer that
   * a cleared browser takes with it. That routing used to END there: the player
   * signed in and was left standing on the account screen, with nothing saying
   * the thing they actually pressed was still waiting, and had to walk back and
   * press it again.
   *
   * Non-null means "this visit to the account screen is an interrupted
   * purchase, and this is where it was interrupted". Consumed by
   * onAccountSignIn on success — the same field is the flag and the
   * destination, on the sealBreakBack pattern above. An AppState here rather
   * than a hardcoded "menu": the gate also fires from the settings store row
   * and from the run-end card's Play again (startGame), and the honest resume
   * is the screen the player was actually on.
   *
   * SET BEFORE setState("account"), which is what makes the clear in setState
   * below correct: every exit from the account screen is a setState to some
   * other state, so a pending destination cannot outlive the visit that armed
   * it — a Back out to Settings and a later trip through Settings → Player
   * Account is a plain sign-in, not a resumed purchase.
   */
  private paywallReturn: AppState | null = null;
  /** Where "Not now" (and B, and Escape) hand the player back from the Full
   *  Game preview. Written by offerFullGame from the state the offer was made
   *  on, for the reason paywallReturn above is an AppState rather than "menu":
   *  the sheet is offered from the menu chip, the Settings row, a paywalled
   *  tower floor and the Contracts cap, and the honest answer to "not now" is
   *  the screen the player was actually reading. */
  private previewReturn: AppState = "menu";
  /** The preview sheet's own status line (screens.ts's PreviewOpts.note).
   *
   *  ONE LINE, AND ONLY THE STORE'S: presentPaywall returns silently while the
   *  SDK is unconfigured, so a primary pressed against no store answered with
   *  nothing at all. The tower already refuses that case in words rather than
   *  in silence (noteStoreUnavailable); this is the same refusal, printed on
   *  the button the player actually pressed. Cleared on every entry to the
   *  sheet, so a previous visit's refusal is never the first thing on it. */
  private previewNote: string | null = null;
  /** The account screen's failure line (screens.ts's StoreState.account.error).
   *  Set by a deletion that did not complete, cleared on every exit from the
   *  screen — the next visit starts clean, and a retry starts by leaving for
   *  the notice. */
  private accountError: string | null = null;
  /** A provider sheet is up. One sheet at a time: the tapped button is also
   *  disabled, but a second tap can land in the frame before the attribute
   *  does, and two Google sheets stacked is what it opened. */
  private accountBusy = false;
  /**
   * The RevenueCat identify started by the last auth change (see onAuthChange).
   *
   * Held so the resumed purchase can WAIT for it. `identifyPurchasesUser` is
   * what moves the SDK off the anonymous customer and onto `${provider}:${sub}`
   * (lib/purchases.ts), and it is async: presenting the paywall the instant
   * sign-in resolves would race it, and a purchase that won the race would be
   * filed against exactly the identity this whole route exists to establish
   * first. It never rejects (it logs and returns), so awaiting it is safe
   * without a catch of its own.
   */
  private identifying: Promise<unknown> = Promise.resolve();
  /** The pause card's Quit, mid-arming (ui/padnav.ts's arm machine): whether
   *  the first activation has landed, and whether it has been released yet.
   *  A second, DISTINCT press is what ends the run — see requestQuitRun.
   *
   *  Reset on the way out of "paused" (setState), which is what keeps the arm
   *  and the warning that explains it on screen together. */
  private quitArm: ArmState = DISARMED;
  /** Removes the one-shot release listeners armQuitRelease installed, or null
   *  when none are pending. Held so a re-arm cannot leave a second set behind. */
  private quitReleaseOff: (() => void) | null = null;
  /** Consecutive taps on the tower's headhouse beacon — the Tier S gesture
   *  (lib/devmode.ts). Held on the app rather than in the DOM because the
   *  menu's markup is rewritten wholesale by renderOverlay, and a counter
   *  that reset every time the store entitlement resolved would be a gesture
   *  nobody could complete. */
  private beaconTaps = new TapStreak();
  /** Clears the beacon's lit state when a streak lapses. */
  private beaconTimer = 0;
  private input: InputController;
  private settings: Settings = loadSettings();

  /** The current roguelite run (seed, level index, carried surplus, drafted
   *  mods). Null only before the first "Play" — startGame() creates it. */
  private run: RunState | null = null;
  /** The difficulty axes on offer in the between-bay draft (hazards.ts). */
  private pendingOffers: HazardDef[] = [];
  /** Axes taken at THIS draft, before it closes. Mark 10 asks for two, so a
   *  pick is banked here rather than applied straight to the run — otherwise
   *  the first pick would re-render the modal with the second offer already
   *  ratcheted, and a player who changed their mind mid-draft could not tell
   *  which half of the choice had landed. */
  private pendingPicks: HazardId[] = [];
  /** The two Final Inspection clauses on offer at the run's LAST draft
   *  (finals.ts), or empty at every other draft. Non-empty is what puts the
   *  draft into inspection mode — the two drafts share a state and a modal
   *  shell but not a hand, and a single flag would have to agree with the hand
   *  it describes. */
  private pendingFinals: FinalDef[] = [];
  /** The clause SELECTED at the inspection and not yet accepted. One id, never
   *  a list: the two clauses are mutually exclusive readings of the same
   *  inspection, so the hand is exactly one at every Tier — including the
   *  capstone, where the ordinary draft asks for two notches. */
  private pendingFinal: FinalId | null = null;
  /** Tiers STAGED at the refit stop and not yet paid for (upgrades.ts's
   *  RefitOrder). Nothing here has touched RunState.tiers or spent a point of
   *  scrap: Undock is the single commit (run.ts's buyUpgrades), which is what
   *  lets the yard redraw the next bay's projected numbers under a whole build
   *  before the player buys any of it. Same contract as pendingPicks two
   *  screens later. Cleared on entering the stop and on committing. */
  private refitOrder: RefitOrder = {};
  /** Persistent meta-progression state (salvage + unlocks — see game/meta.ts).
   *  Loaded once at boot and written back on every purchase/run end. */
  private meta: MetaState = loadMeta();
  /** Which half of the Workshop shop is showing. Lives here, not in the DOM:
   *  renderOverlay() rewrites overlay.innerHTML wholesale and both purchase
   *  handlers call it, so a :checked-sibling or :target tab would snap back to
   *  Systems on every buy (and :target would push history entries besides). */
  /** What the run that just ended did to tier progress, held so the end modal
   *  can show it without recomputing (and so re-rendering the modal — e.g.
   *  after the leaderboard fetch lands — can't award a completion twice). */
  private lastTier: TierResult | null = null;
  /** Timer that auto-advances the bay-clear celebration; cleared if the player
   *  taps through it first. */
  private bayClearTimer: number | null = null;
  /** The unlock ceremony is running on the menu right now (see
   *  armUnlockCelebration). Read by towerState, which turns it into the ride,
   *  and by syncMusic, which turns it into the bonus bed. True only while the
   *  menu is the state on screen — setState clears it on the way out, so no
   *  other screen can ever ask the audio for the special. */
  private celebrating = false;
  /** When the ceremony began, on the same clock the teardown timer counts from.
   *
   *  The ride is a CSS animation and the menu can be re-rendered from under it
   *  — the store's entitlement callback does exactly that (see restoreScreen),
   *  and a re-render replaces the tower wholesale, so its animations start over
   *  from frame one. The teardown timeout, meanwhile, is still counting from
   *  the original mount, and a re-render late in the ride would strip a
   *  freshly-restarted one almost immediately.
   *
   *  So the ceremony has a START rather than a mount: every render hands the
   *  tower how far in it already is (screens.ts's TowerState.celebrateElapsed),
   *  the animations resume at that point instead of restarting, and the one
   *  timer stays correct because the thing it is timing never actually
   *  restarted. (Codex review, PR #110.) */
  private celebrateStart = 0;
  /** Strips the ceremony's classes out of the live menu when the ride ends. */
  private celebrateTimer = 0;
  /** Hands the menu bed back once the bonus track has had its phrase
   *  (UNLOCK_MUSIC_TAIL_MS). Separate from the visual timer because the two
   *  deliberately do not end together — see the constant. */
  private celebrateMusicTimer = 0;

  /** The Contract being played, or null in Deep Run. Its presence is what puts
   *  the whole app in Contract mode: no run advances, no salvage is paid, and
   *  a loss costs nothing (see onGameStatus). */
  private contract: Contract | null = null;
  /** The Contract in hand was launched from Tier S rather than from the daily
   *  board. Contracts have no RunState to carry a flag on (startContract
   *  clears `run` outright — see the note there), so the one thing that has to
   *  travel with them does it here: whether the belt override applies, and
   *  which board the attempt belongs to. Cleared by every other entry point. */
  private sandboxContract = false;
  /** How congested the bay is, 0 (clean) to 1 (worst tier), as reported by
   *  game.ts's onCongestion. Held here rather than only pushed to the mixer
   *  because the cue has to be MUTED off-screen and restored on the way back:
   *  onCongestion fires on crossings only, so a bay paused while congested and
   *  then resumed would come back silent until the pile happened to move. */
  private congestion = 0;
  /** The music envelope's running peak, kept for normalisation so a quiet bed
   *  drives the crest's COLOUR as far as a loud one does. It no longer feeds a
   *  per-frame height: see syncHud's THE BEAT for what that cost and why it
   *  went. */
  private crestPeak = 0.05;
  /** The crest's COLOUR drive (see syncHud) — the slow half of the same tap
   *  the beat comes off. crestHeat is how hot app.css's ramp is mixed (0..1,
   *  a ~1s follower, so it tracks how loud the passage is rather than the
   *  hits inside it). Keeps a "last written" so a steady passage costs
   *  nothing, and starts at the same 0.45 app.css rests at so the first
   *  frames of a bay do not lurch up from dead cold. */
  private crestHeat = CREST_HEAT_REST;
  private crestHeatShown = -1;
  /** Which rung --h0..--h6 currently starts on — the rotation that walks the
   *  heat bands along the run. Driven by shotsFired now, not by the music, so
   *  it is the LAUNCH that moves it: see syncHud's "THE MARCH". */
  private crestStepShown = -1;
  /** The material the crest is currently painted in (see syncHud's "WHAT IS
   *  LOADED"). null means "nothing written yet" — the remount sentinel, since
   *  "standard" is itself a value the ring can be sitting on. */
  private crestMatShown: Material | null = null;
  /**
   * The HUD nodes syncHud patches, found once per overlay mount.
   *
   * syncHud runs once per DRAWN frame, and it used to open a querySelector for
   * every readout it touched — twenty-five call sites, around twenty of them
   * reached on any given frame, re-answered sixty times a second against a
   * document that had not changed. On a 120Hz panel that is a hundred and
   * twenty times a second, and the answer is identical every one of them until
   * renderOverlay rewrites the overlay wholesale.
   *
   * So it is answered once and remembered, on exactly the same terms as the
   * crest caches above and dropped in exactly the same place — renderOverlay,
   * whose innerHTML rewrite is the ONLY thing that detaches these nodes. The
   * three HUD writes that set innerHTML on a node (#hud-queue's manifest,
   * #hud-next, #hud-loaded) replace that node's CHILDREN, not the node, so a
   * remembered reference survives them.
   *
   * A MISS IS REMEMBERED TOO, which is why the map holds `Element | null` and
   * the lookup tests for `undefined`: half these readouts genuinely do not
   * exist on half the bays (a Contract renders no #hud-combo, a pattern
   * Contract no #hud-lost), and a cache that only remembered hits would go on
   * paying full price for precisely the absent ones.
   */
  private hudNodes = new Map<string, Element | null>();
  /**
   * What each guarded HUD write LAST PUT ON THE DOM, keyed by the same
   * selector that keys hudNodes above.
   *
   * hudNodes killed the per-frame querySelector; this kills the per-frame
   * WRITE, which is the half the device could actually feel. Measured on the
   * CPH2573 at a confirmed 120Hz and recorded in
   * docs/superpowers/specs/2026-08-27-background-layer-split-design.md: the
   * HUD's per-frame repaint is worth about 33fps of the frame, and gating this
   * whole function to every eighth frame recovered 21.3 of them. A flat gate is
   * not the fix — it also throttles the reload bar, which genuinely moves every
   * frame — so the split is by KIND rather than by clock: a value that has not
   * changed writes nothing at all, and the handful that change every frame
   * write `transform`, which composites.
   *
   * A CACHE RATHER THAN A DOM READ, unlike `set` below, which guards by
   * comparing against textContent. Both are correct; this one is cheaper (no
   * tree walk, no string materialised off the DOM) and it is the only option
   * for a style property, where reading back what was written means reading a
   * re-serialised value that may not match the string handed in. The price is
   * the same discipline hudNodes already carries: it is dropped in
   * forgetHudCache, and forgetting to drop it would leave a fresh element on
   * the stylesheet defaults for as long as its value held still.
   */
  private hudShown = new Map<string, string>();
  /** Whole seconds left on the bay clock, as last shown. #hud-time renders
   *  mm:ss (components.ts's formatMMSS, which ceils), so it owes the DOM one
   *  write a second — this is what stops the other 119 frames of that second
   *  from even building the string to find out it is the same one. */
  private timeSecShown = -1;
  /** The chain ladder's state as last drawn, serialised (see syncHud's THE
   *  CHAIN LADDER). Empty string is the remount sentinel — a real key is always
   *  a JSON object, so the first frame after a render always writes. */
  private chainShown = "";
  /** The goal bar's last-written heat band (app.css's .pl-funds[data-heat],
   *  fed by goalHeat from objectiveProgress). `null` is the remount sentinel so
   *  the first frame always writes; a real value is "" (cool) / warm / hot /
   *  fire. Banded so this only touches the DOM when the fill crosses a
   *  threshold, not every frame — see barFill. */
  private goalHeatShown: string | null = null;
  /** Each ability's `charges:armed` as last pushed to its pair of triggers
   *  (see syncAbility). The triggers are found by querySelectorAll rather than
   *  by id — there are two of them per ability and either can be absent — so
   *  this guard is what keeps six live selector queries off every frame, not
   *  just six writes. */
  private abilityShown = new Map<string, string>();
  /** Cached once: the beat is decoration in motion, so it is never driven
   *  under prefers-reduced-motion — the same call the crest's jiggle and
   *  spark animations make in app.css. */
  private motionMQ = window.matchMedia?.("(prefers-reduced-motion: reduce)") ?? null;
  /** The current Contract slot's own song; non-null exactly while a Contract
   *  is active, so syncMusic selects it instead of a Deep Run bay. */
  private contractMusic: ContractBed | null = null;
  /** Forward route prepared when a Contract resolves, from that tier's board. */
  private nextContract: Contract | null = null;
  private contractBoardComplete = false;
  /** Rising-edge latch for the reload-ready cue (see syncHud). */
  private reloadWasReady = true;
  /** Which tick of the low-time cue last fired, or -1 while the cue is not
   *  running. syncHud runs every drawn frame; the BEAT NUMBER CHANGING is the
   *  cue, not the state — keyed to the state alone this would fire sixty times
   *  a second for the last twenty seconds of every bay. */
  private timeBeat = -1;
  /** Launches-left as the bankroll cue last saw it, -1 before a bay's first
   *  frame. `launches` is an ESTIMATE OF PURCHASING POWER, not an ammo count:
   *  it falls when congestion raises the price and climbs again when a line
   *  pays out, so the cue fires on the fall through its rung and re-arms when a
   *  rescue lifts it back over. */
  private lastLaunchesSeen = -1;
  /** Which compactor half-stroke the press cue has already been fired for, so
   *  a lead-time trigger read every frame fires ONCE per advance. -1 before a
   *  bay's first frame. */
  private strokeCueHalf = -1;

  /** The `--wind-ink` string last written to the bay banner's wind fill, so a
   *  drifting wind only touches the style when its colour actually moves.
   *  windInk rounds to whole percent, so this caches for runs of frames
   *  rather than being a new string every one. Empty before the first write. */
  private windInkLast = "";

  /** What the Contract just finished did to tier progress — whether this
   *  attempt was the first clear, and whether it completed the tier (see
   *  meta.ts's recordContractClear). Null until one resolves. */
  private contractAward: (TierResult & { firstClear: boolean }) | null = null;
  /** One-shot latch, armed by the Deep Run loss that is about to collapse a
   *  dial and consumed by the first mountEndScrim after it. It has to be a
   *  latch rather than a question the render can ask itself, because the HUD
   *  keeps its .dial-collapse hook for as long as the dead bay is on screen —
   *  so "is a dial collapsing?" stays true across a resize re-render, and a
   *  hold derived from it alone would yank the modal away again every time. */
  private endScrimHeld = false;
  /** Live handle for that hold. Non-null exactly while the collapse has the
   *  screen to itself; read by setState to keep the overlay inert for the
   *  same beat. */
  private endScrimTimer: number | null = null;

  private dpr = 1;
  /** Watches the mounted `.plant` for a height change and re-publishes the
   *  panel's roof to the renderer (see syncPlantRoof). One observer for the
   *  app's life, re-pointed at each newly rendered panel; null in a shell with
   *  no ResizeObserver, where the render-time and resize-time measurements are
   *  the whole of it. */
  private plantRoofObserver: ResizeObserver | null = null;
  /** The viewport reading the CURRENTLY PUBLISHED layout was solved from —
   *  written by onResize, read by the watchdog. Null until the first solve,
   *  which viewportChanged treats as "disagrees with everything". */
  private lastSolve: ViewportReading | null = null;
  /** The density watch: a MediaQueryList that is true exactly while the display
   *  is still at the ratio the published layout was solved at. Null before the
   *  first solve, and on any engine that could not evaluate either candidate
   *  query (see render.ts's dprQueries). */
  private dprMQ: MediaQueryList | null = null;
  /** Live handle for the watchdog interval; non-null exactly while a burst is
   *  armed. */
  private watchdogTimer: number | null = null;
  /** Wall-clock time the current burst expires at. Arming while a burst is
   *  already running EXTENDS it rather than starting a second interval. */
  private watchdogUntil = 0;
  private last = 0;
  private acc = 0;
  /** Composite render key so the HUD's queue tiles refresh on rotation, bomb
   *  telegraph, or a piece-size mutator too — plus the identity half alone,
   *  which gates the arrival animation (see syncHud's queue block). */
  private lastNext: string | null = null;
  private lastNextId: string | null = null;
  /** Last fetched rows PER BOARD AND DAY (lib/api.ts's BoardCache). Several
   *  boards means several caches: switching tabs on the leaderboard must not
   *  blank the rows the other tab already had while a fetch is in flight, and
   *  the run-end modal reads whichever board the run it just ended belongs to.
   *  The DAY is in the key because it is in the board's key — see BoardCache. */
  private boards = new BoardCache();
  /** Which board the standalone Leaderboard screen is showing. */
  private lbBoard: BoardId = 1;
  /** …and which DAY of it, on the one board that has days. Always TODAY on the
   *  screen (see leaderboardScreen's note on why history is not browsable); the
   *  run-end modal is the only surface that can show another day, and it takes
   *  it from the run rather than from here. */
  private lbDay: BoardDay = DAY_NONE;
  private submitted = false;
  /** A score post is in flight (onSubmitScore) — the button is disabled for
   *  it too, but the flag is what makes a second tap the same tap. */
  private submitting = false;

  /** Finger-drag onboarding hint (see ui/screens.ts's dragHintHTML) — a 15s
   *  once-per-session idle timer, armed at each bay start. */
  private dragHintTimer: number | null = null;
  private dragHintShownThisSession = false;
  /** Timer clearing the misfire guide after its single play (see
   *  showMisfireGuide). Separate from dragHintTimer, which ARMS the onboarding
   *  loop — one schedules a start, the other an end, and sharing a handle would
   *  let a misfire cancel a pending onboarding hint. */
  private misfireGuideTimer: number | null = null;
  /* NO KEY-HINT DRIVERS ANY MORE. There used to be a trio here mirroring the
   * drag hint's — a dismissed flag, a once-per-session re-show, a 15s timer —
   * driving a strip of keyboard hints along the foot of the field. The rail
   * carries every control it can with its own keycap on it, and the owner's
   * verdict on what was left is that the HUD is not where shortcuts belong, so
   * the strip is gone and so is everything that armed, faded and re-showed it.
   * The scheme lives on the pause card, which needs no lifecycle: it is behind
   * a button, so it is shown exactly when it is asked for. */
  /** When the profile last flipped to gamepad (performance.now()), so the
   *  press edge that CAUSED the flip — delivered by the same poll tick,
   *  microseconds later — lands focus and does nothing else (see setProfile /
   *  onPadUiButton). A timestamp, not a consumed-once flag: a flag would
   *  survive until whatever press came next, seconds later, and eat a
   *  deliberate one. */
  private padWokeAt = 0;
  /** performance.now() of the last misfire guide, for its rate limit. */
  private lastMisfireGuide = -Infinity;

  /** THE GUIDE (ui/screens.ts's guideScreen) — which chapter is open and which
   *  topic is selected. Held on the app rather than inside the screen for one
   *  reason: a drill LEAVES the screen and comes back, and coming back to the
   *  top of Basics after playing the tar drill would make the guide feel like
   *  it forgot what you were reading. Defaults to the catalogue's first topic,
   *  which is the Guided Tutorial — the row a first-time player wants. */
  private guideChapter: ChapterId = "basics";
  private guideTopic: string = GUIDE_TOPICS[0].id;
  /** The guide topic whose drill is currently being flown, or null.
   *
   *  Parallel to `contract`, exclusive with it and with `run`, and for the same
   *  reason both of those exist: it is what decides how a finished bay is
   *  JUDGED. onGameStatus reads it first, and a drill's verdict is routed out
   *  before any of the bookkeeping a Contract or a run would do — no salvage,
   *  no tier tick, no run record, no leaderboard, no telemetry. A drill that
   *  could be farmed would turn the guide into a grind. */
  private drill: GuideTopic | null = null;

  /* ---------------- Flight School (game/school.ts) ----------------------- */
  /** The lesson being flown, or null. Read FIRST by onGameStatus, above the
   *  drill and Contract branches, for the same reason the drill is read above
   *  the Contract one: a lesson is not a run, and none of their bookkeeping may
   *  touch the save on its behalf. The one thing it DOES write is the licence
   *  count itself. */
  private lesson: Lesson | null = null;
  /** Its index in the ladder — the number the licence records, and the number
   *  the card's eyebrow prints. */
  private lessonIndex = 0;
  /** The ladder length THIS BAY WAS ENTERED UNDER — the denominator its cards
   *  and its result print.
   *
   *  Snapshotted rather than read live, because `schoolLength` is a function of
   *  the licence, and the win that mounts the result card is the write that
   *  changes it: recordLesson lands the fourth lesson, licenceDone flips, and a
   *  card headed "Licence earned" printed "Flight School · 4/9" — a denominator
   *  the player had never been shown, on the one screen that exists to tell
   *  them the short course is over. Routing every surface through one accessor
   *  made them agree; it could not make them agree with the run that just
   *  ended. */
  private lessonTotal = SCHOOL_STEPS;
  /** Whether the win that just ended THIS bay is the one that issued the
   *  licence — captured in onGameStatus before recordLesson, since that write
   *  is exactly what would make a live read wrong. False on every replay of the
   *  last licence lesson, which is the whole reason it is a field. */
  private lessonIssuedLicence = false;
  /** The same for the ladder's last rung — the win that took the licence count
   *  to LESSON_COUNT, rather than any later replay of Clutter. */
  private lessonFinishedCourse = false;
  /** Which card of the lesson's deck is up, or null once the deck has been
   *  played out and the bay is the player's. */
  private lessonCard: number | null = null;
  /** The GRADUATION FLIGHT is on screen — the ground floor's tenth and last step
   *  (meta.ts's schoolLadder), a real Tier 1 bay 1 flown with the player's rig.
   *
   *  A FLAG AND NOT A RUN, which is the whole shape of this bay: `this.run`
   *  stays null, so nothing in the run machinery can attach to it — no refit
   *  stop, no draft, no carry, no leaderboard entry, no `runs` count and, the
   *  one that has to be true, no seal. A seal is a record of how a MARK fell
   *  (meta.ts's recordRunEnd) and this is not a Mark; the retry it offers costs
   *  nothing and must not be dressed as though it does.
   *
   *  Read beside `lesson` in onGameStatus, above every branch that writes to
   *  the save, for the reason the lesson branch is read above the drill and the
   *  Contract: the one thing this bay may write is the licence. */
  private graduation = false;

  /** The system whose practice bay is being offered over the Workshop, or null
   *  (screens.ts's systemDrillOfferModal). Held rather than re-derived because
   *  the modal outlives the click that opened it. */
  private drillOffer: UpgradeId | null = null;
  /** What the shortfall card is about (state "ws-short"): the price that was
   *  pressed and could not be paid. */
  private shortfall: { name: string; cost: number } | null = null;
  /** The system drill on screen was launched from the WORKSHOP's offer rather
   *  than from the guide, so its exit belongs back on the shop (see
   *  `drill-exit`). Cleared by that exit; false for every guide-launched
   *  drill, which is all of the others. */
  private drillFromShop = false;

  /** WHICH PLATE THE WORKSHOP'S DETAIL IS DRAWING (screens.ts's
   *  workshopScreen) — a system id, an unlock id, or null before the screen has
   *  ever been opened.
   *
   *  HELD HERE RATHER THAN RE-DERIVED PER RENDER, and that is the whole point
   *  of the field: the four purchase actions on that screen re-render it
   *  wholesale (renderKeepingScroll), and a selection recomputed on the way
   *  through would MOVE under the player exactly when they had just acted —
   *  buy tier 1 of the Launcher and the recommendation becomes something else,
   *  so the detail would swap to a different system to tell you what you just
   *  bought. The plate may change rows (a bought system leaves the shelf for
   *  the rack, a mounted one crosses to the shed); the selection does not.
   *
   *  Resolved ONCE on the way in, by the screen's own rule
   *  (workshopDefaultSelection), so the state layer and the markup cannot
   *  disagree about which plate is open. */
  private workshopSelected: string | null = null;

  /** INTERACTIVE COACH (issue #23) — current step of the first-run tutorial,
   *  or null when it isn't running. Runs on bay 1 of a Deep Run until
   *  settings.seenTutorial is set (finish or skip); each step advances when
   *  the player COMPLETES the taught action (a fired shot, a rotate tap, a
   *  cleared row — never a mid-gesture threshold), detected in syncCoach plus
   *  the onShoot/onLineClear callbacks. Step order matches screens.ts's
   *  coachSteps: fire, rotate, row, resources. */
  private tutorialStep: number | null = null;
  /** cannon.quarterTurns baseline captured on entering the rotate step, so
   *  "the player rotated" means a change from HERE, not from bay start. */
  private tutorialTurns = 0;

  /** Unsubscribe for the RevenueCat entitlement listener. */
  private offUnlimitedChange: (() => void) | null = null;

  /**
   * IS THIS PLAYER DRIVING WITH THE KEYBOARD — the flag landsFocus reads, and
   * the distinction `profile` deliberately does not draw.
   *
   * D2 puts the mouse and the keyboard in ONE input profile, because they are
   * one set of hints ("click", "press Space") and one set of visible controls;
   * that is right for every surface that renders from the profile and wrong
   * for exactly one question, which is whether to place a focus ring. So this
   * is a fact about the last input EVENT rather than about the device family:
   * a keypress sets it, any mouse press takes it back off (both in the
   * listeners set up in start()), and it starts false because a page that has
   * been given no input has been given no reason to ring anything.
   *
   * It is not persisted and it is not a setting. A player who reaches for the
   * keyboard gets landings from that moment; a player who reaches back for the
   * mouse stops getting them, on the next press, with nothing to configure.
   */
  private keyDriven = false;

  /**
   * DID THE LAST RENDER LAND FOCUS SOMEWHERE — armed by syncPadFocus, read and
   * cleared by onGlobalKey's autorepeat guard.
   *
   * The hazard it exists for is the keyboard's version of the one padWokeAt
   * answers for the pad. Native activation is the browser's: a focused button
   * is clicked by Enter, and a HELD Enter repeats at the OS rate. So without
   * this, holding Enter on the front door would press Play, land focus on the
   * hub's own primary in the same frame, and press THAT on the next repeat —
   * a key that cascades through screens because each render hands the next one
   * a fresh target under the finger. The pad cannot do this (game/gamepad.ts
   * emits press edges only, and autorepeat is armed for directions alone),
   * which is why the guard is here and not in onPadUiButton.
   */
  private keyLandedFocus = false;

  /** Pointer currently holding the Autoloader trigger, or null. Tracked by id
   *  because the release can land anywhere — a thumb that slides off the button
   *  still has to stop the burst, so the listener is on window, not the
   *  button. */
  private autoPointerId: number | null = null;

  /** The hold-to-confirm press currently down, or null (see BOND_HOLD_MS /
   *  startHold). Bond Breaker's two triggers and the pause button share it —
   *  two copies of this machinery would drift, and the drift would show up as
   *  a gesture that behaves differently on two buttons. `el` is the button
   *  being held, so only the one under the finger animates; `rect` is that
   *  button's box captured at press time, which is what the drift check
   *  measures against (nothing in the HUD moves mid-press, so measuring once
   *  is enough and keeps the move handler off getBoundingClientRect).
   *  `onComplete` is what the fill reaching the top does — the whole reason
   *  this is shared. */
  private hold:
    | {
        pointerId: number;
        el: HTMLElement;
        rect: DOMRect;
        timer: number;
        /** The charge cue's own delayed start — see HOLD_CUE_DELAY_MS. Cleared
         *  by clearHold, so a hold abandoned inside the delay never sounds. */
        cueTimer: number;
        onComplete: () => void;
      }
    | null = null;

  /** When the last hold COMPLETED, so the click the browser sends after that
   *  release is swallowed instead of doing the tap's job as well.
   *
   *  A timestamp, not a flag. The hold that fires restarts the bay, which goes
   *  through setState → renderOverlay and rewrites overlay.innerHTML wholesale
   *  (see renderOverlay's "playing" arm), so the pressed button is GONE before
   *  pointerup and the click is never dispatched to any [data-action] at all.
   *  A flag set on completion would then never be cleared, and would swallow
   *  some later pause — a keyboard activation, which arrives with no
   *  pointerdown to reset it. A window expires on its own. */
  private holdFiredAt = 0;

  /** The active input family (canvas D2), set by the LAST INPUT SEEN — a
   *  touch, a keypress, or gamepad activity. Every hint surface renders from
   *  it (the strip, the coach), so hints can never name a control the
   *  profile hides. Published as <html data-profile>. */
  private profile: InputProfile = "touch";
  /** Gamepad poller (canvas D1) — driven once per rendered frame from loop(). */
  private pad: GamepadPoller;
  /** Controls screen state: which tab, and which action is capturing a
   *  rebind (null = none). */
  private controlsTab: S.ControlsTab = "touch";
  private rebinding: BindableAction | null = null;
  /** Which screen Controls was opened FROM, so its Back and Done return there.
   *  Settings is the historical door; the guide's Controls row is the other;
   *  the pad's fixed Controls button (PAD_CONTROLS_DOORS) supplies the rest. */
  private controlsBack: S.ControlsDoor = "settings";
  /** Lifetime bays started (canvas D3) — past three, the finger-drag hint
   *  retires for good. Persisted; cached here so the hot path never reads
   *  localStorage. */
  private baysPlayed = loadBaysPlayed();

  constructor(root: HTMLElement) {
    root.innerHTML = `
      <canvas id="game"></canvas>
      <div id="overlay"></div>
      ${S.rotateGuardHTML()}`;
    this.canvas = root.querySelector("#game")!;
    // NOT A TRANSPARENT CANVAS. render.ts's background layer opens every frame
    // by filling all of cssW*dpr x cssH*dpr with COLORS.bg — letterbox bars
    // included — so there has never been a pixel of this canvas for anything
    // behind it to show through. Saying so lets the compositor skip blending
    // the whole surface against the page on every present, which is a cost
    // paid per frame and therefore paid twice as often on a 120Hz panel.
    //
    // The one place the canvas is not painted by that layer is the no-game
    // branch of loop() (splash and menu, before the first bay exists), and an
    // opaque canvas clears to black rather than to nothing there. Both states
    // are in COVERS_CANVAS with an opaque screen over them, and body's own
    // --bg-deep is #04040a, so what is behind the screen is black either way.
    this.ctx = this.canvas.getContext("2d", { alpha: false })!;
    this.overlay = root.querySelector("#overlay")!;
    this.guard = root.querySelector("#rotate-guard")!;
    // RE-READ, because loading the save can WRITE this file. loadMeta
    // grandfathers a pre-Flight-School player's licence and, with it, sets
    // `seenTutorial` — the licence retires the old coach, on the migration path
    // exactly as it does in play (see onGameStatus). Class fields initialise in
    // declaration order and `settings` is declared above `meta`, so the
    // snapshot this instance holds was taken BEFORE that write: a
    // grandfathered save booted with a licence on disk and `seenTutorial: false`
    // in memory, so its first Deep Run still mounted the retired four-card deck
    // and the menu still advertised the tutorial — and the first Settings toggle
    // wrote the stale `false` back over the migration.
    //
    // A statement rather than a field reorder: the order that matters is
    // "after the save has been read", and stating it here cannot be undone by
    // someone tidying the field declarations.
    window.addEventListener('desktop-save-quiesce', () => {
      this.saveQuiesced = true;
      this.input?.suspend();
      if (this.state === 'playing') this.pause();
      root.inert = true;
    });
    window.addEventListener('desktop-save-resume', () => {
      // A failed close flush also emits resume; it must not dismiss a save
      // error that its own failed write just opened. Retry removes it first.
      if (document.getElementById('desktop-save-error')) return;
      this.saveQuiesced = false;
      root.inert = false;
    });
    this.settings = loadSettings();
    this.meta = reconcileAchievements(this.meta, this.settings.devMode);
    this.meta = saveMeta(this.meta);
    const syncAchievements = (): void => {
      void syncSteamAchievements(reconcileAchievements(this.meta).achievements ?? []);
    };
    window.addEventListener("online", syncAchievements);
    window.setInterval(syncAchievements, 30_000);

    this.input = new InputController(
      this.canvas, () => this.game, this.onMisfire,
      // Read live, like the gamepad hooks: the Controls toggle re-jobs the
      // wheel without a restart.
      () => this.settings.wheelRotates,
      // This listener is global too; an old game can outlive a menu screen.
      () => !this.saveQuiesced,
    );

    this.overlay.addEventListener("click", this.onClick);
    this.overlay.addEventListener("pointerdown", this.onGamePointerDown);
    this.overlay.addEventListener("keydown", this.onKeydown);
    window.addEventListener("keydown", this.onGlobalKey);
    window.addEventListener("resize", this.onResize);
    window.addEventListener("orientationchange", this.onResize);
    // iOS WKWebView: env(safe-area-inset-*) is not reliably populated at
    // first paint, and no `resize` necessarily follows once it is — the
    // visualViewport events plus a couple of settle re-measures make sure the
    // layout solver eventually sees the real insets instead of keeping
    // boot-time zeros forever (which parked the button rail on the field).
    //
    // KEPT, not replaced, now that the watchdog exists. These fire whether or
    // not anything looks wrong, which is the one thing a disagreement-driven
    // check cannot do — and the two settle timers are the cheapest possible
    // cover for the first second, where the reported bug lives. The watchdog
    // is what makes them no longer LOAD-BEARING: it does not matter any more
    // whether iOS finishes rotating before the 1000ms timer, because a
    // disagreement after it is still caught.
    // THE SOFT KEYBOARD'S OWN SIGNAL as well: with Android's default
    // adjustResize the IME shrinks the WebView, and this is the one moment the
    // field being typed into can be kept in view (onViewportResize). The
    // re-solve it also asks for is the same onResize as above, typing guard
    // included.
    window.visualViewport?.addEventListener("resize", this.onViewportResize);
    // The deferred layout solve's one trigger — see onResize's typing guard.
    this.overlay.addEventListener("focusout", this.onOverlayFocusOut);
    window.setTimeout(this.onResize, 250);
    window.setTimeout(this.onResize, 1000);
    window.addEventListener("pointerdown", () => { unlockAudio(); this.syncAudioSettings(); },
      { once: true });
    window.addEventListener("pointerup", this.onGlobalPointerUp);
    window.addEventListener("pointercancel", this.onGlobalPointerUp);
    document.addEventListener("visibilitychange", () => {
      if (document.hidden) { suspendAudio(); return; }
      resumeAudio();
      // Coming back is the other moment the OS can hand this WebView a
      // different box than it took away — a call banner, Control Centre, the
      // app switcher, an iPad Split View drag — and a page that was hidden
      // through the change is precisely the page least likely to have received
      // the resize event for it. Re-solve now, then watch for a beat, because
      // the handback animates too.
      this.onResize();
      this.armWatchdog(WATCHDOG_RESUME_MS);
    });
    // The native pair of the visibilitychange handler above, relayed by
    // AppDelegate.swift's notifyWebView. A SCREEN LOCK with the app frontmost
    // does not reliably fire visibilitychange in WKWebView, so the audio
    // suspend path — the one that unloads the beds precisely so iOS has no
    // media session to show on the lock screen — never ran for the one
    // gesture that shows the lock screen (build 15, iPhone X: card gone
    // after app-switching, still there after a plain lock). willResignActive
    // is the signal iOS does send; both handlers are idempotent, so the
    // double fire on a normal backgrounding costs nothing. No layout
    // re-solve on the active edge: resign/active does not change the
    // viewport the way a real hide can, and visibilitychange still covers
    // the cases that do.
    window.addEventListener("native-resign-active", () => suspendAudio("native"));
    window.addEventListener("native-did-become-active", () => resumeAudio("native"));
    window.addEventListener("pagehide", (event) => {
      suspendAudio();
      this.clearHold();
      this.autoPointerId = null;
      this.game?.setAutoHeld(false);
      // A cached document resumes this same App, including its rAF callbacks.
      // Destroying its input/world leaves a ticking but unplayable bay on Back.
      if (!event.persisted) this.destroy();
    });
    window.addEventListener("pageshow", (event) => {
      if (!event.persisted) return;
      if (!document.hidden) resumeAudio();
      this.onResize();
      this.armWatchdog(WATCHDOG_RESUME_MS);
    });
    document.addEventListener("fullscreenchange", this.onFullscreenChange);
    document.addEventListener("webkitfullscreenchange", this.onFullscreenChange);
    // Before the first render: the pause card and the Controls screen read
    // these keycaps out of bindings.ts, and a card rendered before they are
    // set would name no fullscreen key on the one shell that has one.
    setFullscreenKeys(shellFullscreenKeys());

    // NOT fire-and-forget any more. The rotation this asks for is the single
    // biggest viewport change the app will ever see, and it happens AFTER the
    // first solve by construction — the promise cannot resolve before this
    // constructor returns. Re-measuring when it resolves is the one moment we
    // are actually told the rotation was accepted; the LOCK_SETTLE_MS timer
    // after it is for the interface animation that follows the acceptance.
    // Neither is load-bearing on its own (the watchdog armed below covers a
    // lock that resolves late, never, or without either measurement landing on
    // the settled size) — they are what make the common case correct in one
    // frame instead of one tick.
    void lockLandscape().then(() => {
      this.onResize();
      window.setTimeout(this.onResize, LOCK_SETTLE_MS);
    });
    // Before the first solve: the boot screens carry no abilities, so the rail
    // budget is the base buttons (one fewer wherever no fullscreen toggle
    // mounts — the native shells, iPhone Safari). Without this the solver's
    // conservative default (a full seven-slot draft) could pick the
    // bottom-strip layout on a 360dp phone that the real rail fits fine.
    setRailSlots(railSlotsFor({
      bond: false, demo: false, thaw: false, auto: false,
      fullscreen: fullscreenButtonShown(),
    }));
    // The rail's edge (Controls → left-handed rail) has to be set before the
    // first solve too — snug mode reserves the band on the rail's side.
    this.applyRailSide(false);
    // …and the pointer's, before the first paint. A player who has asked for
    // their own cursor must not see the game's for the frame it takes to get
    // here — the whole point of baking the bitmaps as data URIs is that they
    // arrive with no load, and that cuts both ways.
    this.applySystemCursor();
    this.applyScanlines();
    // The starting input family: fine pointer means keyboard+mouse until an
    // input says otherwise (D2 — the profile follows the last input seen).
    this.setProfile(this.finePointer() ? "keyboard" : "touch");
    this.onResize();
    // The boot burst. Everything above this line is a guess about WHEN the
    // viewport settles; this is the thing that does not have to guess.
    this.armWatchdog(WATCHDOG_BOOT_MS);

    // Profile detection: the LAST input seen wins. A MOUSE contact or a
    // keypress flips to keyboard; every OTHER pointer — touch, pen, and any
    // type the browser will not vouch for — flips to touch; gamepad activity
    // flips in the poller's onActivity hook.
    //
    // The mouse/not-mouse line is game/input.ts's own (see profileForPointer
    // for what it cost to have the two disagree by one word), and it is what
    // lets the glass take the profile back: a tablet's every contact is touch
    // or pen, so a keypress on an attached keyboard is undone by the next tap
    // instead of outliving the session.
    window.addEventListener(
      "pointerdown",
      (e) => {
        // …and a pointer press is the end of keyboard DRIVING, whether or not
        // it changes the profile (a mouse press keeps "keyboard"). See
        // landsFocus: from here on, screens open with focus where the browser
        // leaves it rather than on their primary, because a player who is
        // clicking has not asked for a ring.
        this.keyDriven = false;
        this.setProfile(profileForPointer(e.pointerType));
      },
      { capture: true },
    );

    this.pad = new GamepadPoller({
      game: () => this.game,
      playing: () => this.state === "playing",
      onActivity: () => this.setProfile("gamepad"),
      // BEFORE onActivity can fire, by construction — the poller calls this the
      // instant it reads a new pad identity. See onPadIdentified.
      onPad: (id) => this.onPadIdentified(id),
      onPause: () => {
        if (this.state === "playing") this.pause();
        else if (this.state === "paused") this.resume();
      },
      onCapture: (button) => {
        if (this.saveQuiesced) {
          // The notice is outside the inert app, so the normal pad navigation
          // cannot reach it. A fresh confirm edge retries; every other edge is
          // consumed while polling continues, so held buttons cannot replay.
          if (button === PAD_CONFIRM) document.querySelector<HTMLButtonElement>("#desktop-save-error button")?.click();
          return true;
        }
        if (this.state !== "controls" || this.controlsTab !== "gamepad" || !this.rebinding) {
          return false;
        }
        setPadBinding(this.rebinding, button);
        this.rebinding = null;
        this.renderOverlay();
        return true;
      },
      onUiButton: (button) => this.onPadUiButton(button),
      assist: () => this.settings.stickAssist,
      sling: () => this.settings.stickSling,
    });

    // Fire-and-forget: nothing downstream waits on it, and on web it is a
    // no-op. See platform.ts — a native shell updated from an older build is
    // still pinned to that build's service-worker precache until this runs.
    void purgeNativeServiceWorker();

    // Store setup is fire-and-forget: it resolves after the splash on a cold
    // start, so re-render if the player is sitting on a screen that shows
    // store UI. Entitlement changes (renewal, expiry, a purchase on another
    // device) land on the same path.
    const restoreScreen = (): void => {
      // A PURCHASE THAT LANDED UNDER THE PREVIEW SHEET CLOSES IT. The sheet's
      // entire subject is an entitlement the player now holds, so re-rendering
      // it would leave them reading an offer for something they have just
      // bought — with a primary that would re-open the store. Handed back to
      // wherever the offer was made, which is where a "Not now" would have gone.
      if (this.state === "preview" && this.fullGame()) {
        this.setState(this.previewReturn);
        return;
      }
      if (this.state === "menu" || this.state === "tiers" || this.state === "settings") this.renderOverlay();
    };
    void (async () => {
      try { this.auth = await initAuth(); }
      catch (err) { console.warn("[auth] configure failed", err); }
      await initPurchases(appUserId() ?? undefined);
      restoreScreen();
    })();
    this.offAuthChange = onAuthChange((auth) => {
      const previous = this.auth.user ? appUserIdFor(this.auth.user) : undefined;
      this.auth = auth;
      const next = auth.user ? appUserIdFor(auth.user) : undefined;
      // Kept rather than voided: an interrupted purchase resuming into the
      // paywall has to wait for this to land first (see `identifying`).
      if (next && next !== previous) this.identifying = identifyPurchasesUser(next);
      else if (!next && previous) void resetPurchasesUser();
      if (this.state === "account" || this.state === "settings" || this.state === "menu") {
        this.renderOverlay();
      }
    });
    this.offUnlimitedChange = onUnlimitedChange(restoreScreen);

    this.setState("splash");
    window.setTimeout(() => {
      if (this.state === "splash") this.setState("menu");
    }, 1600);

    this.last = performance.now();
    requestAnimationFrame(this.loop);

    // Dev-only: exposes the App instance so Playwright can drive the
    // draft/end screens directly (pick-mod/skip-mod/restart etc.) without
    // having to play a full bay every time. Stripped from production builds.
    if (import.meta.env.DEV) (window as unknown as Record<string, unknown>).__tl = this;

    // Playtest recorder console handle. Deliberately NOT DEV-gated: a playtest
    // sitting should be possible against a preview or production build, since
    // that's what a player actually experiences. Recording still has to be
    // switched on by hand and nothing ever leaves the device — see
    // lib/telemetry.ts's privacy note.
    (window as unknown as Record<string, unknown>).__playtest = {
      on: (label?: string) => {
        telemetry.enable(true);
        if (label) telemetry.setLabel(label);
        return "recording ON — play some runs, then __playtest.download()";
      },
      off: () => { telemetry.enable(false); return "recording OFF"; },
      status: () => ({ recording: telemetry.recording(), ...telemetry.summary() }),
      download: () => telemetry.download(),
      json: () => telemetry.exportJSON(),
      clear: () => { telemetry.clear(); return "cleared"; },
    };
  }

  private destroy(): void {
    this.input.destroy();
    this.game?.destroy();
    this.attract.stop();
    this.disarmWatchdog();
    this.dprMQ?.removeEventListener?.("change", this.onDprChange);
    this.dprMQ = null;
    this.clearHold();
    if (this.dragHintTimer !== null) window.clearTimeout(this.dragHintTimer);
    if (this.bayClearTimer !== null) window.clearTimeout(this.bayClearTimer);
    this.offUnlimitedChange?.();
    this.offAuthChange?.();
    document.removeEventListener("fullscreenchange", this.onFullscreenChange);
    document.removeEventListener("webkitfullscreenchange", this.onFullscreenChange);
  }

  // ---------------- state / rendering ----------------
  private setState(s: AppState): void {
    // Leaving play drops the Autoloader trigger: the rail button is about to
    // be replaced by a modal, so its pointerup will never arrive and the burst
    // would resume the moment play did.
    if (s !== "playing") this.releaseAutoTrigger();
    // THE MIRROR OF IT, for the pointer: a screen is about to be dismissed
    // ONTO a live bay, and the click that dismissed it can arrive a second
    // time as a double-click — landing on canvas that became live in between
    // and spending a launch. Every entry into "playing" is a screen closing
    // (the pause card's Resume, the draft's Fly it, a fresh bay's start), so
    // this is the one line that covers them all. The pad's equivalent window
    // is PAD_WAKE_MS below; see input.ts's MOUSE_WAKE_MS for the mouse's.
    if (s === "playing" && this.state !== "playing") this.input.wake();
    // Same reasoning for a mid-hold press: the button is about to be replaced,
    // so nothing would ever cancel the countdown, and it would spend the
    // charge into a paused bay a second after the player left it.
    this.clearHold();
    // The congestion cue belongs to the bay being PLAYED. Muted for every other
    // screen and restored on the way back in, so it cannot leak into a pause
    // modal, a draft or the menu — and cannot go missing after one.
    setCongestion(s === "playing" ? this.congestion : 0);
    // A rebind capture cannot outlive the Controls screen — a keypress on the
    // menu must never silently rebind Fire.
    if (s !== "controls") this.rebinding = null;
    // The car's arrival callback writes into menu DOM that is about to be
    // replaced. Harmless (setPlayPlate no-ops on a missing element) but it
    // would also leave towerTravel set, which pickTier reads as "still
    // moving" and would make the next tap on the parked floor a no-op.
    // The tower and its ride live on the HUB now (state "tiers"), so the
    // travel timers and the ceremony are scoped to it — leaving the hub for any
    // other screen, the front door included, clears them.
    if (s !== "tiers") {
      window.clearTimeout(this.towerTravel ?? undefined);
      window.clearTimeout(this.denyTimer);
      window.clearTimeout(this.storeNoteTimer);
      window.clearTimeout(this.bayLandTimer);
      this.towerTravel = null;
      // The unlock ceremony belongs to the tier hub and dies with it. It has
      // already been marked seen (armUnlockCelebration), so walking out halfway
      // up the shaft spends it — which is the honest reading: the player was
      // shown their new floor and chose to go somewhere else. Clearing
      // `celebrating` here is also what guarantees no other screen can ask
      // syncMusic for the bonus bed.
      this.endUnlockCelebration();
      window.clearTimeout(this.celebrateMusicTimer);
      this.celebrateMusicTimer = 0;
    }
    // A run-end scrim being held back for the dial collapse (mountEndScrim)
    // belongs to the screen that armed it. Cancelled here, BEFORE the render
    // below can arm a fresh one, so a pending modal can never land on top of
    // whatever screen replaced the one it was meant for.
    this.clearEndScrimHold();
    // AN ARMED QUIT DIES WITH THE CARD THAT ARMED IT. The arm is a fact about
    // one visit to the pause modal: it is only ever legible while the note
    // under the row is on screen, so carrying it out of the state would leave a
    // later Quit press ending the run with no warning at all — which is exactly
    // the press this feature exists to stop. Resume, Restart Bay and the seal
    // notice all leave "paused" and so all disarm here. Fullscreen deliberately
    // does not: it keeps the player on the card, with the warning still up and
    // still true. No timeout, either — the bay is frozen and the card has no
    // clock, so an arm that expired under a reader's eyes would only make the
    // visible warning a lie about what the next press does.
    if (s !== "paused") this.disarmQuit();
    // AN INTERRUPTED PURCHASE DIES WITH THE VISIT THAT ARMED IT (paywallReturn).
    // Leaving the account screen by any door — its own Back, the pad's B, a
    // completed deletion — is the player answering "not now", so the next
    // sign-in from Settings is a plain sign-in and lands nowhere. onPaywall
    // sets the field and THEN calls setState("account"), so arming it does not
    // trip this on the way in.
    if (s !== "account") this.paywallReturn = null;
    if (s !== "account") this.accountError = null;
    // THE WORKSHOP OPENS ON ONE PLATE, chosen on the way IN. Every entry from
    // outside the shop re-asks screens.ts's workshopDefaultSelection — the
    // recommendation if there is one, else the rack's first plate — and every
    // render from inside keeps whatever the player last pressed. The drill
    // offer (sys-drill-offer) draws the shop UNDER its modal, so leaving it
    // counts as an entry and the shop re-opens on what to buy next, which is
    // the question a player who just bought a system is holding.
    // …except from the shortfall card, which is the shop with a question over
    // it: "not now" has to land on the plate that was pressed, not the
    // recommendation.
    if (s === "workshop" && this.state !== s && this.state !== "ws-short") {
      this.workshopSelected = S.workshopDefaultSelection(this.meta);
    }
    this.state = s;
    // AFTER the assignment and BEFORE the music and the render, because it
    // writes both of their inputs: syncMusic reads `celebrating` to pick the
    // bed, and renderOverlay reads it through towerState to mount the ride.
    // THE UNLOCK RIDE LIVES ON THE HUB now, not the front door: the tierlevator
    // moved there with the split, so the ceremony arms when the hub mounts (it
    // burns the watermark the moment it arms, so it must never arm on a screen
    // with no tower to ride — the front door would consume the ceremony unseen).
    if (s === "tiers") this.armUnlockCelebration();
    this.syncMusic(s);
    if (s === "paused") this.pulse?.pause();
    else if (s !== "playing") {
      this.pulse?.dispose();
      this.pulse = undefined;
    } else if (!this.pulse && this.run?.levelIndex === 0 && !this.run.skydeck
        && (pulseMode === "on" || pulseMode === "reduced")) {
      this.pulse = new Pulse(this.canvas,
        pulseMode === "reduced");
    }
    this.renderOverlay();
    // Mid-hold the overlay is the dead bay's HUD and nothing else — its rail
    // buttons belong to a bay that is already over, and the buttons that
    // should answer a tap here have not mounted yet. Taps are refused for that
    // beat rather than landing on the wrong control; the hold's own timer
    // restores this the moment the modal arrives.
    this.overlay.style.pointerEvents =
      s === "playing" || this.endScrimTimer !== null ? "none" : "auto";
  }

  /**
   * One bed per context, switched from the single choke point every screen
   * change already passes through. playMusic() ignores a repeat of what's
   * already playing, so walking between the out-of-run screens keeps the one
   * lounge bed running instead of restarting it at every menu.
   *
   * The Deep Run gets a LADDER rather than one bed (run.ts's bayMusic): it is a
   * ten-bay arc, and the score should travel with it instead of looping a
   * single track across the whole thing. Each Contract slot has its own song at
   * every tier, selected at startContract and read from `contractMusic` here.
   */
  private syncMusic(s: AppState): void {
    // The wind belongs to a bay being PLAYED. syncHud is what drives it and
    // syncHud only runs while playing, so without this a pause would freeze the
    // bed at whatever gust it was on and hold it under the pause card — the
    // same class of bug as a stinger left ringing under a bed.
    if (s !== "playing") stopWind();
    switch (s) {
      // Clearing a bay stops the bed and rings out over silence. Which
      // celebration you get is the run's own milestone logic: isRefitBay is
      // true on bays 3, 6 and 9 — the ones that open the shop — so the bigger
      // refit theme marks a checkpoint and the shorter one marks a bay.
      //
      // Asked of the RUN (run.ts's refitAfterBay), so a bay whose stop will not
      // open does not ring the shop's fanfare over a door that stays shut. That
      // predicate now answers for the SHELF as well as the schedule — a rig the
      // yard has nothing to sell skips the stop entirely — so the smaller
      // celebration follows the skip with nothing here to change. Which is the
      // whole point of asking the run rather than the bay number: the fanfare
      // and the routing read one rule.
      case "bayclear":
        playStinger(
          this.run
            && (refitAfterBay(this.run, this.run.levelIndex)
              // +1 because the run has NOT advanced yet at this state (see
              // afterBayClear): the clause about to arm is the next bay's.
              || this.clauseAt(this.run.levelIndex + 1) !== null)
            ? "refit"
            : "bayClear",
        );
        return;

      // …and keeps ringing across the refit and the hazard draft, which follow
      // within 1.7s. Deliberately NOT a music change: swapping in another
      // stinger here cut the celebration off a second and a half in and read as
      // a second, unexplained cue on the screen change. The player picks a
      // hazard in whatever silence is left once the sting ends.
      case "refit": case "draft": return;

      case "lost": playStinger("gameOver"); return;

      // A CLEARED CONTRACT IS NOT A LOSS. This shared a branch with "lost" and
      // therefore rang the run's funeral over a banked milestone — the one
      // screen in the app whose music argued against what the card in front of
      // the player said. The drill screen below has always got this right; a
      // Contract simply never got the same treatment.
      //
      // Its own stinger rather than bayClear's, because the two are different
      // sizes: a daily side-job is not a cleared bay of a Deep Run, and lending
      // it the bay's fanfare would flatten the ranking between them.
      case "contract-end":
        playStinger(this.game?.status === "won" ? "contractClear" : "gameOver");
        return;
      // A drill's verdict, in the voice the verdict deserves: a cleared lesson
      // rings out like a cleared bay, and a failed one gets the bay-clear
      // stinger's absence rather than the run's funeral — nothing ended, and a
      // game-over cue would say the opposite of what the card says.
      case "drill-end":
        if (this.game?.status === "won") playStinger("bayClear");
        else { stopStinger(); playMusic("menu"); }
        return;
      // THE GRADUATION FLIGHT RINGS LIKE THE BAY IT IS. It is Tier 1 bay 1, so
      // its clear takes bayClear's own fanfare rather than a lesson's — the
      // ranking this switch is built on (a daily side-job is not a cleared bay
      // of a Deep Run) puts the exam on the bay's side of that line.
      case "exam-clear": playStinger("bayClear"); return;
      case "won": playStinger("gameOver2"); return;

      case "playing":
        // A resume first: if the pause below suspended a mid-bay piece
        // (timeFinal over overtime, brokeSettle over the broke grace), hand it
        // back at the position the frozen game clock kept for it, and touch
        // nothing else — the piece's own contract (stopped bed, muted bed)
        // is exactly as it left it.
        if (resumeMidBayStinger()) return;
        stopStinger();
        playMusic(this.contractMusic ?? bayMusic(this.run?.levelIndex ?? 0));
        return;

      case "paused":
        // Keep the bay's bed and position: replacing it with the menu theme
        // restarted the same song from zero every time play resumed.
        // Mid-bay stingers still freeze with the game clock.
        suspendMidBayStinger();
        return;

      // A tutorial failure gets the SAME treatment, and pointedly not "lost"'s
      // game-over sting: the run has not ended, the bay is about to be handed
      // straight back, and a funeral cue would tell the player the opposite of
      // what the card in front of them says.
      // The seal notice joins them, from either side. Opened over a paused bay
      // it IS the pause; opened over the loss card it cuts the game-over sting
      // short, deliberately — the run is not what the player is listening to
      // any more, they are reading a price, and a funeral playing under a
      // decision is the game arguing for one of the answers.
      case "coach-fail":
      // …AND THE EXAM'S FAILURE takes the tutorial failure's treatment for the
      // tutorial failure's reason, stated three lines down: nothing ended, the
      // bay is about to be handed straight back, and a funeral cue would tell
      // the player the opposite of what the card in front of them says.
      case "exam-fail":
      case "seal-break":
        // The two mid-bay pieces are the exception to stop-and-lounge: they
        // score windows the game clock owns (overtime's cue floor, the broke
        // grace), and pausing freezes those windows. Stopping the piece here
        // meant resume restarted the bay bed while the floor ran on in
        // silence — reported by codex on this PR — so the piece is PAUSED
        // with the clock instead, and no lounge plays over the held breath.
        // Every other stinger keeps the old treatment.
        if (suspendMidBayStinger()) return;
        stopStinger();
        playMusic("menu");
        return;

      // Everything out-of-run shares the menu bed — except the one visit to the
      // home screen where a tier has just opened, which gets the ceremony's own
      // stinger for the length of the ride and the tail after it.
      //
      // It used to BORROW `contract-rare` here — the daily Contract's 1-in-20
      // special — which meant the biggest progression moment in the game played
      // a track the player associates with a side-job. A stinger rather than a
      // bed because that is what this is: a thing that marks a moment and then
      // plays on under the screen that follows, exactly like bayClear.
      //
      // No stopStinger on the celebrating path: syncMusic runs on every state
      // change, and playStinger already no-ops when the piece it is handed is
      // the one playing, so the ceremony survives a re-render. `celebrating` is
      // only ever true on the tier hub (setState clears it on the way out), so
      // this cannot leak the fanfare onto the Workshop or the Contract board.
      default:
        if (this.celebrating) { playStinger("unlockFanfare"); return; }
        stopStinger();
        playMusic("menu");
    }
  }

  /** Turn a congestion tier into a cue level. Normalised against the bay's own
   *  ladder rather than a hardcoded 2, so adding a third rung re-spaces the cue
   *  instead of pinning the new worst tier alongside the old one. */
  /**
   * THE SHOT THAT DID IT, on top of the clear rather than instead of it.
   *
   * EXCELLENT is the game's one statement that a row was closed DELIBERATELY,
   * and it needs three things at once (grades.ts): the row closed within 100ms
   * of the landing that closed it, the player's own shipment was in the row —
   * a row the press ground shut on its own is not a shot — and the bay was not
   * congested, since congestion caps the grade at SWEPT. It pays 1.5x, the
   * highest multiplier in the game, and until now it was silent.
   *
   * playLineClear cannot carry it: that is one file at four rates keyed to LINE
   * COUNT, and the grade is an orthogonal axis — a four-row sweep ground out
   * over three strokes and a single row closed on the shot sound identical.
   *
   * Fired on the TALLY, not on a headline grade, so any excellent row in the
   * crush earns it; and ONCE however many there were, because this is praise
   * for the shot and the crush was one shot. The congestion gate is what keeps
   * it rare enough to stay praise: it can only ever ring in a clean bay.
   */
  private excellenceCue(g: GradeTally): void {
    if (g.excellent > 0) playFx("excellentClear", { gain: 0.55 });
  }

  private setCongestion(tier: number, tiers: number): void {
    if (tier > 0 && this.run && !this.run.sandbox && !this.run.congestionSeen) {
      this.run = { ...this.run, congestionSeen: true };
    }
    this.congestion = tiers > 0 ? Math.min(1, Math.max(0, tier / tiers)) : 0;
    if (this.state === "playing") setCongestion(this.congestion);
  }

  private finePointer(): boolean {
    return window.matchMedia?.("(pointer: fine)").matches ?? false;
  }

  /** The pad family currently published, so a swap between two pads of the SAME
   *  family costs nothing (see onPadIdentified). Null until a pad announces
   *  itself, which is also the disconnected state. */
  private padFamily: PadFamily | null = null;

  /**
   * A pad appeared, vanished or was swapped (GamepadHooks.onPad) — publish WHICH
   * FAMILY it is, and re-letter anything already on screen that was drawn in the
   * other one.
   *
   * Two consumers of the family, and they need it at different moments.
   * bindings.ts's padLabel speaks the connected pad's own vocabulary from here,
   * so the pause card and the Controls screen stop telling a DualSense owner to
   * press LB; and app.css picks one of the two pad marks the rail's legends
   * always carry (components.ts's railLegendHTML), so the rail re-letters with
   * no re-render at all — which matters because the HUD's instruments animate
   * and a rebuilt element restarts its animation.
   *
   * THE RE-LETTERING IS THE HALF THAT ORDERING ALONE DOES NOT BUY, and it is
   * here because both failures are real. Called from inside the poll, this now
   * runs before onActivity, so the FIRST render of a newly-announced pad is
   * already in its own vocabulary. But a pad SWAPPED for one of the other
   * family — unplug an Xbox pad, plug in a DualSense — arrives with the profile
   * already "gamepad", and setProfile returns early on an unchanged profile, so
   * nothing would repaint the strip, the card or the coach. Both paths now end
   * in the same patch (relabelHintSurfaces), so the surfaces cannot be left
   * speaking for a controller that is no longer attached. (Codex review, PR
   * #174.)
   *
   * KEYED ON THE FAMILY, NOT THE ID. Two Xbox pads swapped for each other are a
   * new `Gamepad.id` and the identical vocabulary; repainting three surfaces for
   * that would be work nobody can see. A disconnect (family null) does repaint:
   * bindings.ts falls back to the standard mapping's Xbox lettering, and leaving
   * PlayStation marks on screen for a pad that has gone would be the same lie in
   * the other direction.
   *
   * NO ATTRIBUTE AT ALL when nothing is connected, which is the one place this
   * hook departs from the app's "every root hook names its state" convention
   * (see applySystemCursor). The rail's pad marks are gated on the attribute's
   * PRESENCE because "no pad" is not a third vocabulary to draw — it is the
   * reference not being drawn, and `[data-pad]` says exactly that in one
   * selector where a written "none" would need a :not() on every rule.
   */
  private onPadIdentified(id: string | null): void {
    const family = padFamilyFromId(id);
    if (family === this.padFamily) return;
    this.padFamily = family;
    setPadFamily(family);
    if (family) document.documentElement.dataset.pad = family;
    else delete document.documentElement.dataset.pad;
    // Only the pad's own surfaces speak pad; a keyboard player with a
    // controller plugged in behind them has nothing here to re-letter.
    if (this.profile === "gamepad") this.relabelHintSurfaces(this.profile);
    // The Controls screen is the one surface that is a full render rather than
    // a patch: its Detected chip and every row of the gamepad tab's binding
    // table are padLabel text. Never mid-capture — a re-render there would
    // throw away the row that is waiting for a press (onCapture renders it
    // itself, once the press has landed).
    if (this.state === "controls" && !this.rebinding) this.renderOverlay();
  }

  /**
   * Repaint every TEXTUAL surface that renders control labels, in place.
   *
   * Extracted from setProfile because two different events invalidate the same
   * three nodes: the input family changing (keyboard -> gamepad) and the pad
   * FAMILY changing under an unchanged input family (an Xbox pad swapped for a
   * DualSense). Both end here so neither can grow its own half-copy of the
   * list, which is exactly how one of them ends up missing the coach card.
   *
   * PATCHED, NEVER RE-MOUNTED: a HUD rebuilt wholesale restarts every animation
   * in it, and the per-frame sync is holding live references into the panel.
   * The rail's legends are deliberately NOT in this list — they carry both pad
   * families in the markup and CSS picks one off <html data-pad>, so they need
   * no repaint at all.
   */
  private relabelHintSurfaces(p: InputProfile): void {
    const g = this.game;
    if (!g) return;
    const owned = {
      bond: g.bondCharges > 0,
      demo: g.level.bombCharges > 0,
      // The BAY'S grant, not what is left in hand — see setProfile's note.
      thaw: g.level.thawCharges > 0,
      auto: g.level.autoLaunchMs > 0,
    };
    // The pause modal's reference block re-labels this way — a pad picked
    // up while paused should read pad hints before play resumes.
    const pauseKeys = this.overlay.querySelector("#pause-keys");
    if (pauseKeys) {
      pauseKeys.outerHTML =
        S.pauseKeysHTML(p, owned, this.bayRetryOffered(), this.settings.wheelRotates);
    }
    if (this.tutorialStep !== null && this.state === "playing") {
      this.mountCoach(S.coachHTML(this.tutorialStep, g.level, p));
    }
    // Flight School's deck, on the same terms and in the same place — the two
    // can never both be up (startLesson clears tutorialStep, and the old coach
    // only ever runs on a Deep Run bay), but they are mounted separately
    // because they carry different copy and a different eyebrow.
    if (this.lesson && this.lessonCard !== null && this.state === "playing") {
      this.mountCoach(S.lessonCardHTML(
        this.lesson, schoolStepOfFlight(this.lessonIndex), this.lessonCard, this.lessonTotal, p,
      ));
    }
    this.syncRevealStage();
  }

  /** Flip the input family (D2) and refresh every surface that renders from
   *  it: the <html data-profile> hook, the HUD's hint strip, and the coach's
   *  current card — all patched in place (relabelHintSurfaces), because a
   *  profile flip mid-bay must not re-mount the HUD the per-frame sync is
   *  patching. */
  private setProfile(p: InputProfile): void {
    const changed = this.profile !== p;
    this.profile = p;
    document.documentElement.dataset.profile = p;
    if (!changed) return;
    // A pad's first press can arrive with any screen already up — the moment
    // the profile flips is the moment that screen needs a focus to steer. The
    // flag makes that same press SPEND itself on the landing (onPadUiButton):
    // the press that woke the pad on the end modal must not also press the
    // freshly-focused Play again.
    if (p === "gamepad") {
      this.padWokeAt = performance.now();
      this.syncPadFocus();
    }
    // The BAY'S ability grant, the fade state and the three patched nodes all
    // live in the shared relabel — a pad family change needs exactly the same
    // repaint and must not carry a second copy of the list.
    this.relabelHintSurfaces(p);
  }

  /** The left-handed rail (Controls → touch): the solver reserves its snug
   *  band on the chosen side (layout.ts setRailSide) and the CSS mirrors the
   *  column off <html data-rail-side>. */
  private applyRailSide(resize = true): void {
    const side = this.settings.leftHandRail ? "left" : "right";
    setRailSide(side);
    document.documentElement.dataset.railSide = side;
    if (resize) this.onResize();
  }

  /** Settings → System Pointer: hand the cursor back to the OS.
   *
   *  Published as <html data-system-cursor> and read by ONE block in
   *  styles/cursors.css, which restates all four surfaces in plain keywords —
   *  the same list the forced-colors override uses, emitted from the same
   *  place in the generator. Nothing here decides which cursor anything gets;
   *  it only says which of the two vocabularies the stylesheet is speaking.
   *
   *  A WRITTEN "off" RATHER THAN A DELETED ATTRIBUTE. `[data-system-cursor]`
   *  as a bare presence test would work, but the app already publishes three
   *  root hooks this way (data-profile, data-rail-side, data-layout) and every
   *  one of them names its state — a hook you can read in devtools and know
   *  the answer to, rather than one you have to know the absence convention
   *  for. It also costs nothing: the CSS matches on the value.
   *
   *  No resize, no re-render: a cursor is not layout, and the switch is flipped
   *  from a Settings pane whose other rows must not be rebuilt under a pointer
   *  that is still resting on them (see onToggle). */
  private applySystemCursor(): void {
    document.documentElement.dataset.systemCursor = this.settings.systemCursor ? "on" : "off";
  }

  /** The Scanlines switch, spent on the class app.css has always had and
   *  nothing ever wrote (`crt-off` on <body>, see the CRT block there).
   *
   *  On BODY rather than on the root, because that is the selector the
   *  stylesheet already documents and re-homing it would change the overlay's
   *  contract for no gain. A presence toggle rather than a named
   *  `data-scanlines="on|off"` for the same reason: unlike the cursor's hook
   *  this one existed first, and the setting is what finally reaches it. */
  private applyScanlines(): void {
    document.body.classList.toggle("crt-off", !this.settings.scanlines);
  }

  /** Rail slot budget, latched per run. Abilities only ARRIVE at drafts, but
   *  their rail triggers can also VANISH mid-bay (a spent-down Bond Breaker
   *  stock hides its button, see hudOpts's bondBreakerOwned), and letting the
   *  budget shrink then would let the layout MODE flip — a field resize in the
   *  middle of play. Latching to the run's high-water mark keeps the geometry
   *  stable; a new run (or contract) resets it. */
  private railKey: object | null = null;
  private railSlotsLatch = RAIL_SLOTS_BASE;

  /** Back at the menu there is no rail, so the budget returns to the base
   *  buttons — a heavily drafted run must not keep pricing the menu's attract
   *  field after it ended. */
  private resetRailBudget(): void {
    this.railKey = null;
    this.railSlotsLatch = RAIL_SLOTS_BASE;
    const slots = railSlotsFor({
      bond: false, demo: false, thaw: false, auto: false,
      fullscreen: fullscreenButtonShown(),
    });
    if (slots !== getRailSlots()) {
      setRailSlots(slots);
      this.onResize();
    }
  }

  /**
   * Is the plant showing the LINES readout — a goal over a supply — rather than
   * the Deep Run bankroll one?
   *
   * True for every Contract and for a lines-shaped drill, false for a run and
   * for the two ECONOMY drills, whose whole lesson is the bankroll readout.
   *
   * One predicate rather than two conditions written out twice, because the two
   * places that ask are the two halves of ONE panel: hudOpts decides which
   * shape to render, and syncHud patches that shape every frame. If they ever
   * disagreed the panel would be built as one thing and updated as another —
   * `#hud-score` written with a dollar figure into a slot labelled Lines.
   */
  /**
   * The number a Flight School bay's goal bar counts UP TO.
   *
   * `objectiveLines` on the six lessons that are graded on rows, and the goal's
   * own count on the three that are not: a well lesson asks for rows in ONE
   * crush, the timing lesson for graded rows, the streak lesson for a streak
   * length (level.ts's LessonGoal). All three set objectiveLines to 0, and a
   * goal bar reading "/ 0" is worse than no goal bar at all.
   *
   * The matching numerator is Game.objectiveCurrent: unlike total rows, it
   * counts only the timing bands or streak the lesson actually asks for.
   */
  private lessonGoalCount(g: Game): number {
    const goal = this.lesson?.goal;
    if (!goal) return g.level.objectiveLines;
    if (goal.kind === "atOnce") return goal.lines;
    if (goal.kind === "grade") return goal.count;
    return goal.to;
  }

  /**
   * THE BAY-NOTE ROW on a post-Workshop lesson (screens.ts's `bayGoal`).
   *
   * These bays draw the Deep Run readout, whose headline figure is Funds against
   * Target — so the lesson's TEACHING goal, which is the other half of what the
   * bay is judged on (game.ts's objectiveMet), needs a row of its own. It takes
   * the one a Deep Run fills with its ratchet tally, which on a lesson would
   * read "0 —" forever.
   *
   * LIVE WHERE THERE IS SOMETHING TO COUNT, static where there is not. Eight of
   * the nine lessons have a goal with a numerator; the bankroll bay is won on
   * money alone, so its row states the bay's conditions the way a Contract's
   * does rather than counting to nothing.
   *
   * Null on every other bay in the game, which is what leaves the notch tally
   * and the Contract conditions row exactly as they were.
   */
  private lessonBayGoal(g: Game): { label: string; value: string } | null {
    const lesson = this.lesson;
    if (!lesson || !lessonHasEconomy(lesson)) return null;
    const goal = this.lessonGoalCount(g);
    if (goal <= 0) return { label: "Bay", value: lesson.conditions };
    return {
      label: "Goal",
      value: `<span id="hud-taskn">${g.objectiveCurrent}</span>/${goal} ${lesson.goalLabel ?? "rows"}`,
    };
  }

  private linesBay(g: Game): boolean {
    // A FLIGHT SCHOOL BAY IS ONE TOO — up to the Workshop. Lessons 1 to 4 have
    // a goal and a shipment supply and no money at all, which is exactly the
    // two columns the Contract block draws.
    //
    // FROM LESSON 5 THEY ARE NOT. Every bay above the shop carries the Deep Run
    // economy (school.ts's lessonHasEconomy), and the readout that economy
    // wants is the Deep Run one: Funds against Target, the shots the bankroll
    // still buys, the launch price on the rail and the chain ladder. That is
    // also the readout the exam and every bay after it will show, so the panel
    // the player learns on the second half of the ladder is the panel they keep
    // — the shop is the moment the HUD becomes the real HUD. The lesson's own
    // teaching goal does not go missing with the Contract block: it moves to
    // the bay-note row (screens.ts's `bayGoal`), which is where a Contract
    // states its conditions and where a Deep Run states its notches.
    //
    // `objectiveLines` alone was never the test, because the lessons graded on
    // a LessonGoal set none — a well lesson counts rows in one crush, not rows
    // in total (level.ts's LessonGoal).
    if (this.lesson) return !lessonHasEconomy(this.lesson);
    return this.contract !== null || (this.drill !== null && g.level.objectiveLines > 0);
  }

  /**
   * The seal state the bay-retry controls wear, or null where the run has no
   * seal question (run.ts's sealStateFor: Tier S, the Skydeck) and on every
   * screen with no run behind it at all (a Contract, a drill).
   *
   * ONE READ FOR EVERY DOOR. Three controls can start a bay retry — the pause
   * modal's Restart Bay, the held ⏸ and the loss card's Retry Bay — and the
   * gate that confirms the press reads the same function (requestBayRetry via
   * retryBreaksSeal). Routing all of them through this getter is what keeps a
   * button from advertising a price the gate will not charge, which is the
   * class of bug review has already caught once here (the sealed-Mark re-fly,
   * codex PR #135).
   */
  private sealFace(): { state: SealState; mark: number } | undefined {
    if (!this.run) return undefined;
    const state = sealStateFor(this.run, this.meta.sealedMarks);
    return state ? { state, mark: this.run.mark } : undefined;
  }

  /**
   * The Quit gate the pause card wears, or undefined where quitting costs
   * nothing — bay 1, Tier S (run.ts's quitLosesProgress), and every screen with
   * no run behind it at all (a Contract, whose failure is free and whose retry
   * is free; a drill, which is a lesson).
   *
   * ONE READ FOR ONE DOOR, written as a getter for the reason sealFace above
   * is: the button's face and the gate that decides whether a press is
   * swallowed (requestQuitRun) have to answer the same question, and a second
   * copy of the test is how a card ends up armed against a press nothing stops.
   */
  private quitFace(): { armed: boolean; bayNum: number } | undefined {
    const run = this.run;
    if (!run || !quitLosesProgress(run)) return undefined;
    return { armed: this.quitArm.armed, bayNum: run.levelIndex + 1 };
  }

  /**
   * Whether a bay retry is offered on this screen at all (run.ts's
   * bayRetryable) — false only on the Skydeck, which is permadeath.
   *
   * ONE READ FOR EVERY DOOR, the same discipline sealFace keeps for the price.
   * Three surfaces show the gesture (the pause card's Restart Bay, the ⏸ hold's
   * accessible name, the hint strip's "hold pause to restart") and two perform
   * it (startPauseHold, restartBay), and all five read this. A control that
   * advertises a retry requestBayRetry will refuse is the same class of bug as
   * a control that advertises a price the gate will not charge — and that one
   * has already been shipped here once (codex PR #135).
   *
   * TRUE WITH NO RUN. A Contract and a drill both re-deal from their own seed
   * (resetBay's branches) and neither is permadeath, so absence of a run is not
   * absence of a retry.
   */
  private bayRetryOffered(): boolean {
    return !this.run || bayRetryable(this.run);
  }

  /**
   * …and whether the retry the pause card offers is the whole RUN rather than
   * this bay (run.ts's retryIsWholeRun) — true only on the first bay of a
   * ladder run, where a bay restart charges the seal to hand back a bay with
   * nothing behind it and Quit → Start Run does the same job for free.
   *
   * FALSE WITH NO RUN, which is the opposite default to bayRetryOffered above
   * and is the honest one: a Contract and a drill have no run to hand back at
   * all, so their pause card keeps the bay retry (their own re-deal, free) that
   * it always had.
   */
  private runRetryOffered(): boolean {
    return !!this.run && retryIsWholeRun(this.run);
  }

  /** Shared hudHTML() input for every state that renders the HUD — keeps the
   *  bay/time/next-piece fields consistent across playing/paused/draft/end.
   *  Also the one choke point where the rail's button set is decided, so it
   *  feeds the layout solver's slot budget (see railSlotsLatch above) as a
   *  side effect — every mount of the HUD re-solves with the real loadout. */
  /**
   * The chain ladder's whole state, off the live Game (screens.ts's
   * chainLadderHTML).
   *
   * ONE derivation, read by BOTH the mount render (hudOpts) and the live patch
   * (syncHud). They have to agree exactly: the panel is re-rendered wholesale
   * mid-bay and patched every frame in between, and a mount that derived the
   * ladder differently from the patch would show one ladder behind the pause
   * card and a different one the frame after it closed. It is the same reason
   * hudOpts asks `linesBay` for the contract block rather than inferring the
   * mode — the panel cannot be built as one shape and updated as another.
   */
  private chainState(g: Game): S.ChainState {
    return {
      // THE STREAK THIS BAY IS ABOUT (game.ts's chainCount), which is the payout
      // combo everywhere except a SET PIECE Contract, where it is the run of
      // TIMED crushes the card asks for. The ladder sits directly under that
      // bay's goal bar, and a rung lighting on a swept crush while the bar
      // stood still would be the panel contradicting itself in two adjacent
      // rows.
      combo: g.chainCount,
      // The tier in force RIGHT NOW, which is what the readout is describing —
      // not game.ts's latched stepPileTier, which exists to price a clear
      // against the bay as it stood before the crush removed the cubes.
      tierIdx: g.pileTier ? g.level.pileTiers.indexOf(g.pileTier) : -1,
      capMult: g.pileTier?.payMult ?? 1,
      // The BASE line price, not a congested one: the ladder prices the next
      // crush through payoutMult itself, which is where the congestion cap
      // belongs and where the payout already applies it.
      scorePerLine: g.level.scorePerLine,
      full: g.fullChain,
      // HOW FAR THIS BAY CAN GO, solved off its own economy rather than drawn
      // as a constant (level.ts's chainRungsFor). Read from the LEVEL, so a bay
      // whose target or line price was moved by a ratchet, the Skydeck's rates
      // or a lesson's own dials draws the ladder that bay actually has.
      rungs: chainRungsFor(g.level),
    };
  }

  private hudOpts(g: Game): Parameters<typeof S.hudHTML>[0] {
    // THE RUN'S RIG, NOT THIS BAY'S HAND. The budget used to be read off the
    // live Game — `bondCharges > 0` and the three level grants — which is the
    // right question for "is the button on screen" and the wrong one for "how
    // big is a button". A run that opens at three slots and reaches six as its
    // triggers come up re-prices the column twice on a landscape phone: the
    // solver hands back 60px, then 52.3px, then 48.8px, and because the rail
    // is top-anchored the rotate pair — the two controls a thumb lives on —
    // walks up the glass, on the OnePlus 12 from a 140px top edge to 118px,
    // mid-bay. That is the same complaint the `justify-content: flex-start` in
    // app.css's `.side-rail` was written against ("the rotation buttons change
    // position and it's annoying"); anchoring fixed the halving, and this
    // fixes the resize.
    //
    // The rig is the honest constant because the yard cannot widen it: a refit
    // RAISES a track the ship already carries and refuses tier 0
    // (upgrades.ts's yardHasStock), so the set of ability triggers a run can
    // ever mount is settled the moment it launches. Asking the tiers rather
    // than the charges therefore prices the whole run at bay 1 and never
    // again.
    //
    // OR'd with the live grant rather than replacing it, because a bay can be
    // handed charges by something that is not the rig at all — a Contract's
    // config, a lesson, the sandbox — and those modes carry no `run` to ask.
    // There the expression degrades to exactly what it used to be, which is
    // correct for them: a single bay is already "once per run".
    //
    // WHY NOT RAIL_SLOTS_MAX, the other way to make the size constant:
    // measured on the iPhone 13 mini (780x360, 50px cutout insets), pricing
    // every run at eight slots puts the solver in "tall" — field scale 0.3764
    // against 0.4656, a 596x335 field down to 482x271 — for buttons most runs
    // never mount. That is the worst-case budget layout.ts's RAIL_SLOTS_MAX
    // note already records as the thing the loadout reform removed, and taking
    // it back to steady one button size would be paying a fifth of the play
    // area for it.
    const tiers = this.run?.tiers;
    const slots = railSlotsFor({
      bond: (tiers?.bonds ?? 0) > 0 || g.bondCharges > 0,
      demo: (tiers?.demolition ?? 0) > 0 || g.level.bombCharges > 0,
      // The BAY'S grant, not what is left in hand — the demo idiom, and here it
      // carries the Skydeck rule for free. levelForRun writes level.thawCharges
      // from the run's stock at bay start, so a ladder bay that spends its rack
      // still shows a "x0" trigger it knows will refill, while a Skydeck run
      // that has spent the lot opens its NEXT bay at 0 and the trigger is gone
      // for the rest of the run. The rig term above is what keeps the BUDGET
      // steady across that disappearance.
      thaw: (tiers?.thaw ?? 0) > 0 || g.level.thawCharges > 0,
      auto: g.level.autoLaunchMs > 0,
      fullscreen: fullscreenButtonShown(),
    });
    const key: object = this.run ?? g;
    if (key !== this.railKey) {
      this.railKey = key;
      this.railSlotsLatch = slots;
    } else {
      // A BACKSTOP THAT MUST NEVER FIRE, kept rather than deleted. With the
      // rig terms above the first call of a run already counts every trigger
      // the run can mount, so this max is the answer to "what if some future
      // bay grants an ability from a source the seed cannot see" — and it
      // answers it by growing the budget, which costs a resize, rather than by
      // overflowing the column off the glass (app.css's `.side-rail .icon-btn`
      // is `flex: none` precisely so an under-budget column overflows visibly
      // instead of shrinking its buttons under the 44px floor).
      this.railSlotsLatch = Math.max(this.railSlotsLatch, slots);
    }
    if (this.railSlotsLatch !== getRailSlots()) {
      setRailSlots(this.railSlotsLatch);
      this.onResize();
    }
    return {
      beltPreview: g.beltPreview,
      // The transport's first queue slot (canvas A5): what the cannon is
      // holding, at its live rotation — a bomb tile while one is armed,
      // because that is what the next trigger pull actually fires.
      loaded: {
        bomb: g.bombArmed,
        type: g.cannon.currentType,
        quarterTurns: g.cannon.quarterTurns,
        empty: false,
        // Never hidden, even on a Blackout Contract. That variant darkens what
        // is COMING, not what is loaded — a bay that hides the piece in the
        // muzzle is not asking the player to manage risk, it is asking them to
        // guess (see game.ts's beltPreview).
        hidden: false,
        material: g.cannon.currentMaterial,
      },
      // The Skydeck flies Mark 10's numbers but is not Tier 10 to the player —
      // the banner's plate and its accessible label follow the tower's naming
      // (tierPlateHTML wears the Sky face for this sentinel), not the run's
      // internal mark.
      // …AND THE GRADUATION FLIGHT WEARS TIER 1'S, because that is the bay it
      // is (run.ts's levelForGraduation). Without it the exam is the one bay in
      // the school that claims to be a real Deep Run bay and renders its banner
      // without the plate every real one carries — on the flight whose whole
      // point is that the player is finally flying the thing.
      tier: this.run ? (this.run.skydeck ? S.SKYDECK_TIER : this.run.mark)
        : this.graduation ? 1 : null,
      profile: this.profile,
      // The strip's transience (armKeyHints): every HUD mount has to carry the
      // current fade state, or a pause/draft round-trip would resurrect it.
      target: g.target,
      score: g.score,
      // launchCostNow, not level.launchCost: under a congestion tier the shot
      // is priced above the bay's base rate (level.ts's PILE_TIERS), and the
      // whole mechanic depends on the player seeing the price BEFORE they fire.
      // A surcharge you only discover from a faster-falling bankroll teaches
      // nothing except that the game is cheating.
      launchCost: g.launchCostNow,
      // The ladder MOUNTS LIVE (see chainState above and screens.ts's `chain`
      // option): this render is as likely to be a pause card going up mid-run
      // as it is the first frame of a bay, and a ladder that mounted at rest
      // would wipe the streak on screen every time one did.
      chain: this.chainState(g),
      bayNum: (this.run?.levelIndex ?? 0) + 1,
      timeLimitSec: g.level.timeLimitSec,
      timeLeftMs: g.timeLeftMs,
      pieceSize: g.level.pieceSize,
      // Owned == charges in hand: the Bond Breaker stock is a consumable run
      // resource now (see startLevel), so a spent-down stock hides the trigger
      // rather than leaving a dead button on the rail.
      bondBreakerOwned: g.bondCharges > 0,
      autoloaderOwned: g.level.autoLaunchMs > 0,
      bondCharges: g.bondCharges,
      demoOwned: g.level.bombCharges > 0,
      bombCharges: g.bombCharges,
      thawOwned: g.level.thawCharges > 0,
      thawCharges: g.thawCharges,
      ratchets: this.run?.ratchets ?? {},
      // Only on the bay the clause actually applies to (run.ts's levelForRun
      // guards the same boundary): it is banked at the draft BEFORE that bay,
      // and a HUD that named it any earlier would be advertising a pressure
      // the bay on screen is not under.
      final: this.run && this.run.levelIndex === RUN_LEVELS - 1 ? this.run.final : null,
      // THE EXAM AND THE POST-WORKSHOP LESSONS FLY THE PLAYER'S SHIP, so the
      // build rack has to draw it. Both bays apply the rig to their config
      // (run.ts's levelForGraduation, school.ts's levelForLesson) and neither
      // has a RunState to read `tiers` off, so the rack was empty on the two
      // bays whose whole premise is that the purchase is aboard — which is how
      // the owner met it: *"i'm playing the bay but no reactor active in my
      // systems"*. Same safeLoadout the config was built from, so the plates
      // and the physics cannot disagree.
      //
      // Lessons 1 to 4 keep an empty rack, because they keep a stock ship.
      tiers: this.run?.tiers
        ?? (this.graduation || (this.lesson && lessonHasEconomy(this.lesson))
          ? safeLoadout(this.meta)
          : ({} as UpgradeTiers)),
      // THE RACK'S WIDTH (game/meta.ts's slotsFor) — how many boxes the row
      // draws, mounted systems first and open slots after.
      //
      // Read off META rather than off the run, which is worth a line because
      // every other run-shaped fact in this object is read off the run. The
      // slot count is not a run-shaped fact: it is a property of the RIG, it
      // cannot change while a run is in flight (the Workshop is a menu screen
      // and every door out of a run to the menu ends the run), and it is only
      // ever a FLOOR on the width — shipPlatesHTML draws every mounted system
      // whatever this says. So there is nothing for the run to remember, and
      // no field on RunState to forget to carry through advanceRun.
      //
      // Tier S is the exception the sandbox is entitled to: it builds its own
      // rig from sandbox.ts rather than from the loadout, so its rack is as
      // wide as the rig it was handed and the slot economy is not in the room.
      slots: this.run?.sandbox ? SLOT_CAP : slotsFor(this.meta),
      // The in-game fullscreen BUTTON: web only. False in the native shells and
      // on iPhone Safari (no working API) AND in the Electron desktop shell,
      // which uses F11 / ⌃⌘F and the Settings toggle instead — see platform.ts's
      // fullscreenButtonShown. hudHTML's param keeps its name; only the value
      // narrows.
      fullscreenSupported: fullscreenButtonShown(),
      // THE DIAL COLLAPSE (screens.ts's collapsingDial): the readout that ran
      // out crunches on every HUD render that follows the loss, which is what
      // makes it survive the re-render the run-end transition performs.
      //
      // Read off the GAME rather than latched in a field of this class, and
      // that is the whole reason there is nothing here to reset: a new bay is
      // a new Game whose status starts at "playing", so the hook cannot outlive
      // the bay that earned it, and no restart, retry or mode switch has to
      // remember to clear it.
      //
      // Deep Run only. A Contract has neither of these two dials — its panel
      // reads Lines/Goal and a supply count, and it runs without a clock — and
      // a drill is a lesson that has not been lost, only ended, so crushing a
      // readout under its verdict card would be teaching the wrong thing.
      lossReason:
        this.contract || this.drill ? null : g.status === "lost" ? g.lossReason : null,
      // A drill names itself in the banner and drops the tier row and the ship
      // rack (see screens.ts's `drill` opt for why all three go together).
      drill: this.drill?.drill
        ? { name: this.drill.drill.name }
        // A lesson names itself in the banner on the same terms, and drops the
        // tier row and the ship rack with it — neither means anything on a bay
        // that is not on the ladder.
        : this.lesson ? { name: this.lesson.name, kind: "Lesson" as const } : null,
      // The ⏸ hold restarts the bay, so the price of that gesture rides its
      // accessible name — the same words the two retry BUTTONS wear, from the
      // same read (sealFace). Null on a Contract or a drill, where this.run is
      // null and no seal is in play.
      seal: this.sealFace(),
      // …and on a run that may not restart a bay at all, the gesture goes out
      // of the name and out of the hint strip with it. See bayRetryOffered.
      restart: this.bayRetryOffered(),
      // THE EXAM NAMES ITSELF (screens.ts's `exam`). Everything else about the
      // bay stays the Deep Run's, because everything else about the bay IS the
      // Deep Run's.
      exam: this.graduation,
      // THE WEATHER for the banner's notch (screens.ts's windNotchHTML): ratios of
      // the bay's windMax, null on a calm bay so no notch is drawn. The steady
      // average is only revealed with the Weather Survey unlock (game/meta.ts).
      wind: g.level.windMax > 0
        ? {
          now: g.windNow / g.level.windMax,
          avg: this.meta.unlocks.includes("survey") ? g.windAverage / g.level.windMax : null,
          assist: g.level.windAssist,
        }
        : null,
      bayGoal: this.lessonBayGoal(g),
      contract: this.lesson
        ? // A Flight School bay fills the Contract block for the reason a drill
          // does — it is that shape of bay — and its `goal` is the number the
          // lesson is actually judged on, which is not always a line count.
          // `objectiveLines` is 0 on the three lessons graded on a LessonGoal,
          // and a goal bar reading "/ 0" is worse than no goal bar, so those
          // lessons quote the goal they DO have.
          this.linesBay(g)
          ? {
              name: this.lesson.name,
              kind: "lines" as const,
              goal: this.lessonGoalCount(g),
              lines: g.objectiveCurrent,
              goalLabel: this.lesson.goalLabel,
              showCombo: this.lesson.reveal >= REVEAL.combo,
              hideReload: true,
              launchesLeft: g.launchesLeft === Infinity ? 0 : g.launchesLeft,
              remaining: [],
              lost: g.lostTotal,
              // The pass condition, in the slot the bay's complications live
              // in — one line, and it does not wrap (Lesson.conditions).
              conditions: this.lesson.conditions,
              tier: 1,
              progress: null,
            }
          : null
        : this.drill
        ? // A LINES-shaped drill fills the Contract block, because it is that
          // bay: a line goal and a launch budget, read out of exactly the same
          // two columns. The two ECONOMY drills deliberately fall through to
          // null — their whole lesson is the funds-against-target readout a
          // Contract block would replace. Same predicate syncHud patches
          // against, so the panel cannot be built as one shape and updated as
          // the other.
          this.linesBay(g)
          ? {
              name: this.drill.drill?.name ?? this.drill.name,
              kind: "lines" as const,
              goal: g.level.objectiveLines,
              lines: g.linesTotal,
              launchesLeft: g.launchesLeft === Infinity ? 0 : g.launchesLeft,
              remaining: [],
              lost: g.lostTotal,
              // The lesson, in the slot the bay's complications live in — a
              // player who paused mid-drill has to be able to re-read what they
              // are up against without leaving the bay. The HUD-length string,
              // not the card's sentence: this row is one line and does not wrap
              // (see DrillSpec.conditions).
              conditions: this.drill.drill?.conditions ?? "",
              tier: this.drill.tier,
              progress: null,
            }
          : null
        : this.contract
        ? {
            // The bay name and, when the Contract is a variant, what makes it
            // one. On the card the variant is a heading; in the plant readout
            // there is room for one line, so the two are joined — a player who
            // paused mid-bay has to be able to see WHICH rules they are under
            // without leaving the bay to re-read the card.
            name: this.contract.variant === "plain"
              ? this.contract.name
              : `${this.contract.name} · ${variantSpec(this.contract.variant).name}`,
            kind: this.contract.kind,
            goal: this.contract.goal,
            // The numerator of whatever the bay is judged on — rows on the two
            // line-counting kinds, the best run of timed crushes on a set
            // piece. One accessor rather than a branch here, for syncHud's
            // reason: the panel cannot be BUILT off one number and PATCHED off
            // another.
            lines: g.objectiveCurrent,
            // WHAT THE GOAL BAR IS COUNTING, on the one kind where it is not
            // lines. Left undefined elsewhere so the block keeps the label it
            // has always had.
            goalLabel: this.contract.kind === "setpiece" ? "Best streak" : undefined,
            // THE CHAIN LADDER IS THE PICTURE OF THE STREAK, so it renders on
            // exactly the Contract that has one. Every other Contract hides it
            // (screens.ts) because a Contract's clear pays no money and there
            // is no price for the row to quote; here the row is not quoting a
            // price at all, it is drawing how far along the run is — and
            // chainRungsFor makes it exactly N rungs long, so a full ladder and
            // a cleared card are the same picture.
            showCombo: this.contract.kind === "setpiece",
            // Whichever supply this Contract runs on — its shipment queue or
            // its launch budget. Exactly one of the two is finite (see
            // contracts.ts's levelForContract).
            launchesLeft:
              this.contract.kind === "pattern"
                ? g.piecesLeft
                : g.launchesLeft === Infinity
                  ? 0
                  : g.launchesLeft,
            remaining: g.piecesRemaining,
            // Cubes off the deck. On a lines Contract this is the launch
            // budget quietly draining — launchesFor priced the bay against
            // PLANNING_EFFICIENCY, and every cube lost is that margin being
            // spent. The panel renders it on lines Contracts only; see
            // screens.ts's hudHTML for why a pattern bay cannot use it.
            lost: g.lostTotal,
            conditions: this.contract.conditions,
            tier: this.contract.tier,
            // Only while THIS attempt would still bank the milestone the row
            // quotes — the same three-way gate recordContractClear settles on
            // (unclaimed, at the current tier, under the cap). The meta this
            // reads moves underneath the panel: recordContractClear advances
            // the tier BEFORE contract-end mounts its fresh HUD, so a clear
            // that completed a tier left the row advertising tier N+1's count
            // and salvage on a bay that is still tier N, and Play again
            // re-rendered that same wrong deal on every replay. Null here
            // makes the row say Practice instead (screens.ts).
            progress: (() => {
              const p = tierProgressFor(this.meta);
              const banks =
                !contractClaimed(this.meta, this.contract.id) &&
                this.contract.tier === p.tier &&
                p.contracts < TIER_CONTRACTS_REQUIRED;
              return banks ? p : null;
            })(),
          }
        : null,
    };
  }

  /**
   * The tier the Contracts board is dealt at — THE PARKED FLOOR's, not the
   * ladder's high-water mark.
   *
   * Everywhere below the roof those are the same number, because every ladder
   * floor deals `markUnlocked`'s board: a Contract tier is the Mark it teaches,
   * and parking the car on Tier 2 for a practice run must not hand back Tier
   * 2's Contracts, which earn nothing (meta.ts's recordContractClear gates its
   * milestone on `contract.tier === markUnlocked`).
   *
   * The SKYDECK is the one floor with a board of its own, and it is the one
   * floor where reading the parking is right rather than merely harmless. The
   * roof is not a rung — its Contracts pay no salvage and tick no tier by the
   * same rule quoted above, so there is nothing for a wrong board to cost the
   * player — and what it deals instead is the pentomino board (contracts.ts's
   * SKYDECK_CONTRACT_TIER). That is the owner's ask read literally: the
   * pentomino Contracts are AT this floor, reached by riding to it, the same
   * way the floor's run and its standing clauses are.
   *
   * Read through `towerState()` rather than off `pickedTier`, exactly as
   * runMark() is and for the same reason: towerState is the only thing that
   * clamps a stale or locked pick, so a save that went backwards cannot open
   * the roof's board through here. The `skydeck` half is belt-and-braces on top
   * of that clamp.
   */
  private contractsTier(): number {
    const state = this.towerState();
    return state.selected === S.SKYDECK_TIER && state.skydeck
      ? SKYDECK_CONTRACT_TIER
      : Math.min(markUnlocked(this.meta), this.fullGame() ? MARK_COUNT : FREE_TIER_LIMIT);
  }

  /** The day's Contracts at the parked floor's tier. Tier tracks the Mark
   *  ladder, so clearing a Mark opens harder Contracts — the loop's other half
   *  (see docs/DESIGN.md) — and the roof deals its own board (contractsTier). */
  private todaysContracts(): Contract[] {
    // THE SCHOOL DEALS ITS OWN BOARD, and it is one fixed card
    // (contracts.ts's schoolBoard). It is filtered here rather than inside
    // availableContracts because this is the app's ONE reading of "which cards
    // are on offer right now" — the screen, the tap that starts one, the
    // run-end card's "N still uncleared" and the next-card walk all come
    // through here, so the school's board reaching one of them and not the
    // others is not a state that can exist.
    if (!licenceDone(this.meta)) return schoolBoard();
    return availableContracts(
      this.contractsTier(), this.meta.claimedContracts, this.fullGame(), dailySeed(),
    );
  }

  /**
   * THE full-game gate — every trial limit in the app reads this one helper,
   * never isUnlimited() directly (that stays for purchase UI: the Settings
   * "owned" row and the menu chip must keep reporting what was BOUGHT).
   *
   * The desktop shell ships the full game as policy, not entitlement: the
   * Electron build has no store to sell the unlock through, and no workable
   * OAuth to recover a web purchase with (Google refuses embedded browsers) —
   * so its gates could only ever say "buy elsewhere and you still can't
   * restore it here". A build distributed by the owner's own hand is not a
   * trial funnel. Revisit if the desktop build ever gets a store (Steam).
   */
  private fullGame(): boolean {
    return isUnlimited() || isDesktop;
  }

  private contractAllowance(): { fullGame: boolean; remaining: number; store: boolean } {
    const fullGame = this.fullGame();
    return {
      fullGame,
      // Whether the spent state may offer the unlock at all — the same gate
      // pickTier makes before routing a locked floor to the paywall, and for
      // the same reason: presentPaywall returns silently with no SDK behind it.
      store: purchasesReady(),
      remaining: fullGame ? Infinity : Math.max(
        0, FREE_DAILY_CONTRACTS - claimedContractsOnDay(this.meta.claimedContracts),
      ),
    };
  }

  private storeState(): S.StoreState {
    return {
      available: purchasesReady(), unlimited: isUnlimited(), restorable: isNative,
      account: {
        available: this.auth.available,
        ready: this.auth.ready,
        label: this.auth.user ? accountLabel(this.auth.user) : null,
        providers: this.auth.providers,
        // F6: which kind of "no sign-in here" this is — a build with no client
        // ids, or an initialise that threw. The screen words them differently
        // and offers a retry for only one of them.
        unavailable: this.auth.unavailable,
        error: this.accountError,
      },
    };
  }

  /** The cheapest system the player could install next — what the contract
   *  end's salvage row names as the price the payout is walking toward
   *  (canvas A10). Null once everything the tier allows is installed. */
  private nextInstall(): { name: string; cost: number } | null {
    const next = INSTALLS
      .filter((i) => installAvailable(this.meta, i))
      .sort((a, b) => a.cost - b.cost)[0];
    return next ? { name: upgradeById(next.id)!.name, cost: next.cost } : null;
  }

  /**
   * The tier tower's state for this render (screens.ts's TowerState).
   *
   * Re-clamped every time, not just when the player taps: `markUnlocked` moves
   * the moment a tier completes, and the completion can happen on a screen
   * that is not this one (a Contract clear is the usual way). A car left
   * parked on a floor the player has since climbed past would quietly send the
   * next Deep Run at the OLD Mark — so an out-of-range pick is dropped rather
   * than carried, and the default is always the exam.
   *
   * The Skydeck opens on meta.ts's skydeckOpen — the whole ladder beaten AND
   * every Mark sealed. It used to be `mark >= MARK_COUNT` alone; the seal half
   * is new, and the argument for it is in meta.ts beside the predicate.
   */
  private towerState(): S.TowerState {
    const unlocked = markUnlocked(this.meta);
    const fullGame = this.fullGame();
    const skydeck = fullGame && skydeckOpen(this.meta);
    // THE CAR STARTS IN THE LOBBY while the licence is owed, because that is
    // the only floor the player can fly and a tower that opened parked on a
    // locked one would be offering a button it then refuses. The pick below can
    // still move it — every floor is tappable, and reading a locked floor's
    // terms is a real thing to want — but the DEFAULT is where the game is.
    const selected = licenceDone(this.meta)
      ? Math.min(unlocked, fullGame ? MARK_COUNT : FREE_TIER_LIMIT)
      : S.LICENCE_TIER;
    const state: S.TowerState = {
      unlocked, selected, skydeck, fullGame,
      // Tier S is a SETTING, not progress — it is drawn under the tower for
      // anyone who has found the beacon and turned nothing else on. Read
      // through sandboxOpen so a sandbox BUILD always shows the door: a
      // developer should not have to perform a nine-tap gesture to reach the
      // tool their build exists to carry.
      sandbox: this.sandboxOpen(),
      // Handed straight through: the seal is meta's record, and the tower is
      // the one screen that draws it. No clamp — a Mark can only enter
      // sealedMarks by being CLEARED (meta.ts's advanceMeta), so every sealed
      // Mark is an unlocked one by construction.
      sealed: this.meta.sealedMarks,
      // The current floor's window lights (screens.ts's floorHTML): one per
      // first-clear Contract logged on the tier being flown.
      contracts: tierProgressFor(this.meta).contracts,
      // THE GROUND FLOOR (screens.ts's LICENCE_TIER). `licensed` is the gate
      // every Mark in the shaft is drawn against; the other two are the
      // lobby's own readout, and they are passed rather than derived there so
      // a uifit fixture can state a half-finished licence without a meta.
      licensed: licenceDone(this.meta),
      // WHETHER A SYSTEM IS ABOARD (meta.ts's rigStarted). This USED to be the
      // second lock on the ladder — an un-rigged save was refused Tier 1 and
      // pointed at the Workshop — and it no longer locks anything: optional
      // onboarding made Tier 1 playable the moment the player skips into the
      // hub (screens.ts's tierOpen says so at length). It is still passed
      // because the tower still READS it as a soft nudge — the primary's
      // subtitle and the Upgrades badge can name the first system without
      // refusing the run — and because a uifit fixture states a stock ship
      // without a meta.
      rigged: rigStarted(this.meta),
      // THE FOURTH RUNG, which is what opens the two shops (screens.ts's
      // menuScreen). Separate from `licensed` because they are now different
      // heights on the same ladder: `licensed` is the top of it, this is a
      // third of the way up.
      basics: basicsDone(this.meta),
      // STEPS, not lessons — the plate's sockets and the lobby's panel are
      // drawing the twelve-step ladder (meta.ts's schoolLadder), and a count of
      // flights alone would leave two of its rungs permanently dark.
      licenceDone: schoolProgress(this.meta),
      licenceTotal: schoolLength(this.meta),
      // THE GATE THE LADDER IS STOPPED AT, if any. The count cannot carry it —
      // the two gates take no ordinal — so it is passed (screens.ts's
      // TowerState.gate).
      gate: (() => {
        const kind = schoolNextStep(this.meta)?.kind;
        return kind === "contract" || kind === "workshop" ? kind : null;
      })(),
      // The ceremony, when one is owed and running (armUnlockCelebration). The
      // ride's destination is `selected`, which is why the clamp below has to
      // stay the only thing that can set it — see the note there.
      celebrate: this.celebrating,
      // …and how far into it this render is. Zero on the mount that starts it;
      // a real offset on any re-render that lands mid-ride, which is what lets
      // the replacement tower pick the ride up rather than start it again (see
      // celebrateStart). Rounded because it becomes a CSS time and a
      // sub-millisecond fraction is noise in the markup, not precision.
      celebrateElapsed: this.celebrating
        ? Math.max(0, Math.round(performance.now() - this.celebrateStart))
        : 0,
    };
    // Two conditions, and the SECOND is the one this used to be missing.
    // `tierOpen` only rejects a floor above the unlock, so it catches a save
    // that went backwards and nothing else — when the ladder moves FORWARD
    // every previously-picked floor stays open and the stale pick survived it.
    // A player who parked the car on Tier 2 for a practice run and then
    // completed their tier from the Contract board came back to a menu still
    // offering Tier 2: an already-beaten Mark that earns no salvage and cannot
    // advance the ladder, chosen for them, at the exact moment the point of
    // the screen is the new exam. (Codex review, PR #86.)
    const fresh = this.pickedAtMark === this.meta.mark;
    if (this.pickedTier !== null && fresh && S.tierOpen(state, this.pickedTier)) {
      state.selected = this.pickedTier;
    } else {
      this.pickedTier = null;
      this.pickedAtMark = null;
    }
    return state;
  }

  /**
   * THE UNLOCK CEREMONY — arm it, if the ladder has moved since the last one.
   *
   * Called on the way INTO the menu, and nowhere else. The two events that can
   * open a tier (a Contract clear on the board, a won Deep Run) both happen on
   * other screens and neither of them knows this one exists: they advance the
   * Mark and persist it, and the question "is a ride owed" is answered here by
   * comparing two numbers in the save (meta.ts's pendingUnlockMark). Which
   * means the ceremony cannot be missed by any route home — quitting from the
   * end card, closing the app on it, coming back tomorrow — and cannot be
   * fired twice by any route either.
   *
   * It also means the celebration WAITS rather than hijacking. The end-of-run
   * and end-of-Contract cards say what they always said and the player leaves
   * them when they choose; the tower is what greets them when they do.
   */
  private armUnlockCelebration(): void {
    // TWO EVENTS, ONE RIDE. The ladder moving is one (pendingUnlockMark); the
    // ROOF opening is now the other (pendingSkydeck), and they came apart the
    // moment the Skydeck started asking for seals instead of for the last
    // Mark. A player can beat Mark 10 with seals still owed — no roof — and
    // can land the last seal on a re-flown Mark 3 weeks later, with the ladder
    // long since finished and `mark` unmoved. Neither event can be expressed
    // in the other's watermark, so both are asked here and either arms the
    // same ride.
    const roof = pendingSkydeck(this.meta);
    // A LADDER RIDE NEEDS A FLOOR THAT WAS NOT FLYABLE BEFORE, which is not the
    // same question as "has the Mark moved" — see meta.ts's pendingLadderRide.
    // The two part company at the top: completing Tier 10 leaves the watermark
    // owing while markUnlocked has already been sitting at MARK_COUNT, so this
    // used to arm a four-and-a-half-second ride to the floor the car was
    // already parked on and the player was already allowed to fly. (Codex
    // review, PR #134.)
    const rung = pendingLadderRide(this.meta);
    if (!rung && !roof) {
      // THE WATERMARK IS STILL BURNED. The ladder really did move — there is
      // simply no floor to ride to — and leaving it unburned would re-ask this
      // question on every visit to the menu for the rest of the save, which is
      // the state that comes back the day the last seal lands and turns one
      // ceremony into two.
      if (pendingUnlockMark(this.meta) !== null) {
        this.meta = markUnlockCelebrated(this.meta);
        this.meta = saveMeta(this.meta);
      }
      return;
    }
    // THE ROOF IS NOT A MARK, so the ride is redirected to it. This used to be
    // `mark >= MARK_COUNT` on the argument that beating Mark 10 IS the roof
    // opening; that argument has been replaced by the seals, so the test is
    // simply whether the floor the ceremony would celebrate has actually
    // opened. Without it a Mark-10 completion with seals owed would ride to a
    // locked floor — towerState's clamp would refuse the pick and park the car
    // back on Mark 10, i.e. a ceremony for the floor the player was already
    // standing on, which is exactly what this branch exists to prevent.
    //
    // Stamped like any other pick, so towerState's freshness clamp accepts it.
    if (roof) {
      this.pickedTier = S.SKYDECK_TIER;
      this.pickedAtMark = this.meta.mark;
    }
    // BURNED NOW, before a pixel is drawn, rather than when the ride ends. A
    // player who closes the app halfway up the shaft has seen their tier open;
    // the alternative is a ceremony that replays on every launch until it is
    // watched all the way through, which turns a reward into a toll.
    //
    // BOTH watermarks, whichever event armed the ride: a Mark completion that
    // also lands the last seal is one ride, not one now and another on the next
    // visit to a menu that has nothing left to announce.
    this.meta = markUnlockCelebrated(this.meta);
    if (roof) this.meta = skydeckCelebrated(this.meta);
    this.meta = saveMeta(this.meta);
    this.celebrating = true;
    // The clock every later render measures its offset against, set before
    // towerState is asked anything — that call already reads it.
    this.celebrateStart = performance.now();
    // Asked of towerState rather than of markUnlocked, because the Skydeck
    // above makes those two different questions and the ride's length is the
    // shaft's, not the ladder's.
    const total = S.towerCelebrationMs(this.towerState().selected);
    window.clearTimeout(this.celebrateTimer);
    this.celebrateTimer = window.setTimeout(() => this.endUnlockCelebration(), total);
    // The bed outlives the ride by a phrase — see UNLOCK_MUSIC_TAIL_MS. Guarded
    // on the state because leaving the menu already handed the music over to
    // whatever screen the player went to, and this must not pull it back.
    window.clearTimeout(this.celebrateMusicTimer);
    this.celebrateMusicTimer = window.setTimeout(() => {
      // stopStinger FIRST, and that is new with the fanfare: playMusic starts a
      // bed but does not touch the stinger channel, so handing the lounge back
      // without this would leave a 14s fanfare ringing UNDER the menu bed for
      // whatever was left of it. The old UNLOCK_BED was music, and swapping one
      // bed for another needed no such thing.
      if (this.state === "tiers") { stopStinger(); playMusic("menu"); }
    }, total + UNLOCK_MUSIC_TAIL_MS);
  }

  /**
   * End the ride: the car is parked, the floor is lit, the menu goes back to
   * being a menu.
   *
   * PATCHED OUT of the live DOM rather than re-rendered. renderOverlay rewrites
   * the menu's markup wholesale, which would tear down the attract demo's
   * canvas (the same reason onBeaconTap patches its lamp by hand) — and there
   * is nothing to re-render anyway: the animations have already landed the car
   * on its resting position, so removing the one class that gates all of them
   * leaves exactly the menu that would have been drawn without a ceremony.
   * That single class is also the whole teardown under prefers-reduced-motion,
   * where the arrival glow is a held still rather than an animation and this
   * timer is the only thing that ever takes it down.
   */
  private endUnlockCelebration(): void {
    window.clearTimeout(this.celebrateTimer);
    this.celebrateTimer = 0;
    if (!this.celebrating) return;
    this.celebrating = false;
    this.overlay.querySelector(".tower--rising")?.classList.remove("tower--rising");
  }

  /** The Mark a Deep Run started right now would fly. Re-derived from
   *  towerState rather than read off `pickedTier`, so the clamp above is the
   *  ONLY gate and a stale pick can never reach newRun. */
  private runMark(): number {
    const t = this.towerState().selected;
    // The Skydeck flies the top of the ladder. The floor's own rules ("all ten
    // marks at once") are not specified anywhere in the game yet — see the note
    // on SKYDECK_TIER in screens.ts — so until they are, it is MARK_COUNT's run.
    if (t === S.SKYDECK_TIER) return MARK_COUNT;
    // Tier S never reaches newRun through here: the button that would start a
    // ladder run opens the level select instead (see the `play` action), and a
    // Tier S launch builds its run from sandbox.ts. Clamped rather than thrown
    // because this is a getter three screens read — the safe answer is the
    // bottom of the ladder, not a crash on the menu.
    if (t === S.SANDBOX_TIER) return 1;
    return t;
  }

  /** The bay-clear card's third stat when a Skydeck clear has something more
   *  urgent to say there than the scrap payout — or undefined, which leaves the
   *  payout in place on the ladder and on seven of the roof's ten bays.
   *
   *  ONE FACE now, where it had two. It used to take the slot on every Skydeck
   *  clear, because the payout it displaced was a permanent 0 there; with the
   *  yard back (run.ts's refitAfterBay) that payout is a real number the card
   *  ought to quote, and the running "2/3 clauses standing" tally it printed on
   *  the other seven bays is one tap away on the draft's bank cell. What cannot
   *  wait is a clause ARMING: this card is the one screen between the bay that
   *  earned it and the projection whose numbers it has already moved. */
  private baySlot(): { value: string; label: string } | undefined {
    const run = this.run;
    if (!run?.skydeck) return undefined;
    // +1: the run has not advanced yet at the bayclear state (afterBayClear).
    const arming = this.clauseAt(run.levelIndex + 1);
    return arming
      ? { value: arming.name, label: `clause \u00b7 from Bay ${arming.bay}` }
      : undefined;
  }

  /** The Skydeck clause that ARMS on the bay at `levelIndex`, or null — for
   *  every other run and for a bay no clause starts on.
   *
   *  Takes the index explicitly rather than reading the run's, because the two
   *  callers are on opposite sides of advanceRun: the bay-clear card asks about
   *  the bay it is about to hand over to (levelIndex + 1, the run not yet
   *  advanced) and anything after the draft asks about the bay it is projecting
   *  (levelIndex, already advanced). An implicit answer would be right on
   *  exactly one of them. */
  private clauseAt(levelIndex: number): { name: string; desc: string; bay: number } | null {
    const rules = this.run?.skydeck;
    if (!rules) return null;
    const arming = clauseArmingAt(rules, levelIndex);
    const def = arming ? finalById(arming.id) : undefined;
    return def ? { name: def.name, desc: def.desc, bay: levelIndex + 1 } : null;
  }

  /** Whether Tier S can be entered at all. The setting is the door; the build
   *  flag is a second, independent way in that only exists where the cheats
   *  do, so a developer never has to perform the gesture to reach the tool. */
  private sandboxOpen(): boolean {
    return this.settings.devMode || SANDBOX;
  }

  /** Which leaderboard the run currently in hand belongs to. Read off the RUN
   *  (run.ts's RunState.sandbox), never off the current screen or the setting:
   *  a player who closes Tier S in Settings mid-run must still have that run
   *  filed where it was flown. */
  /** The LADDER board in play — what the Leaderboard's Deep Run tab offers.
   *  Same answer as runBoard() except that a Tier S run still has a ladder tab
   *  to switch back to, so this never returns BOARD_SANDBOX. */
  private ladderBoard(): number {
    const run = this.run;
    return run && !run.sandbox && RUN_STATES.has(this.state) ? run.mark : markUnlocked(this.meta);
  }

  /**
   * What the board question is being asked WITH. Asking the STATE rather than
   * just `this.run` is the load-bearing half: the finished run object outlives
   * the run on screen (returning to the menu clears `contract`, not `run`), so
   * a rule that reads the run alone answers for a run the player has left —
   * it opened the roof's board for someone who had since parked the car back
   * on a Mark (codex review, PR #166). `skydeckParked` goes through towerState
   * so a stale or locked pick is clamped first, the same gate runMark() and
   * contractsTier() use.
   */
  private boardView(): BoardView {
    return {
      run: this.run,
      inRun: this.run !== null && RUN_STATES.has(this.state),
      skydeckParked: this.skydeckParked(),
      mark: markUnlocked(this.meta),
    };
  }

  private runBoard(): BoardId {
    return boardForView(this.boardView());
  }

  /** The car is parked on the roof AND the roof is open to this save. Two
   *  conditions because `selected` survives a save that went backwards; the
   *  same pairing contractsTier() makes. */
  private skydeckParked(): boolean {
    const state = this.towerState();
    return state.selected === S.SKYDECK_TIER && state.skydeck;
  }

  /**
   * The DAY half of a board key (lib/api.ts's BoardDay). DAY_NONE on every
   * all-time board, so only the roof ever answers with a date.
   *
   * The run in hand answers with the day it was DEALT (skydeck.ts's
   * SkydeckRules.day) while that run is on screen: a run undocked at 23:50Z and
   * landed at 00:10Z belongs to the seed it flew. Off it — the standalone
   * screen, a board opened from the menu — the day is TODAY'S, from the same
   * dailySeed the run was stamped from, so the two can never drift apart.
   */
  private boardDay(): BoardDay {
    return boardDayForView(this.boardView(), dailySeed());
  }

  /** One line naming what a Tier S run was set to — for the end modal, which
   *  is otherwise the one screen in the mode that cannot say what was flown. */
  private sandboxSetupLine(): string {
    const s = this.sandbox;
    const bay = s.target.kind === "bay" ? s.target.bay : 1;
    const notches = ratchetTotal(s.ratchets);
    // The clause only counts when the bay it applies to is the one that was
    // flown — same guard levelForRun uses, so this line cannot claim an
    // inspection the run never sat under.
    const clause = bay === SANDBOX_FINAL_BAY && s.final ? finalById(s.final) : undefined;
    return `Tier ${s.tier} · from bay ${bay}`
      + (notches > 0 ? ` · ${notches} notch${notches === 1 ? "" : "es"}` : "")
      + (s.material !== "mix" ? ` · ${s.material} belt` : "")
      + (clause ? ` · ${clause.name}` : "");
  }

  /**
   * One tap on the tower's headhouse beacon (lib/devmode.ts).
   *
   * Patched in place, never through renderOverlay: the menu's markup is
   * rewritten wholesale there, which would tear down the attract demo's canvas
   * mid-gesture — and on the completing tap it is exactly what we DO want, so
   * the two paths are separated rather than one being made to serve both.
   *
   * The lamp is the only feedback the gesture gets, and it gets it from the
   * halfway mark on. Before that a tap does nothing visible, which is correct:
   * someone who brushed the roof of the building should not be told there is
   * a door in it.
   */
  private onBeaconTap(el: HTMLElement): void {
    // Only ever reached while the mode is CLOSED — once it is open the beacon
    // carries `pick-tier` instead (screens.ts's towerHeadHTML) and a tap is a
    // floor selection. Re-checked here rather than trusted from the markup, for
    // the same reason pickTier re-checks tierOpen: a data attribute is not a
    // permission, and this one would silently close the floor the car is on.
    if (this.sandboxOpen()) return;
    const r = this.beaconTaps.press(performance.now());
    window.clearTimeout(this.beaconTimer);
    if (r.complete) {
      el.style.removeProperty("--beacon");
      // SET, never toggled. The gesture opens Tier S once and has no second
      // meaning; Settings is where it goes back off, with a label on it.
      this.settings.devMode = true;
      saveSettings(this.settings);
      this.saveAchievements(reconcileAchievements(this.meta, true));
      // The tower gains a floor, so this one IS a re-render.
      this.renderOverlay();
      void successHaptic();
      playUiConfirm();
      return;
    }
    el.style.setProperty("--beacon", String(r.progress));
    void tapHaptic();
    // Pitch rises with the streak — the same "something is counting" the lamp
    // says, for a thumb that is covering it.
    playUiClick(1 + r.progress * 0.35);
    this.beaconTimer = window.setTimeout(
      () => el.style.removeProperty("--beacon"),
      DEV_TAP_WINDOW_MS,
    );
  }

  /**
   * Put the parked floor in the window, when the shaft is taller than its box.
   *
   * THE DOM HALF of ui/scrollkeep's centreScroll, and the whole of the
   * scrolling shaft's behaviour (app.css's "THE BUILDING ON A PHONE"): at
   * compact density eleven 44px rungs are ~510px of building behind a ~290px
   * window, and the floor that has to be visible is the one the car is on —
   * the recap panel one column over is quoting that floor's bay and the
   * primary button under it flies it.
   *
   * ASKED OF THE LIVE BOX, not of the density. `scrollHeight - clientHeight`
   * is the only honest test of "does this scroll", and it answers 0 on every
   * regular and roomy row (where the floors divide the column and fit it
   * exactly), so this method is a two-line no-op on desktop and tablet rather
   * than a second opinion about what compact means.
   *
   * THE SELECTED FLOOR, OR THE ONE THE CAR IS IN THE LANE OF. The roof and the
   * ground floor are drawn OUTSIDE the run (screens.ts's tierTowerHTML), so
   * with either of those picked there is no selected rung in this scroller at
   * all — and on a fresh save that is the usual case, because the lobby is
   * where the car starts. The fallback is the lane the car parks in, read off
   * the same `--tower-idx` the car's own `top` is computed from, so the window
   * lands where the lift is: Tier S powers the car down at the top of the
   * shaft, and the lobby parks it at the foot, beside Mark 1 — which is the
   * floor the ground floor's whole ladder is for.
   *
   * INSTANT ON A RENDER, ANIMATED ON A RIDE. A mount has no previous position
   * to move from, and the harness measures the settled page (sim/uifit would
   * otherwise photograph a smooth scroll mid-flight); a ride is a movement the
   * player asked for, so the shaft travels with the car — unless the player
   * has asked for less motion, where the same `motionMQ` every other animation
   * on this screen consults turns it back into a jump.
   */
  private parkTowerView(animate = false): void {
    const run = this.overlay.querySelector<HTMLElement>(".tower__floors");
    if (!run || run.scrollHeight - run.clientHeight <= 1) return;
    const rungs = run.querySelectorAll<HTMLElement>(".tower__floor");
    // The lane is a floor INDEX counted from the roof (screens.ts's
    // towerIndexOf), and the floors are in that same order in the DOM
    // (tierTowerHTML pushes them roof-first), so it indexes them directly.
    // Read through the cascade rather than off the shaft's style attribute:
    // the property is written there on the mount AND by the in-place elevator
    // update, and inheriting it is how the car itself reads it.
    const lane = Math.round(Number(getComputedStyle(run).getPropertyValue("--tower-idx")));
    const floor = run.querySelector<HTMLElement>(".tower__floor.is-selected")
      ?? rungs[Math.max(0, Math.min(rungs.length - 1, lane))];
    if (!floor) return;
    // offsetTop is measured from this scroller's own padding edge and does not
    // move with the offset, so it IS the row's coordinate in the scroll
    // content. Both it and the two heights are LOCAL css px; compact implies
    // chromeZoom 1 (game/layout.ts's uiScaleFor), so there is no zoom to
    // convert through here the way padnav's reveal has to.
    const top = centreScroll(
      floor.offsetTop, floor.offsetHeight, run.clientHeight, run.scrollHeight,
    );
    if (animate && !this.motionMQ?.matches) run.scrollTo({ top, behavior: "smooth" });
    else run.scrollTop = top;
  }

  /**
   * Ride the car to `tier`, or refuse.
   *
   * The refusal is the floor shaking its head, not a toast: the tower is what
   * the player is reading when they tap it, and a message would cover it. The
   * deny class is dropped on a timer rather than on animationend because the
   * animation is `none` under prefers-reduced-motion, where animationend never
   * fires and the floor would stay red forever.
   */
  /**
   * The primary's subtitle says the store is down for long enough to read,
   * then goes back to the parked floor's line. Restored through setPlaySub so
   * the words that come back are the menu's one rule (see that method), not a
   * copy of it — and not at all while the car is in flight, whose arrival
   * rewrites the line anyway.
   */
  private noteStoreUnavailable(): void {
    const sub = this.overlay.querySelector<HTMLElement>("#menu-play-sub");
    if (!sub) return;
    sub.textContent = S.STORE_UNAVAILABLE_TEXT;
    window.clearTimeout(this.storeNoteTimer);
    this.storeNoteTimer = window.setTimeout(() => {
      if (this.towerTravel === null) this.setPlaySub(this.towerState().selected);
    }, STORE_NOTE_MS);
  }

  private pickTier(tier: number): void {
    const state = this.towerState();
    const shaft = this.overlay.querySelector<HTMLElement>(".tower__shaft");
    if (!shaft) return;
    // Tier S is a floor now, so it takes this whole path — the car rides to the
    // roof, the plate rolls to S, and the primary button changes face. What it
    // does NOT do any more is jump straight to the level select: that is what
    // pressing the button does, exactly as pressing it flies the Mark the car
    // is parked on. The old branch that navigated from here is gone.
    const floor = shaft.querySelector<HTMLElement>(`[data-tier="${tier}"]`);
    if (!S.tierOpen(state, tier)) {
      // Progress may have earned this floor even though the lifetime Full Game
      // entitlement has not. In that one case the refusal is an offer, not a
      // progression hint; the floor's accessible label says the same thing.
      if (tier > FREE_TIER_LIMIT && tier <= MARK_COUNT && !this.fullGame()
        && S.tierOpen({ ...state, fullGame: true }, tier)) {
        if (purchasesReady()) {
          this.offerFullGame();
          return;
        }
        // NO STORE, NO OFFER. presentPaywall returns silently while the SDK is
        // unconfigured (no key in this build, configure failed, first launch
        // offline), so routing there answered the tap with nothing at all — no
        // sheet, no shake, no words. The floor shakes like any other refusal
        // below, and the reason goes on the primary's own line rather than in
        // a toast over the tower, for the reason this method's note gives: the
        // tower is what the player is reading.
        this.noteStoreUnavailable();
      }
      // THE ROOF'S REFUSAL ANSWERS "WHICH ONES". Every other locked floor is
      // refused by one number the player can read off the tower already — the
      // Mark above their unlock — so a shake is the whole answer. The Skydeck
      // is refused by a SET, and "all ten seals" is not a thing a shaking plate
      // can say. So the tap flares the seal glyph on every floor that still
      // owes one (screens.ts's .tower__seal--owed), and the bill is itemised in
      // the building the player is already looking at rather than in a toast
      // over it — the same argument the shake itself has always made.
      //
      // BOTH UNPRESSED STATES, which is what the class means and why the query
      // can stay one selector: an untouched floor wears the empty socket and a
      // cleared one whose seal a retry took wears the struck stamp, and both
      // carry `--owed` because both owe the roof a seal (screens.ts's
      // floorSealState). app.css flares each in its own wash.
      const owed = tier === S.SKYDECK_TIER
        ? Array.from(shaft.querySelectorAll<HTMLElement>(".tower__seal--owed"))
          .map((s) => s.parentElement)
          .filter((f): f is HTMLElement => f !== null && f !== floor)
        : [];
      for (const f of owed) f.classList.remove("is-owed");
      if (floor) {
        floor.classList.remove("is-denied");
        // Force a reflow so a second tap on the same locked floor replays the
        // shake instead of doing nothing — removing and re-adding a class in
        // one frame is a no-op to the animation engine otherwise.
        void floor.offsetWidth;
        floor.classList.add("is-denied");
      }
      for (const f of owed) f.classList.add("is-owed");
      if (floor || owed.length) {
        window.clearTimeout(this.denyTimer);
        this.denyTimer = window.setTimeout(() => {
          floor?.classList.remove("is-denied");
          for (const f of owed) f.classList.remove("is-owed");
        }, 620);
      }
      return;
    }
    // A DELIBERATE TAP ENDS THE CEREMONY, and it has to be settled BEFORE the
    // no-op below rather than after it. The tower is a control before it is a
    // celebration, and a player who reaches past the ride to touch a floor has
    // said what they want.
    //
    // The floor they are most likely to touch is the one the ride is heading
    // for — it is lit, it is the thing that just changed, and tapping the
    // interesting thing on screen is what anyone does. That floor IS
    // `state.selected`, so with this after the early return the single most
    // natural way to dismiss the ceremony was the one gesture that did nothing
    // at all. (Codex review, PR #110.)
    //
    // Ending it here also stops the ride and the pick from fighting over the
    // car's position: the ride's animation outranks the transition this method
    // drives, so leaving it running would show the car finishing its trip to
    // the new floor and then snapping to the tapped one. The bed is left
    // playing out its phrase (see UNLOCK_MUSIC_TAIL_MS); nothing about touching
    // a floor is a reason to cut a piece of music off.
    //
    // Deliberately NOT above the `tierOpen` refusal: a tap on a locked floor is
    // answered by the floor shaking its head, and that is not the player
    // choosing anything. The ceremony plays on.
    const dismissed = this.celebrating;
    this.endUnlockCelebration();

    if (tier === state.selected && this.towerTravel === null) {
      // Dismissal only — the car is already parked here, so re-running the
      // travel machinery below would roll the plate from a floor to itself and
      // arm a timer to land somewhere it already is.
      if (dismissed) playUiClick();
      return;
    }

    const dur = S.towerTravelMs(state.selected, tier);
    this.pickedTier = tier;
    // Stamped with the ladder position it was chosen against — see the field.
    this.pickedAtMark = this.meta.mark;
    shaft.style.setProperty("--tower-dur", `${dur}ms`);
    // Tier S does not move the car — the lift goes OUT OF SERVICE instead (see
    // tierTowerHTML). So the index is left exactly where it was: the car powers
    // down at the floor it was already parked on, rather than sliding somewhere
    // first. Riding back to a Mark writes the index again and the lift comes up.
    const off = tier === S.SANDBOX_TIER;
    // THE LOBBY IS NOT A LANE. tierTowerHTML parks the lobby's car on floor 1
    // (the lift does not serve the ground floor — see towerIndexOf's note),
    // and this in-place update wrote towerIndexOf(LICENCE_TIER) instead: "one
    // past the ground floor", an eleventh lane the shaft does not have. Picking
    // a Mark and then the lobby sent the car past floor 1, over the plate and
    // out of the box (reported with a screenshot). Same mapping as the mount,
    // so the two can never disagree about where the lobby parks the car.
    const lane = tier === S.LICENCE_TIER ? 1 : tier;
    if (!off) shaft.style.setProperty("--tower-idx", String(S.towerIndexOf(lane)));
    shaft.parentElement?.classList.toggle("tower--off", off);
    // The headhouse is in this list because it is a floor (screens.ts) — left
    // out, riding to the roof would light nothing and riding away from it would
    // leave the roof lit. Selected by the pair of classes rather than by
    // `[data-tier]`, so the beacon in its CLOSED state (which carries no
    // data-tier) cannot be swept up by the same query.
    // ...AND THE GROUND FLOOR, which is a sibling of the shaft rather than a
    // rung inside it (tierTowerHTML renders the lobby after the shaft closes),
    // so a query scoped to `shaft` never reached it. Measured: picking the
    // lobby cleared Tier 1's highlight and lit nothing, so NO floor in the
    // building read as chosen; picking Tier 1 afterwards left the lobby lit as
    // well, so TWO did. The primary button changed face correctly throughout,
    // which is what kept it invisible.
    const building = shaft.parentElement ?? shaft;
    for (const f of building.querySelectorAll<HTMLElement>(
      ".tower__floor, .tower__head--floor, .tower__base--floor",
    )) {
      const sel = Number(f.getAttribute("data-tier")) === tier;
      f.classList.toggle("is-selected", sel);
      f.setAttribute("aria-pressed", String(sel));
      f.classList.remove("is-denied");
    }
    // ...and on a phone the shaft rides with the car. This is AFTER the loop
    // rather than before it because the floor it reveals is found by
    // `.is-selected`, which the loop has just moved — one source for "which
    // floor is chosen", the same one the panel and the plate are rolling to.
    this.parkTowerView(true);
    // In flight the plate ROLLS from one floor's number to the next, in the
    // direction the car is going. It used to blank to two dots, which changed
    // the plate's width and made the primary button grow and shrink for the
    // length of the trip (reported from a device).
    this.rollPlate(state.selected, tier, dur);
    // ...and the destination panel rolls with it, on the same clock and in the
    // same direction, so the screen makes ONE move when the car does. Only on a
    // ride: the panel is also built at menu mount and rebuilt on the way back
    // from a run, and neither of those is a change the player made — an
    // odometer spinning on arrival would be the screen animating its own
    // initial state.
    this.rollBayStats(state.selected, tier, dur);
    // ARM THE FIVE TOGETHER, and do it BEFORE the landing timer is registered.
    // Both halves matter. Arming synchronously is what puts the tracks on the
    // same clock as the car (see armRolls); registering the timeout after it is
    // what guarantees the teardown can only ever be LATE — `setTimeout(dur)`
    // fires no earlier than `dur` after this line, and the transitions are
    // already running by the time it is written, so completion cannot fall on
    // the far side of it.
    this.armRolls();
    this.setPlaySub(null);
    window.clearTimeout(this.towerTravel ?? undefined);
    // The car's clock decides WHEN the screen lands; the rolls get to say the
    // last word on whether they are done. `rollRemainingMs` is normally a frame
    // or less (see armRolls and rollRemainingMs for why it is never quite
    // zero), so this re-arms at most once and the ride does not get visibly
    // longer — it just stops ending early.
    const land = (): void => {
      const left = this.rollRemainingMs();
      if (left > 0) {
        this.towerTravel = window.setTimeout(land, Math.ceil(left));
        return;
      }
      this.towerTravel = null;
      this.rollArmed = [];
      this.setSelectedTier(tier);
    };
    this.towerTravel = window.setTimeout(land, dur);
  }

  /**
   * Roll the Deep Run plate's number from `from` to `to` over `dur`.
   *
   * Two 1em cells in a track, ordered so the incoming number enters from the
   * side the car is heading towards: riding UP the tower the old number leaves
   * through the top, riding down it leaves through the bottom. The plate's
   * number slot is a fixed 2ch (app.css), so "9" to "10" rolls in the same box
   * as "2" to "1" and nothing around it moves.
   *
   * The faces are screens.ts's tierPlateFace — the same function the plate is
   * built from — and NOT a local table of the special floors. A local table is
   * what this was, and it was missing the ground floor: the ride down to
   * Flight School rolled "-2" onto the plate (LICENCE_TIER, printed raw) and
   * held it until the landing rebuilt the plate with the wing.
   */
  private rollPlate(from: number, to: number, dur: number): void {
    // The plate is a readout on the run CARD, beside the button, since the hub
    // redesign — not inside #menu-play any more.
    const n = this.overlay.querySelector<HTMLElement>(".tierhub__run .tier-plate__n");
    if (!n) return;
    this.roll(n, S.tierPlateFace(from), S.tierPlateFace(to), this.ridingUp(from, to), dur);
  }

  /**
   * Is the car travelling UP the shaft from `from` to `to`?
   *
   * A HIGHER tier is a higher floor — SKYDECK_TIER is above every Mark, so the
   * same comparison covers the Skydeck with no special case. Tier S is the one
   * floor whose id does NOT order with its height (it is -1 and sits on the
   * roof), so the direction is taken from the shaft index instead, which is the
   * number the car is actually moving through.
   *
   * Its own method because everything that rolls has to agree about it: the
   * plate and the four destination readouts roll TOGETHER, and one of them
   * deciding "up" while the others decided "down" would read as the panel
   * arguing with itself.
   */
  private ridingUp(from: number, to: number): boolean {
    return S.towerIndexOf(to) < S.towerIndexOf(from);
  }

  /**
   * Roll one readout from `fromHTML` to `toHTML` over `dur`, in the direction
   * the car is going.
   *
   * Two cells in a track, ordered so the incoming value enters from the side
   * the car is heading towards: riding UP the tower the old value leaves
   * through the top, riding down it leaves through the bottom.
   *
   * `cellH` is the height of ONE cell and defaults to the 1em the tier plate's
   * `line-height: 1` number box already is. The destination panel's readouts
   * inherit `line-height: normal` instead, which is 13px against their 11px
   * font — so they measure their resting box and pass it in rather than being
   * cropped by two pixels for the length of the ride. See app.css's odometer
   * block for why that number cannot be hard-coded.
   */
  private roll(el: HTMLElement, fromHTML: string, toHTML: string, up: boolean, dur: number,
    cellH?: number): void {
    const h = cellH === undefined ? "1em" : `${cellH}px`;
    const cells = up ? [fromHTML, toHTML] : [toHTML, fromHTML];
    el.style.setProperty("--roll-h", h);
    el.style.setProperty("--roll-dur", `${dur}ms`);
    el.style.setProperty("--roll-from", up ? "0px" : `calc(-1 * ${h})`);
    el.style.setProperty("--roll-to", up ? `calc(-1 * ${h})` : "0px");
    el.innerHTML = `<span class="roll">${cells.map((c) => `<b>${c}</b>`).join("")}</span>`;
    // Cleared before the new track is armed. A second tap while the first roll
    // is still running would otherwise find `is-rolled` already set, so the
    // fresh track would render at its END offset immediately and `armRolls`
    // would have nothing left to transition — the value would snap.
    el.classList.remove("is-rolled");
    el.classList.add("is-rolling");
    // Prepared, not armed. Every track built in one tick is armed together by
    // armRolls below, which is what puts all five on the car's own clock.
    this.rollPending.push(el);
  }

  /** Tracks built by `roll` this tick, waiting to be armed together. */
  private rollPending: HTMLElement[] = [];

  /**
   * Start every prepared roll, synchronously, in this task.
   *
   * THIS IS THE LIFT'S CLOCK, and getting the five onto it is the whole job.
   * `pickTier` starts the car's transition and registers the landing timeout
   * (`setSelectedTier` after `dur`) in one tick; the tracks used to arm two
   * `requestAnimationFrame`s later. A transition that starts late finishes
   * late, and the timeout does not know that — so the teardown landed on the
   * tracks BEFORE they finished, by exactly the arming delay, every single
   * ride. Measured on the built app, riding four floors at `--roll-dur: 640ms`:
   * the transitions began at t+64.6ms and would have ended at t+704.6, while
   * the panel was rebuilt at t+649.0. The last 56ms of travel never happened —
   * and it is the part that matters, because the curve
   * (`--roll-ease`, cubic-bezier(0.34, 1.28, 0.64, 1)) spends its tail settling
   * back out of the overshoot. `transitionend` never fired at all; removal
   * cancels it. On a 60Hz display the theft is ~33ms and on 120Hz ~17ms, but it
   * is never zero and it is never in the player's favour.
   *
   * Two forced reflows, and both are load-bearing:
   *
   *  - the first commits every prepared track AT its start offset, which is
   *    what the old rAF pair was really for — a transition needs a committed
   *    "before" value to move away from, and a single rAF still lands inside
   *    the same style flush on WebKit. A synchronous layout read is strictly
   *    stronger than either: it IS the flush, and it happens now.
   *  - the second commits the end offset, which creates the transitions inside
   *    this task rather than at the next frame. Without it the tracks would
   *    still start one frame after the car, and the teardown would still be one
   *    frame early.
   *
   * One flush for all five rather than one each, so "the plate and the four
   * readouts start on the same tick" is a property of the mechanism rather than
   * something that happens to be true — and so a ride costs two layouts instead
   * of ten.
   */
  private armRolls(): void {
    if (this.rollPending.length === 0) return;
    void this.overlay.offsetHeight;
    for (const el of this.rollPending) el.classList.add("is-rolled");
    void this.overlay.offsetHeight;
    this.rollArmed = this.rollPending;
    this.rollPending = [];
  }

  /** The tracks armed for the ride in flight — what `rollRemainingMs` asks. */
  private rollArmed: HTMLElement[] = [];

  /**
   * How much travel the armed rolls still owe, in ms. 0 when nothing is moving.
   *
   * The last frame of the race, and the one synchronous arming cannot win. A
   * CSS transition created inside a task does not START in that task: it is
   * assigned a start time at the next rendering update, so its clock begins up
   * to one frame after `setTimeout(dur)` began counting and it finishes that
   * much after the timer fires. Measured after arming was made synchronous, the
   * rolls were still cut off at 0.937 of their travel — 599.9ms of a 640ms ride
   * — because the timer's 640ms was spent from a moment 40ms before the
   * transitions' own zero.
   *
   * So the landing ASKS rather than assumes. This is read at the moment the
   * timer fires, off the animations themselves, and `pickTier` waits out
   * whatever is left. That makes "the teardown never precedes completion" true
   * by construction at any refresh rate, rather than true at 60Hz and false on
   * a 120Hz phone.
   *
   * Only RUNNING animations count, which is what keeps the two states that have
   * no travel from waiting for one: under `prefers-reduced-motion` the track
   * has `transition: none` and there is no animation to find, and a transition
   * cancelled by a second tap is no longer running either. Both answer 0 and
   * land on time.
   */
  private rollRemainingMs(): number {
    let most = 0;
    for (const el of this.rollArmed) {
      for (const a of el.getAnimations()) {
        if (a.playState !== "running") continue;
        const end = Number(a.effect?.getComputedTiming().endTime ?? 0);
        const now = Number(a.currentTime ?? 0);
        most = Math.max(most, end - now);
      }
    }
    return most;
  }

  /**
   * Roll the destination panel's four readouts alongside the plate.
   *
   * The panel answers "what is this floor like to fly", and riding the tower
   * changes every word of that answer — but the panel used to sit still for the
   * whole trip and then swap instantly when `setSelectedTier` rebuilt it, while
   * the plate one column over rolled the whole way. Same event, two different
   * accounts of it.
   *
   * BOTH SIDES ARE RENDERED, rather than the current values being read back out
   * of the DOM. `baseBayPanelHTML` is the one place these four strings are
   * formatted — the dollar signs, the arrow, the mm:ss, the ×N and the
   * capstone's ∞ — and re-deriving them here would be a second copy to keep in
   * step. Rendering the FROM side too (instead of reading the live elements)
   * also makes this re-entrant for free: a second tap mid-ride finds elements
   * whose innerHTML is a half-finished roll track, where `state.selected` is
   * still the floor the car actually left. That is the same number rollPlate
   * takes, which is what keeps the five in sync when a player taps twice.
   *
   * UNCHANGED VALUES ARE LEFT ALONE, and this is not an optimisation. A track
   * of two identical cells does not look still while it moves — at any offset
   * between them you see the bottom of one copy above the top of the other, so
   * an unchanged readout would spend the ride visibly torn in half and land on
   * the number it started with. It is not a hypothetical: every adjacent Mark
   * step changes all four, but the Skydeck reads MARK_COUNT's bays, so riding
   * between Mark 10 and the roof changes NONE of them — the one trip where the
   * uniform sweep would tear all four readouts at once, in exchange for saying
   * nothing. A readout that did not change is a fact worth showing, and holding
   * still is how this panel says it.
   */
  private rollBayStats(from: number, to: number, dur: number): void {
    const panel = this.overlay.querySelector<HTMLElement>(".base-bay");
    if (!panel) return;
    const values = (tier: number): Map<string, string> => {
      const box = document.createElement("div");
      box.innerHTML = S.baseBayPanelHTML({ tier, best: 0 });
      const out = new Map<string, string>();
      for (const cell of box.querySelectorAll<HTMLElement>(".bay-stat")) {
        const label = cell.querySelector(".bay-stat__lbl")?.textContent?.trim();
        const value = cell.querySelector(".bay-stat__val")?.innerHTML;
        if (label && value !== undefined) out.set(label, value);
      }
      return out;
    };
    // Paired by LABEL rather than by position: the two panels are built by
    // different functions (the Skydeck and the Marks share one, Tier S has its
    // own) and a future reorder of either would otherwise roll Clock's value
    // into the Bonds cell with nothing to catch it.
    const before = values(from);
    const after = values(to);
    const up = this.ridingUp(from, to);
    for (const cell of panel.querySelectorAll<HTMLElement>(".bay-stat")) {
      const label = cell.querySelector(".bay-stat__lbl")?.textContent?.trim();
      const el = cell.querySelector<HTMLElement>(".bay-stat__val");
      if (!label || !el) continue;
      const was = before.get(label);
      const now = after.get(label);
      if (was === undefined || now === undefined || was === now) continue;
      this.roll(el, was, now, up, dur, el.getBoundingClientRect().height);
    }
  }

  /**
   * Land the whole screen on `tier`: the plate, the button's subtitle, and the
   * base-bay panel beside the tower.
   *
   * The PANEL is the half that was missing. It answers "what is this floor
   * like to fly" — target, launch price, clock, bonds, and which materials the
   * belt deals — and it was rendered once at menu build and never touched
   * again, so riding from Tier 5 to Tier 1 left it still describing Tier 5's
   * bay (caught driving the real build on a phone viewport). A readout that
   * describes a floor the car has left is worse than no readout.
   *
   * The extras row is carried across rather than rebuilt: it holds the
   * developer sandbox door, which is build state and has nothing to do with
   * which floor is selected.
   */
  private setSelectedTier(tier: number): void {
    const sbx = tier === S.SANDBOX_TIER;
    const plate = this.overlay.querySelector<HTMLElement>(".tierhub__run .tier-plate");
    if (plate) plate.outerHTML = S.tierPlateHTML(tier, "menu");
    this.setPlaySub(tier);
    // The button's own NAME changes on the roof, not just its subtitle — the
    // floor decides what the primary action is, and "Deep Run" over a subtitle
    // about the sandbox would be the button lying about where it goes. The
    // NEXT STEP badge comes off with it: the guide is pointing at the ladder,
    // and Tier S is not on it.
    const ttl = this.overlay.querySelector<HTMLElement>("#menu-play-ttl");
    if (ttl) {
      ttl.textContent = tier === S.LICENCE_TIER
        ? "Flight School"
        : sbx ? "Sandbox" : tier === S.SKYDECK_TIER ? "Skydeck" : "New Run";
    }
    const btn = this.overlay.querySelector<HTMLElement>("#menu-play");
    // THE BUTTON'S OWN LABEL RIDES TOO. The title above it was patched per
    // floor and the label was not, so riding from a Tier onto the roof left
    // "Start new run" under a "Skydeck" title, and "Fly the Skydeck" under
    // "New Run" on the way back. The label is the button's one text node
    // (screens.ts renders icon, text, mark), so it is written by node rather
    // than by textContent, which would take the icon and the mark with it.
    // Same four faces as screens.ts's runLabel, in the same order.
    if (btn) {
      const label = tier === S.LICENCE_TIER
        ? "Start lesson"
        : sbx ? "Open Sandbox" : tier === S.SKYDECK_TIER ? "Fly the Skydeck" : "Start new run";
      const text = Array.from(btn.childNodes).find((n) => n.nodeType === Node.TEXT_NODE);
      if (text) text.nodeValue = label;
    }
    btn?.classList.toggle("btn--sbx", sbx);
    // THE BADGE IS PER-FLOOR, so the ride has to carry it rather than only
    // strip it on the way to Tier S. The seal step is what made it per-floor
    // (screens.ts's menuPlayBadged): a floor that already holds its stamp
    // cannot be sealed by flying it again, so riding onto one has to take the
    // claim off the button and riding off one has to put it back. The chip
    // moves with the class — it is the visible half, and removing only the
    // glow left a "Next step" label sitting on a button that was no longer the
    // next step (visible on the old Tier S path, which this replaces).
    if (btn) {
      const badged = S.menuPlayBadged(
        nextStep(this.meta), tier, this.meta.sealedMarks.includes(tier),
        // The tutorial chip holds the screen's one directive while it is up
        // (screens.ts's menuPlayBadged). Passed here as well as at render,
        // because this is the path that can PUT a badge back on: riding off a
        // sealed floor re-badges the primary, and doing that under a live
        // START HERE would restore the two-directive screen the render gate
        // exists to prevent.
        !this.settings.seenTutorial,
      );
      btn.classList.toggle("btn--next", badged);
      // A MINO, NOT A CHIP — the same mark tierHubScreen renders this very
      // button with. The two paths had drifted: the screen draws `mino(badged)`
      // (alertMinoHTML) and this ride re-badged with nextBadgeHTML, so any
      // player who arrived here by riding the tower got BOTH — an amber square
      // in the corner and a "Next step" plate inside the label. screens.ts's
      // note on alertMinoHTML is the rule ("chips label, minos mark", and the
      // hub is a screen passed through rather than read); the plate is also
      // ~90px of a ~460px rail, which is what took the run card's title down to
      // "Skyd…" on every phone. Caught by the 1.0.6 App Store shots — no uifit
      // fixture reaches this state, because only a ride can put the badge back.
      //
      // `fresh` gates it exactly as the render does: the mark lights only while
      // the step is still new to this player (meta.ts's nextStepIsNew), so a
      // ride cannot restore a mark the player has already pressed through.
      const marked = badged && nextStepIsNew(this.meta);
      const mark = btn.querySelector(".alert-mino");
      if (marked && !mark) btn.insertAdjacentHTML("beforeend", S.alertMinoHTML());
      else if (!marked && mark) mark.remove();
      // The chip this used to insert, removed wherever an older render left one.
      btn.querySelector(".next-badge")?.remove();
      // THE DOOR IS PER-FLOOR TOO, and this is the ride that crosses it. While
      // the on-ramp's lock is shut every Mark is locked and the lobby is not,
      // so riding down to Flight School has to hand the primary back — a
      // button left disabled on the one floor the player may fly is a dead end
      // with no way out of it. Asked of screens.ts's tierOpen, so this and the
      // markup that rendered the button ask the same question.
      // …AND THE LOBBY HAS ITS OWN TWO SHUT STATES NOW. Rungs 5 and 6 of the
      // ground floor are a Contract and a purchase, not bays, so the primary
      // over the lobby has nothing to fly on either — the same reasoning
      // menuScreen renders it with, restated here because the ride patches the
      // button rather than re-rendering it.
      const school = this.schoolPrompt();
      const lobbyShops = tier === S.LICENCE_TIER && school !== null
        && (school.next === "contract" || school.next === "workshop");
      (btn as HTMLButtonElement).disabled = !S.tierOpen(this.towerState(), tier) || lobbyShops;
    }
    // THE CONTRACTS CONTROL NO LONGER RIDES. It used to be one button whose
    // pips and subtitle this patched per floor; it is now the inline earn row
    // (screens.ts's tierHubScreen), three chips tied to the player's OWN
    // contract tier (todaysContracts → contractsTier), not to the floor the car
    // is previewing. The board a day deals does not change as the car travels,
    // so there is nothing here to keep in step — the row renders once with the
    // menu and stays put.
    const panel = this.overlay.querySelector<HTMLElement>(".base-bay");
    if (!panel) return;
    // The extras strip carries straight across now. It used to need a filter:
    // the roof's clause list lived in this slot, so a ride down from the
    // Skydeck had to drop it and a ride up had to add it, or Tier 6's recap
    // would advertise tonight's inspection schedule. The list is gone (the
    // day's clauses are discovered at their stops, not read off the menu), so
    // what remains in here is the dev door — the same row on every floor.
    const extras = panel.querySelector<HTMLElement>(".base-bay__extras")?.innerHTML ?? "";
    // Tier S reads its OWN board's best — the panel is the recap of the floor
    // the car is on, and a ladder best printed over a sandbox panel would be
    // the one number on it that belonged to somewhere else.
    const best = sbx ? loadBest(BOARD_SANDBOX) : loadBest();
    panel.outerHTML = S.baseBayPanelHTML({
      tier, best, extras,
      // THE LADDER, or the ride rewrites the lobby's count away. This call
      // passed nothing, and a lobby panel rendered at "2 / 4" came back from
      // the very next elevator trip reading "Licence earned" — the same shape
      // of drift the lesson denominators had, in the one place a first-time
      // player is watching for their own progress.
      licence: {
        done: schoolProgress(this.meta), total: schoolLength(this.meta),
        // …and the GATE with it, for the same reason: an in-place ride that
        // dropped it would re-open the pip the ladder is refusing.
        gate: (() => {
          const kind = schoolNextStep(this.meta)?.kind;
          return kind === "contract" || kind === "workshop" ? kind : null;
        })(),
      },
    });
    // THE PARK MOVED, and the panel says so — the half the odometer cannot.
    // rollBayStats leaves an unchanged readout still, on purpose (a track of two
    // identical cells tears rather than holds), so the trips that change none of
    // the four — Mark 10 to the roof, and back — landed with nothing on the
    // screen having visibly moved. A mis-tap on a 26px floor is silent exactly
    // there, and it costs the player a run on a floor they did not choose.
    //
    // AFTER the rebuild, never before it: `outerHTML` above replaces the
    // element, and an animation started on the old one would be thrown away
    // with it. Re-queried for the same reason.
    const landed = this.overlay.querySelector<HTMLElement>(".base-bay");
    if (landed) {
      window.clearTimeout(this.bayLandTimer);
      landed.classList.add("is-landed");
      this.bayLandTimer = window.setTimeout(
        () => landed.classList.remove("is-landed"), BAY_LAND_MS,
      );
    }
  }

  /** THE GROUND FLOOR, as every menu surface needs it (meta.ts's schoolLadder).
   *
   *  ONE derivation, read by the markup (renderOverlay) and by the ride's
   *  in-place patches (setPlaySub, setSelectedTier) alike. Both used to build
   *  their own `{ done, total }` out of `meta.licence` and `schoolLength`, and
   *  a second copy is exactly how a lobby rendered mid-licence came back from
   *  the next elevator trip reading something else — the drift this class has
   *  already paid for twice on this one screen. Null once the school is
   *  finished, which is the shape every caller branches on. */
  private schoolPrompt(): S.SchoolPrompt | null {
    if (licenceDone(this.meta)) return null;
    const rung = schoolNextStep(this.meta);
    return {
      done: schoolProgress(this.meta),
      total: schoolLength(this.meta),
      next: rung?.kind ?? null,
      // NULL AT A GATE (meta.ts's SCHOOL_LADDER) — the subtitle names the door
      // there instead of counting it. A finished ladder falls back to its last
      // step, which is what the "licence earned" line renders over.
      step: rung ? rung.step : schoolLength(this.meta),
    };
  }

  /** The primary button's subtitle for `tier`, or the in-flight line when it
   *  is null. */
  private setPlaySub(tier: number | null): void {
    const sub = this.overlay.querySelector<HTMLElement>("#menu-play-sub");
    if (!sub) return;
    // The rule is screens.ts's, not a second copy of it. This method used to
    // restate the three-way ternary the menu's markup builds, which held only
    // while the two never diverged — and the seal step diverges them: it gives
    // an ordinary ladder floor a subtitle of its own, so a player riding the
    // car at the finished ladder watched their one stated objective turn back
    // into "Clear 10 bays in one run".
    // THE TERMS LINE FIRST, on the same rule the markup uses (screens.ts's
    // tierHubScreen: `ordinaryFloor`). The run card's second line is the
    // floor's terms — bays, clock, best — on every ordinary Mark, and
    // menuPlaySub's sentence only where it has something more urgent to say.
    // The ride patches this node in place, so without this branch the first
    // elevator move would swap the terms for "Clear 10 bays · opens Tier N"
    // for good: the exact drift menuPlaySub's own note warns about.
    if (
      tier !== null && tier >= 1 && tier <= MARK_COUNT
      && this.schoolPrompt() === null && nextStep(this.meta) !== "seal" && rigStarted(this.meta)
    ) {
      sub.textContent = S.hubRunTerms(
        tier, tier === S.SANDBOX_TIER ? loadBest(BOARD_SANDBOX) : loadBest(),
      );
      return;
    }
    sub.textContent = S.menuPlaySub(
      tier, CLAUSE_COUNT,
      tier !== null && nextStep(this.meta) === "seal"
        ? { owed: unsealedMarks(this.meta).length, sealed: this.meta.sealedMarks.includes(tier) }
        : null,
      // Same argument as the seal prompt beside it: the ride patches this node
      // in place, so anything the rendered markup passes has to be passed here
      // too or the line reverts to a different rule the moment the car moves.
      this.schoolPrompt(),
      // Same argument again: the ride patches this node in place, so the rule
      // has to be the same function the markup calls rather than a second
      // statement of it.
      tier === null ? null : S.tierOpenedBy(tier, this.towerState()),
      // …and the on-ramp's lock, for the third time and the same reason
      // (meta.ts's rigStarted). Not per-floor — every Mark is shut by it at
      // once — but it still has to travel with the ride, because the line it
      // selects is the one a player riding back down from the lobby must land
      // on.
      rigStarted(this.meta),
    );
  }

  private renderOverlay(): void {
    const g = this.game;
    // The Controls screen re-renders on every rebind interaction, and the
    // wholesale innerHTML rewrite below detaches whatever row held focus — a
    // keyboard or pad flow lost its place on every capture (the same defect
    // refreshDraft fixes for the draft, D4). The rebind rows carry a stable
    // per-action attribute, so the place is recorded here and restored below.
    const focusedBind = (document.activeElement as HTMLElement | null)
      ?.closest("[data-bind]")?.getAttribute("data-bind") ?? null;
    // TOGGLES need the same treatment, and needed it the moment one of them
    // started causing a re-render (onToggle's stickSling branch). A pad player
    // flipping Slingshot stick presses A on a row that this rewrite is about to
    // detach; without the restore below, focus falls back to the screen's
    // primary action and the thumb that meant to flip one switch is suddenly
    // hovering Back. Recorded by KEY, which is stable across the rewrite in
    // exactly the way the row element is not.
    const focusedToggle = (document.activeElement as HTMLElement | null)
      ?.closest("[data-toggle]")?.getAttribute("data-toggle") ?? null;
    // Every arm below rewrites overlay.innerHTML wholesale, so the HUD syncHud
    // has been patching is about to stop existing. See forgetHudCache.
    this.forgetHudCache();
    // WAS THE SCREEN BEING REPLACED ALREADY DIMMED? Asked of the outgoing DOM
    // rather than of a list of states, so a new modal cannot forget to join the
    // list. See app.css .modal-scrim--continued for what this suppresses.
    const hadScrim = this.overlay.querySelector(".modal-scrim") !== null;
    switch (this.state) {
      case "splash": this.overlay.innerHTML = S.splashScreen(); break;
      // THE TWO HALVES OF THE OLD MENU. Both are handed the identical arguments
      // — the front door (menuScreen) ignores the ones it no longer needs, the
      // hub (tierHubScreen) uses them all — so the split is a swap of the render
      // function, not two argument lists that could drift.
      case "menu":
      case "tiers": {
        this.resetRailBudget();
        const render = this.state === "menu" ? S.menuScreen : S.tierHubScreen;
        this.overlay.innerHTML = render(
          // The parked floor's OWN board, so the recap panel's one number
          // belongs to the floor the rest of the panel is describing — see
          // setSelectedTier, which does the same on every ride.
          this.towerState().selected === S.SANDBOX_TIER ? loadBest(BOARD_SANDBOX) : loadBest(),
          this.meta.salvage, this.storeState(), tierProgressFor(this.meta),
          // The first-session system (canvas A2/A3): the one computed NEXT
          // STEP, the live numbers for the subtitles, and the Guided
          // Tutorial entry until the coach has been finished or skipped.
          {
            step: nextStep(this.meta),
            install: this.nextInstall(),
            // THE ONE DIRECTIVE (A3) on the front door: "Start here" on the Play
            // button, which is the door the tutorial is now offered behind
            // (main.ts's tutorial-offer). Keyed on seenTutorial alone — onboarding
            // is optional, so a fresh save is "first launch" whether or not it
            // has earned a licence it may never earn.
            firstLaunch: !this.settings.seenTutorial,
            // IS THE STEP NEW TO THIS PLAYER (meta.ts's nextStepIsNew): the
            // alert mino lights only while the step's identity differs from
            // the one they last pressed through (onClick acknowledges it). The
            // screen gets the answer rather than the map, so it never has to
            // learn how a step spells its identity.
            fresh: nextStepIsNew(this.meta),
          },
          this.towerState(),
          // HOW MANY standing clauses the roof's run carries, for the primary
          // button's subtitle. The count and not the list: the menu used to be
          // handed today's clauses by name so the recap panel could print them,
          // and the day's schedule is now something the player meets at the
          // stops instead (screens.ts, above baseBayPanelHTML). CLAUSE_COUNT is
          // derived from the schedule itself (skydeck.ts), so the number on the
          // button cannot disagree with the run that produces it — and it is
          // date-independent, which the names never were.
          CLAUSE_COUNT,
          // THE PARKED TIER'S CONTRACTS, playable inline on the hub (screens.ts's
          // HubBoard). Only the hub renders them — the front door ignores the
          // arg — so it is built only there. `cards` is todaysContracts in its
          // own order, which is what makes a card's slot the index the "contract"
          // action reads.
          this.state === "tiers"
            ? {
                cards: this.todaysContracts(),
                cleared: this.meta.claimedContracts,
                allowance: this.contractAllowance(),
              }
            : undefined,
        );
        break;
      }
      // The first-Play tutorial offer (screens.ts's tutorialOfferModal): Play the
      // tutorial, or skip straight into the hub. Its own centred card on the neon
      // backdrop — it needs nothing but its own markup.
      case "tutorial-offer":
        this.overlay.innerHTML = S.tutorialOfferModal();
        break;
      // The profile rides along because the rack's slots say what to DO to
      // them, and that word is the device's (D7, bindings.ts's hintPress).
      case "workshop":
        this.overlay.innerHTML =
          S.workshopScreen(this.meta, this.profile, this.workshopSelected);
        break;
      // Tier S. The MODE ships (lib/devmode.ts), so this is no longer gated on
      // the build — it is gated on the door being open, and guarded here as
      // well as at the two entry points for the same reason the tower's
      // tierOpen is re-checked before newRun: a state reachable by a route
      // nobody has thought of yet must still refuse to draw. The build flag
      // now decides only whether the save-editing CHEATS are in the screen.
      case "sandbox":
        this.overlay.innerHTML = this.sandboxOpen()
          ? sandboxScreen({
              s: this.sandbox,
              meta: this.meta,
              best: loadBest(BOARD_SANDBOX),
              // THE fold. `SANDBOX` is inlined at build time, so a shippable
              // bundle contains `""` here and Rollup drops cheatRowHTML,
              // applyCheat, the marker and every cheat string with it. See
              // lib/sandbox-cheats.ts for why this is a string rather than a
              // flag the screen branches on.
              cheats: SANDBOX ? cheatRowHTML(this.meta) : "",
              // Tier S is a level SELECT, not a level GRANT — the sandbox
              // obeys the same tier gate as the tower it hides under.
              fullGame: this.fullGame(),
            })
          : "";
        break;
      case "contracts": {
        // The roof's board is not on the ladder, so it carries neither of the
        // two things a tier board does: no `progress` (nothing here banks a
        // milestone or ticks a half — see contractsTier), and a floor NAME in
        // place of a tier number the eyebrow could not truthfully print. Both
        // are the absence of a claim rather than a new one, which is why the
        // screen needed one optional prop and no branch of its own.
        const sky = this.contractsTier() === SKYDECK_CONTRACT_TIER;
        // THE SCHOOL'S BOARD is one fixed card and its own header — rung 5 of
        // the ground floor (contracts.ts's schoolBoard). Asked of the ladder
        // and not of `todaysContracts().length`, because the flag is about
        // which board this IS rather than about how many cards happen to be on
        // it, and every other surface that branches here asks the same
        // question.
        const school = !licenceDone(this.meta);
        this.overlay.innerHTML = S.contractsScreen({
          school,
          contracts: this.todaysContracts(),
          tier: this.contractsTier(),
          floor: sky ? "Skydeck" : undefined,
          // The PERSISTED clear list, not a session one. A Contract id embeds
          // the daily seed and tier, so today's board only ever matches today's
          // clears and the ticks reset themselves at the rollover — while a
          // tick that lived in memory vanished on any reload, which is exactly
          // when the player comes back to see what they'd already done.
          cleared: this.meta.claimedContracts,
          progress: sky ? undefined : tierProgressFor(this.meta),
          nextInstall: sky ? null : this.nextInstall(),
          // THE ON-RAMP'S BOARD SAYS WHAT IT IS FOR (screens.ts's foot). Never
          // on the roof: the Skydeck's Contracts bank no milestone, so a board
          // there cannot buy anything, first system or otherwise.
          firstSystem: !sky && licenceDone(this.meta) && !rigStarted(this.meta),
          // …AND THE SCHOOL'S BOARD SAYS WHEN ITS ONE CARD PAYS AGAIN
          // (meta.ts's schoolRescueOwed, screens.ts's `rescue`). The rescue
          // that keeps the ground floor from deadlocking is answered in
          // recordContractClear, so it works whether or not a screen mentions
          // it — but the player it exists for is looking at a spent card and a
          // shelf they cannot afford, and a tick reading "✓ Cleared" is this
          // app telling them the only thing left to press is finished. Asked
          // here because the predicate is the save's and this screen is handed
          // no meta.
          rescue: school && schoolRescueOwed(this.meta),
          allowance: this.contractAllowance(),
        });
        // THE BOARD INTRODUCES ITSELF, once. This is where a Tier is actually
        // completed — half of it is a Deep Run clear and the other half is
        // first-clear Contracts — and nothing had ever said so. Not on the
        // roof's board: the Skydeck's Contracts bank no milestone and tick no
        // tier, so a card promising both would be describing the wrong screen.
        // …AND NOT OVER THE SCHOOL'S BOARD EITHER. That board's whole header
        // is the introduction (screens.ts's `school` branch: what a Contract
        // is, that it cannot be lost, and what its one clear buys), so a card
        // on top of it would be the same explanation twice with a dismiss
        // button between the player and the thing being explained. The
        // watermark is left UNBURNED, so the tier board still introduces itself
        // properly the first time it opens after graduation — which is the
        // first time "three cards, a quota and a milestone" is true.
        if (!sky && !school && !this.meta.seenContractBoard) {
          const progress = tierProgressFor(this.meta);
          const board = this.todaysContracts();
          this.overlay.innerHTML += S.contractsIntroModal({
            needed: progress.needed,
            daily: board.length,
            // ASKED OF THE BOARD, not of PATTERN_SLOT. The card's sentence
            // about what limits a Contract is only true of the launch-budget
            // ones, and the board itself is the thing that knows whether the
            // exception is on screen behind the modal.
            pattern: board.some((c) => c.kind === "pattern"),
            milestone: progress.milestone,
          });
        }
        break;
      }
      case "contract-end":
        if (g && this.contract) {
          // THE SETTLEMENT'S OWN IDENTITY, carried to the card that reports it.
          // Read off the CONTRACT rather than off the parked floor: the
          // Contract is the thing that was settled, its tier is baked into the
          // id recordContractClear logged, and the tower is a control the
          // player could in principle have moved while the bay was open. Every
          // "no salvage, no tier" claim the card makes has to be the same claim
          // the recorder acted on, or the two disagree the moment either moves.
          const skyContract = isSkydeckBoard(this.contract.tier);
          this.overlay.innerHTML =
            S.hudHTML(this.hudOpts(g)) +
            S.contractEndModal({
              won: g.status === "won",
              name: this.contract.name,
              kind: this.contract.kind,
              // The same accessor the live panel counted with, so the card
              // reports the number the bay was actually judged on.
              lines: g.objectiveCurrent,
              goal: this.contract.goal,
              launchesUsed:
                this.contract.kind === "pattern"
                  ? g.shotsFired
                  : Math.min(this.contract.launches, g.shotsFired),
              launches: this.contract.launches,
              queue: this.contract.queue,
              // Cubes short of what the remaining lines still need — the exact
              // margin the attempt missed by, which is the one number worth
              // reading off a failed pattern bay.
              cubesWasted: Math.max(0, g.cubesRequired - g.cubesAvailable),
              award: this.contractAward
                ? {
                    firstClear: this.contractAward.firstClear,
                    completedTier: this.contractAward.completedTier,
                    salvage: this.contractAward.salvage,
                  }
                : null,
              sandbox: this.sandboxContract,
              // ONE field, deliberately, and everything below it left alone.
              // The obvious second edit is `nextInstall: sky ? null : …`, and
              // it is the wrong instinct: the roof's award row never reads it,
              // so the guard would be dead code — and a call site with two
              // things to remember is one that will eventually remember one.
              // The mode is stated once; the modal decides what it means.
              skydeck: skyContract,
              // THE SCHOOL'S CARD, on the same terms: the board this came off
              // is the ground floor's (todaysContracts), so the row that
              // settles it is the ladder's rather than the tier's.
              school: !licenceDone(this.meta),
              progress: tierProgressFor(this.meta),
              salvageTotal: this.meta.salvage,
              nextInstall: this.nextInstall(),
              nextContract: this.nextContract ? { name: this.nextContract.name } : null,
              boardComplete: this.contractBoardComplete,
              // THE HAND-OFF, asked of the same rule the menu asks (meta.ts's
              // nextStep). Never on the roof: a Skydeck clear banks nothing, so
              // it can fund no purchase. Read AFTER recordContractClear has
              // been persisted, which is what makes the answer the payout's.
              firstSystem: !skyContract && nextStep(this.meta) === "workshop"
                && !rigStarted(this.meta),
            });
        }
        break;
      case "preview":
        this.overlay.innerHTML = S.previewScreen({ note: this.previewNote });
        break;
      case "howto":
        this.overlay.innerHTML = S.guideScreen({
          chapter: this.guideChapter,
          topicId: this.guideTopic,
          meta: this.meta,
        });
        break;
      // The drill result, over the dead bay's own HUD — the same placement the
      // tutorial's failure card uses, and for the same reason: the readout the
      // card is talking about (lines against the goal, the budget it spent) is
      // right there to be pointed at.
      // Over the Workshop it was bought from — the screen behind the question
      // is what the question is about, and a player who says "not now" is
      // returned to the shelf they were still shopping on.
      case "sys-drill-offer": {
        const track = this.drillOffer;
        const spec = track ? DRILLS[`sys-${track}`] : undefined;
        if (track && spec) {
          this.overlay.innerHTML =
            S.workshopScreen(this.meta, this.profile, this.workshopSelected)
            + S.systemDrillOfferModal({
              name: upgradeById(track)?.name ?? track,
              drill: spec.name,
              brief: spec.brief,
            });
        }
        break;
      }
      // The shortfall card, over the shop it was pressed in — same placement
      // as the drill offer, for the same reason: "not now" returns the player
      // to the shelf they were still shopping on.
      case "ws-short": {
        const sf = this.shortfall;
        if (sf) {
          this.overlay.innerHTML =
            S.workshopScreen(this.meta, this.profile, this.workshopSelected)
            + S.salvageShortModal({
              name: sf.name, cost: sf.cost, have: this.meta.salvage,
              ...this.shortfallOffers(),
            });
        }
        break;
      }
      case "lesson-end":
        if (g && this.lesson) {
          this.overlay.innerHTML =
            S.hudHTML(this.hudOpts(g)) +
            S.lessonEndModal({
              won: g.status === "won",
              name: this.lesson.name,
              // THE LADDER'S STEP, not the lesson's index — two of the twelve
              // rungs are shop visits (meta.ts's schoolStepOfFlight), so a card
              // headed "5/12" after lesson 5 would be counting a different
              // ladder from the plate and the lobby beside it.
              step: schoolStepOfFlight(this.lessonIndex),
              total: this.lessonTotal,
              brief: this.lesson.brief,
              lines: g.linesTotal,
              shotsUsed: g.shotsFired,
              launches: g.level.launchBudget,
              // Both halves of the win condition on the card that reports it —
              // these bays are won on the goal AND the target, so a result that
              // named only the rows could not explain a broke loss.
              funds: lessonHasEconomy(this.lesson)
                ? { score: g.score, target: g.target }
                : null,
              // WHAT THE LADDER ASKS FOR NEXT, read AFTER the win has been
              // recorded — which is the whole point of asking the ladder
              // rather than the lesson. Clearing rung 4 opens the Contract
              // board and clearing rung 6's lesson does not; nothing a lesson
              // knows about itself can tell those apart, and the pair of flags
              // that used to try (`licence`, `courseComplete`) got the first
              // one wrong the day the shop moved in front of the run.
              next: schoolNextStep(this.meta)?.kind ?? null,
              // ...and the ladder's end, on the same terms as ever: a replay of
              // the last bay is not a graduation.
              courseComplete: g.status === "won"
                && this.lessonIndex >= LESSON_COUNT - 1
                && this.lessonFinishedCourse,
              // THE POSITION, separately from the graduation. The card's
              // forward action is chosen off this — there is no next lesson
              // from the top rung whether or not this win was the graduating
              // one, and offering "Next lesson →" there clamped the index back
              // onto the bay just finished and restarted it, every time.
              lastLesson: this.lessonIndex >= LESSON_COUNT - 1,
            });
        }
        break;
      // THE GRADUATION FLIGHT'S TWO ENDS. Both draw the DEEP RUN's own cards
      // over the live HUD rather than a lesson's, because the bay is a Deep Run
      // bay: a win is BAY CLEARED with the bay's four numbers on it, and a loss
      // is the bay-1 failure card with its diagnosis and a free retry. What
      // neither of them is is a run end — no score filed, no board posted to,
      // no seal priced — see the `graduation` field.
      case "exam-clear":
        if (g) {
          this.overlay.innerHTML =
            S.hudHTML(this.hudOpts(g)) +
            S.bayClearScreen({
              // BAY 1, because that is the bay: this is Tier 1's first bay
              // flown for real, and numbering it 12 (its rung) would name the
              // ladder rather than the thing on screen.
              bayNum: 1,
              bayName: g.level.name,
              funds: g.score,
              target: g.target,
              lines: g.linesTotal,
              scrap: g.scrapEarned + g.level.scrapPerBay,
              // THE ONE BAY CLEAR THAT OPENS A FLOOR, said on the line the card
              // otherwise spends on its bare "Continue". `lessonIssuedLicence` is
              // captured in onGameStatus BEFORE the licence is written, because
              // that write is exactly what would make a live read false — so a
              // re-flown graduation bay gets the ordinary hint rather than
              // announcing a licence the player has held for hours.
              hint: this.lessonIssuedLicence
                // …and it ends on the card's own neutral word rather than on
                // "tap to continue", for the reason bayClearScreen states: this
                // card is dismissed by a press of any kind, on any device.
                ? "Licence earned — Tier 1 is open · Continue"
                : undefined,
            });
        }
        break;
      case "exam-fail":
        if (g) {
          this.overlay.innerHTML = S.hudHTML(this.hudOpts(g));
          this.mountEndScrim(S.examFailHTML(
            g.lossReason, g.level,
            schoolStepOfFlight(GRADUATION_FLIGHT), this.lessonTotal,
          ));
        }
        break;
      case "drill-end":
        if (g && this.drill?.drill) {
          this.overlay.innerHTML =
            S.hudHTML(this.hudOpts(g)) +
            S.drillEndModal({
              won: g.status === "won",
              name: this.drill.drill.name,
              topic: this.drill.name,
              lines: g.linesTotal,
              goal: g.level.objectiveLines,
              shotsUsed: g.shotsFired,
              launches: g.level.launchBudget,
              brief: this.drill.drill.brief,
            });
        }
        break;
      case "settings":
        // The Fullscreen row mounts wherever the API can act (desktop included,
        // unlike the web-only in-game button) and MIRRORS the live window state
        // rather than a saved setting — so it is handed isFullscreen(), and a
        // fullscreen entered by F11 shows as on the moment Settings opens.
        this.overlay.innerHTML = S.settingsScreen(
          this.settings, this.storeState(), hapticsSupported(),
          fullscreenSupported(), isFullscreen(),
        );
        break;
      case "account":
        this.overlay.innerHTML = S.accountScreen(
          this.storeState().account!, this.storeState().restorable === true,
        );
        break;
      // Over the account screen it was pressed on, the way the seal notice
      // renders over the paused bay it is priced against — the screen behind
      // the question is what the question is about, and it names the account
      // ("Signed in as …") the panel deliberately does not interpolate.
      case "account-delete":
        this.overlay.innerHTML =
          S.accountScreen(this.storeState().account!, this.storeState().restorable === true)
          + S.accountDeleteModal(this.storeState().restorable === true);
        break;
      case "controls":
        this.overlay.innerHTML = S.controlsScreen({
          tab: this.controlsTab,
          settings: this.settings,
          padName: this.pad.detected(),
          padNonStandard: this.pad.nonStandardPad(),
          rebinding: this.rebinding,
          back: this.controlsBack,
        });
        break;
      case "leaderboard":
        this.overlay.innerHTML = S.leaderboardScreen(
          S.leaderboardRowsHTML(
            this.boardRows(this.boards.get(this.lbBoard, this.lbDay), S.fullBoard),
            undefined, this.lbBoard,
          ),
          {
            board: this.lbBoard,
            tier: this.ladderBoard(),
            sandbox: this.settings.devMode,
            // The roof's board arrives with the roof itself (meta.ts's
            // skydeckOpen), on the same rule Tier S's tab follows: a board for
            // a mode this save cannot fly is a tab that answers nothing.
            skydeck: skydeckOpen(this.meta),
            day: this.lbDay,
          },
        );
        break;
      case "playing":
        if (g) {
          this.overlay.innerHTML = S.hudHTML(this.hudOpts(g));
          // Mounted separately rather than concatenated: the card belongs
          // INSIDE the plant panel's column (see mountCoach), which a sibling
          // string appended after the HUD cannot express.
          if (this.tutorialStep !== null) {
            this.mountCoach(S.coachHTML(this.tutorialStep, g.level, this.profile));
          }
          // Flight School's deck, on the same terms and in the same place. This
          // is the mount that actually puts a lesson's first card on screen —
          // the copy in relabelHintSurfaces only redraws one that is already
          // there, when the input profile changes under it.
          if (this.lesson && this.lessonCard !== null) {
            this.mountCoach(S.lessonCardHTML(
              this.lesson, schoolStepOfFlight(this.lessonIndex), this.lessonCard, this.lessonTotal, this.profile,
            ));
          }
          this.lastNext = null;
          this.lastNextId = null;
          this.syncCoachReveal();
          this.syncRevealStage();
        }
        break;
      case "paused":
        if (g) {
          this.overlay.innerHTML =
            S.hudHTML(this.hudOpts(g)) +
            S.pauseModal(fullscreenButtonShown(), this.profile, {
              bond: g.bondCharges > 0,
              demo: g.level.bombCharges > 0,
              thaw: g.level.thawCharges > 0,
              auto: g.level.autoLaunchMs > 0,
            }, this.sealFace(), this.quitFace(), this.bayRetryOffered(),
            this.runRetryOffered(), this.settings.wheelRotates);
        }
        break;
      case "bayclear":
        if (g && this.run) {
          this.overlay.innerHTML =
            S.hudHTML(this.hudOpts(g)) +
            S.bayClearScreen({
              bayNum: this.run.levelIndex + 1,
              bayName: g.level.name,
              funds: g.score,
              target: g.target,
              lines: g.linesTotal,
              // What the bay actually paid, on both modes — the roof's rate is
              // half the ladder's and it is already in g.level (level.ts's
              // applySkydeckEconomy), so the card quotes the bay rather than
              // second-guessing the mode.
              scrap: g.scrapEarned + g.level.scrapPerBay,
              // …unless a clause is ARMING on the next bay, which is the one
              // thing worth displacing a real payout for. Three of the roof's
              // ten clears; undefined everywhere else, including every ladder
              // clear (see baySlot).
              slot: this.baySlot(),
            });
        }
        break;
      case "refit":
        if (g && this.run) {
          this.overlay.innerHTML = S.hudHTML(this.hudOpts(g)) + this.refitHTML();
          // The yard, once, on first arrival. Never over the FINAL INSPECTION
          // (see draftHTML): that screen is the last draft wearing the draft's
          // own machinery, and a card about spending scrap over a clause pair
          // would be answering a question nobody is being asked.
          if (!this.meta.seenRefit) {
            this.overlay.innerHTML += S.refitIntroModal({
              scrap: this.run.scrap,
              stops: Math.floor(RUN_LEVELS / REFIT_EVERY),
            });
          }
        }
        break;
      case "draft":
        if (g && this.run) {
          this.overlay.innerHTML = S.hudHTML(this.hudOpts(g)) + this.draftHTML(g);
          // The ratchet, once, on first encounter — and not over the Final
          // Inspection, which is a different rule with its own pair of cards.
          if (!this.meta.seenDraft && !this.pendingFinals.length) {
            this.overlay.innerHTML += S.draftIntroModal({
              offered: this.pendingOffers.length,
              picks: picksForRun(this.run),
            });
          }
        }
        break;
      // The tutorial handling its own failure. The HUD stays behind the card
      // on purpose: the numbers the card is explaining (Funds, Target, the
      // clock) are right there to be pointed at, which a run-end modal that
      // replaces the whole screen cannot do.
      case "coach-fail":
        if (g) {
          this.overlay.innerHTML = S.hudHTML(this.hudOpts(g));
          this.mountEndScrim(S.coachFailHTML(g.lossReason, g.level, g.level.name));
        }
        break;
      // The one-time seal notice, over whichever bay it was called from — the
      // same placement the tutorial's failure card uses, and for the same
      // reason: the thing being priced is THIS bay, and it is right there
      // behind the panel.
      case "seal-break":
        if (g && this.run) {
          this.overlay.innerHTML =
            S.hudHTML(this.hudOpts(g)) +
            S.sealBreakModal({
              bayNum: this.run.levelIndex + 1,
              // THE RUN'S OWN MARK, not the player's high-water tier. It is
              // this floor's stamp the retry spends, and on a re-fly of a
              // beaten Mark those two numbers are different.
              mark: this.run.mark,
              // …and the tier this run can actually open, which on that same
              // re-fly is none at all. It used to be tierProgressFor().tier,
              // i.e. markUnlocked, so a Mark-3 re-fly by a Mark-10 player was
              // promised "Tier 10 still opens" about a run that can move
              // nothing. (Codex review, PR #134.)
              tier: tierOpenableBy(this.meta, this.run.mark),
              // Counted off the ladder rather than off the list's length: a
              // save can hold a Mark the ladder no longer has (lib/store.ts
              // clamps values, not range), and "11 of 10 sealed" is the kind
              // of number that makes a player distrust every other one.
              sealed: MARK_COUNT - unsealedMarks(this.meta).length,
              // Long the first time ever, short every time after — held on the
              // app rather than re-asked here, because requestBayRetry has
              // already burned the watermark by now (see sealBreakExplain).
              explain: this.sealBreakExplain,
            });
        }
        break;
      case "won":
      case "lost":
        if (g && this.run) {
          // Read once, above the modal: the end card needs it twice (whether
          // to draw the retry at all, and which of its three faces), and it is
          // the same read the retry's own gate makes.
          const seal = sealStateFor(this.run, this.meta.sealedMarks);
          this.overlay.innerHTML = S.hudHTML(this.hudOpts(g));
          this.mountEndScrim(
            S.endModal({
              won: this.state === "won",
              score: this.finalScore(g, this.state === "won"),
              lines: this.run.linesTotal + g.linesTotal,
              baysCleared: this.run.levelIndex + (this.state === "won" ? 1 : 0),
              funds: g.score,
              best: loadBest(this.runBoard()),
              name: loadName(),
              rows: S.leaderboardRowsHTML(
                this.boardRows(
                  this.boards.get(this.runBoard(), this.boardDay()),
                  (rows) => S.endBoard(rows, loadName() || undefined),
                ),
                loadName() || undefined,
                this.runBoard(),
              ),
              reason: g.lossReason,
              bayNum: this.run.levelIndex + 1,
              bayName: g.level.name,
              runComplete: this.state === "won",
              // Post-run tier state: completion (if this run finished the
              // tier) plus where the tier stands now — the modal's payout row
              // became a progress row when salvage moved to tier completion.
              tierCompleted: this.lastTier?.completedTier ?? null,
              tierSalvage: this.lastTier?.salvage ?? 0,
              progress: tierProgressFor(this.meta),
              // A Tier S run has no tier state to report, so the modal swaps
              // that whole row rather than printing zeroes into it.
              sandbox: this.run.sandbox,
              sandboxSetup: this.run.sandbox ? this.sandboxSetupLine() : undefined,
              salvageTotal: this.meta.salvage,
              // Banked tallies plus the bay still on screen, added here for the
              // same reason `scrapEarned` and `lines` above are: the current bay
              // has not been through advanceRun, and on a loss never will be.
              grades: addGradeTally(this.run.grades, g.gradeTally),
              scrapEarned: this.run.scrapEarned + g.scrapEarned,
              // Banked bays plus the one still on screen. The current bay has
              // not been through advanceRun — and on a loss never will be — so
              // it has to be added here, exactly as scrapEarned above.
              salvagedFunds: this.run.salvagedFunds + g.salvagedFunds,
              volatileLosses: this.run.volatileLosses + g.volatileLosses,
              incineratedFunds: this.run.incineratedFunds + g.incineratedFunds,
              tiers: this.run.tiers,
              // runBoard(), not run.mark: a Tier S run's board is Tier S and a
              // Skydeck run's is the roof's, and labelling either with the Mark
              // it borrowed would say the score is on the ladder.
              boardTier: this.runBoard(),
              boardDay: this.boardDay(),
              // THE CONTRACTS ROUTE — is there a card left on today's board at
              // all. Asked of the same board the home screen asks, so the two
              // surfaces cannot disagree about whether there is anything there
              // to do.
              contracts: {
                remaining: this.todaysContracts()
                  .filter((c) => !contractClaimed(this.meta, c.id)).length,
              },
              // …and WHICH DOOR THE LOOP IS POINTING AT, handed over whole
              // rather than as a boolean about one of its five answers. The
              // card's main button is this step on a completed run (screens.ts
              // endModal's `stepRoute`), which is the owner's rule — "the main
              // button brings to the next logical step" — and it is the SAME
              // call the menu badges, so the end card and the home screen can
              // never send the player to two different doors.
              step: nextStep(this.meta),
              // THE BAY, OFFERED BACK — on a lost ladder run only. Tier S has
              // its bench one tap away and re-flies the same configuration
              // from the primary; the Skydeck is the day's single attempt, and
              // a retryable daily is a leaderboard nobody can read.
              //
              // ONE CALL ANSWERS BOTH QUESTIONS. sealStateFor returns null for
              // exactly the runs tracksLadder refuses, so "is there a seal
              // question here" and "which of the three is it" are the same
              // read — and the button's face comes from the SAME function
              // requestBayRetry gates its confirmation on (retryBreaksSeal is
              // defined on it), so the face and the panel that press opens can
              // never disagree about whether anything is being spent.
              retryBay:
                this.state === "lost" && seal !== null
                  ? { seal, mark: this.run.mark }
                  : undefined,
              // …EXCEPT ON BAY 1, where the bay and the run are the same deal
              // and Retry Run already hands it back free (run.ts's
              // retryIsWholeRun) — the same read the pause card takes.
              runRetry: this.runRetryOffered(),
            }),
          );
        }
        break;
    }
    /* ------------------------------------------------------------------------
     * WHAT A SCRIM COVERS, IT ALSO SEALS — for the KEYBOARD, once, here.
     *
     * padnav's sealBehindScrim went in for two panels and was called from the
     * two arms that mounted them: `account-delete` ("three presses from 'Delete
     * this player account?' reached Sign Out behind it") and `seal-break`. The
     * other eleven scrim states never got the call, and `.modal-scrim` stops a
     * mouse rather than a keyboard, so Tab walked under every one of them.
     * Tabbable controls reachable BEHIND the top scrim, counted by the 1.0.6
     * accessibility lane at 1280x720 over sim/uifit's own fixtures:
     *
     *    6  refit-intro — including `refit-done`, which spends the staged
     *       scrap and undocks the ship
     *   15  sys-drill-offer, workshop-short — including `buy-slot`, which
     *       spends salvage, and eight `select-system`
     *    9  pause, pause-armed — including the rail's fullscreen toggle,
     *       which re-solves the whole layout, and ⏸
     *    4  contracts-intro — three of them `contract`, which launches one
     *    2  draft-intro — two `pick-hazard`, which ratchets an axis
     *
     * What this file can check is the CALL, and sim/systems.ts checks it.
     *
     * The pad has been safe from all of it since padNavRoot shipped, which
     * scopes its roaming to the last scrim; this is the same bug in the other
     * modality, and it is worse there because Tab needs no aim — the player
     * cannot see the control their Enter is about to press.
     *
     * ONE CALL AT THE TAIL, not a call per arm, and that is the whole point.
     * "Is a scrim up" is a fact about the markup this render just wrote, the
     * same kind of fact COVERS_CANVAS is about; a per-arm call is a fact about
     * whoever last edited that arm, which is exactly how eleven states came to
     * be missing one. sealBehindScrim clears the attribute when no scrim is
     * mounted, so the states with no panel pay one children walk and answer
     * "nothing to seal" — and a new modal state is sealed the day it is
     * written, by nobody remembering anything.
     *
     * BEFORE THE FOCUS LANDING BELOW, because the landing is the half that
     * actually MOVES focus and it should read a screen that has already been
     * sealed. Measured in Chromium (Playwright 1194, a focused button under a
     * freshly-inert parent): `inert` does NOT blur what it covers — it takes
     * the subtree out of the tab order, Tab correctly steps to the panel, and a
     * real Enter or Space on focus the element still HOLDS activates it
     * anyway. Which is also why the blur below is here: today every seal
     * follows a wholesale innerHTML rewrite, so the focused element has been
     * destroyed and `activeElement` is <body> by the time this runs, but a
     * function that seals without checking is one in-place patch away from
     * leaving a live Enter on a control the player cannot see — the same
     * argument sealBehindScrim makes for clearing the attribute rather than
     * only setting it.
     *
     * The half of the screen that arrives LATE has its own call (mountEndScrim's
     * timer), for the same reason it has its own syncPadFocus.
     * --------------------------------------------------------------------- */
    sealBehindScrim(this.overlay);
    const sealedFocus = document.activeElement as HTMLElement | null;
    if (sealedFocus?.closest("[inert]")) sealedFocus.blur();
    // A scrim that replaced another scrim starts at full strength rather than
    // fading up from the live field: the field behind it was never bright.
    if (hadScrim) {
      // EVERY scrim in the overlay, not the first: a first-encounter card over
      // the refit yard or the draft (both of which are scrims themselves) puts
      // two here, and the one the player sees is the last.
      for (const el of this.overlay.querySelectorAll(".modal-scrim")) {
        el.classList.add("modal-scrim--continued");
      }
    }
    if (focusedBind) {
      this.overlay
        .querySelector<HTMLElement>(`[data-action="rebind"][data-bind="${focusedBind}"]`)
        ?.focus();
    } else if (focusedToggle) {
      this.overlay.querySelector<HTMLElement>(`[data-toggle="${focusedToggle}"]`)?.focus();
    }
    // BEFORE the pad's landing, deliberately. On a phone the tower's floors are
    // a scroller (app.css's "THE BUILDING ON A PHONE") and this parks it on the
    // floor the car is on; if the pad's selection is a DIFFERENT floor — the
    // player walked the stick up the shaft to read a locked Mark — padnav's own
    // reveal then moves the shaft the minimum needed to show it, and the
    // player's own navigation gets the last word over the default.
    this.parkTowerView();
    this.syncPadFocus();
    this.syncFullscreenControls();
    this.syncAttract();
    this.syncPlantRoof();
  }

  /**
   * THE PLANT PANEL'S ROOF, HANDED TO THE RENDERER (chute.ts's setChuteRoofY).
   *
   * The canvas draws the intake's lip, its warning plume, its blast and its
   * "−$" toast relative to the top edge of this panel, and the panel is
   * `height: auto`: it grows upward out of the 0.4296-of-the-field min-height
   * the authored chute geometry was derived from. On a Deep Run it measures
   * 0.4691..0.4913 of the field instead (sim/uifit's matrix, three devices),
   * and every one of those cues was drawn 28 to 44 world px too low — behind
   * the very chrome it exists to stay clear of. So the roof is MEASURED and
   * published, exactly as the field rect itself is.
   *
   * TWO TRIGGERS, because the panel's top edge moves for two different reasons.
   * A re-render can change which panel is mounted (a Contract's, a lesson's, a
   * carded one, or none at all on the menu) — that is this method, called at
   * the end of every renderOverlay. And a panel already on screen can CHANGE
   * HEIGHT without any re-render at all: syncHud patches the readout's figures
   * in place, and a bankroll crossing into four digits, a mod row gaining a
   * chip or a font finishing loading all move the roof. That is the
   * ResizeObserver, which is also what makes the first measurement free — the
   * callback fires once on observe with the box already laid out.
   *
   * The observer is re-pointed rather than re-created: `.plant` is destroyed and
   * rebuilt by every wholesale innerHTML rewrite, so the element to watch is
   * new each time while the callback never is.
   */
  private syncPlantRoof(): void {
    const plant = this.overlay.querySelector<HTMLElement>(".plant");
    this.plantRoofObserver?.disconnect();
    if (!plant) {
      // No panel on this screen (the menu, every modal-only state) — the maw is
      // bare and the authored roof is exactly right for it. This also covers
      // the attract demo, which draws the same chute through the same renderer
      // with no HUD over it at all.
      setChuteRoofY(CHUTE_ROOF_BASE_Y);
      return;
    }
    if (!this.plantRoofObserver && typeof ResizeObserver === "function") {
      this.plantRoofObserver = new ResizeObserver(() => this.measurePlantRoof());
    }
    this.plantRoofObserver?.observe(plant);
    // ...and measure now regardless, because a shell with no ResizeObserver
    // still has a panel, and because onResize calls this synchronously after
    // publishing a new field rect — the observer would not fire for a move that
    // left the panel's own box the same size.
    this.measurePlantRoof();
  }

  /**
   * One rect read, converted to world y through the field rect this frame was
   * published with.
   *
   * Through the PUBLISHED `--field-y` / `--fscale` rather than through a fresh
   * computeLayout call, on purpose: those two properties are what the panel is
   * positioned by (app.css's `.plant` bottom chain), so converting through them
   * is converting through the solve the browser actually laid the panel out
   * against. Re-solving here would be a second opinion about the same frame,
   * and the first opinion is the one on screen.
   *
   * BORDER-BOX TOP, which `getBoundingClientRect` gives and which is the edge
   * that occludes: `.plant` is `overflow: visible` and its PWR cap and crest
   * brow ride ABOVE that edge, so a layout-box measurement would place the roof
   * up at the cap's shoulder and lift every cue off the machine.
   */
  private measurePlantRoof(): void {
    const plant = this.overlay.querySelector<HTMLElement>(".plant");
    if (!plant) { setChuteRoofY(CHUTE_ROOF_BASE_Y); return; }
    const root = getComputedStyle(document.documentElement);
    const fy = parseFloat(root.getPropertyValue("--field-y"));
    const scale = parseFloat(root.getPropertyValue("--fscale"));
    // Nothing published yet (first paint beats the first solve in some shells).
    // Leave the roof where it is rather than guessing: setChuteRoofY clamps a
    // bad number, but it cannot clamp a wrong-by-a-scale-factor one.
    if (!Number.isFinite(fy) || !(scale > 0)) return;
    setChuteRoofY((plant.getBoundingClientRect().top - fy) / scale);
  }

  /**
   * renderOverlay for a re-render that is THE SAME VIEW REDRAWN, keeping the
   * player's place in whatever shelf they were reading.
   *
   * The reported bug: buy something on the Workshop and the shop pane jumps
   * back to the top. renderOverlay rewrites `overlay.innerHTML` wholesale, so
   * a purchase does not update the pane — it replaces it, and a fresh element
   * scrolls to 0. Measured on a 740x360 phone against a progressed save: a
   * 906px shelf in a 181px pane, the player 725px down it, and every BUY threw
   * them back to the first card. The stock they were shopping for is exactly
   * the stock that is furthest from the top.
   *
   * That pane is `.rack__rows` now and it is far shorter (44px plates in
   * place of ~120px cards), so the jump is a handful of pixels on the 360-tall
   * rows rather than 725 — but the Workshop gained a SELECTION in the same
   * rebuild, and every one of its five actions re-renders through here to keep
   * it. The seam earns its place twice over.
   *
   * NOT folded into renderOverlay itself, and that is the whole design of this
   * seam. The offsets are only worth keeping when the shelf the player is in
   * survives as the SAME shelf — a Workshop purchase, a guide topic chosen
   * beside an unchanged index. A re-render that swaps what the region CONTAINS
   * is navigation, and the top is the right answer there: switching Controls
   * tabs (`#controls-grid` holds a different pane) or Guide chapters
   * (`#guide-list` holds a different chapter's topics) still calls
   * renderOverlay directly, so the new content arrives read from its
   * beginning. Deciding that per call is something only the call site knows.
   *
   * The Controls screen's REBIND renders are the third same-view case and are
   * deliberately left alone: renderOverlay already restores focus to the row
   * being rebound, and `.focus()` drags it back into view on its own — the
   * same 740x360 measurement put that grid at 338px of 389 rather than at 0.
   * Nothing to fix there until that focus restore stops being the answer.
   *
   * The capture/restore rule itself is ui/scrollkeep.ts, pure and pinned in
   * sim/systems.ts; all this adds is the DOM either side of it.
   *
   * Synchronous, for renderSandboxInPlace's reason: the new elements are
   * already in the document and writing scrollTop forces the layout it clamps
   * against, so there is no frame to wait for. And it lands AFTER the focus
   * restores above deliberately — `.focus()` scrolls its element into view,
   * which is a coarser answer to the same question, and the exact offset
   * should win over it.
   *
   * THE PAD IS NOT DONE THERE, and that is what reseatPadSelection is for: a
   * restored offset and a landed selection are two answers to "where is the
   * player", and they have to be one.
   */
  private renderKeepingScroll(): void {
    const held = this.dataSignature(document.activeElement);
    const keep = captureScroll(this.overlay.querySelectorAll<HTMLElement>("[data-scroll]"));
    this.renderOverlay();
    restoreScroll(this.overlay.querySelectorAll<HTMLElement>("[data-scroll]"), keep);
    this.reseatPadSelection(held);
  }

  /**
   * A selector that names the control the player was holding, out of its own
   * data-attributes — the signature renderSandboxInPlace matches its chips by,
   * and the same thing renderOverlay's `data-bind` / `data-toggle` restores do
   * one attribute at a time. Empty for anything outside the overlay (a fresh
   * screen's `<body>`), which reads as "there was nothing to hold".
   *
   * Data-attributes rather than the element itself because the element is
   * exactly what a wholesale innerHTML rewrite destroys, and rather than an
   * index because the list it sits in changes shape across the render — the
   * card a purchase completes leaves the shelf for the ✓ Owned strip.
   */
  private dataSignature(el: Element | null): string {
    if (!(el instanceof HTMLElement) || !this.overlay.contains(el)) return "";
    return Array.from(el.attributes)
      .filter((a) => a.name.startsWith("data-"))
      .map((a) => `[${a.name}="${CSS.escape(a.value)}"]`)
      .join("");
  }

  /**
   * Put the PAD's selection back where the player can see it, after a
   * renderKeepingScroll has moved the shelf under it.
   *
   * THE BUG THIS EXISTS FOR (found in review of the scroll restore itself, and
   * a good example of why a re-render has two coordinates rather than one). A
   * pad player buys from the bottom of the Workshop shelf. The purchase
   * destroys the button they pressed, so syncPadFocus — inside the render —
   * lands focus on the screen's first primary action, and on this screen that
   * is a BUY button near the TOP of the shelf; focusOn reveals it, scrolling
   * the shelf up. Then the scroll restore puts the shelf back at 661. Measured
   * on a 740x360 phone: the ring sitting 605px above the fold, on "+1 slot ·
   * 70", with nothing on screen to say so. The next Confirm spends salvage on
   * an item the player never saw, and the next D-pad press teleports the shelf
   * back to the top to show them what they just bought.
   *
   * THE PROFILES THAT GET A LANDING AT ALL, which is landsFocus's question and
   * not a second one: a render only strands a selection if it placed one, so
   * whoever syncPadFocus lands focus for is exactly whoever this has to
   * re-seat. It was "gamepad only" while the pad was the only profile that got
   * a landing; a key-driven keyboard player now buys from the same shelf
   * through the same re-render and can be stranded by the same two pixels of
   * arithmetic. A mouse player's focus still falls to <body> — no ring,
   * nothing to press blind — and re-seating it there would paint a focus ring
   * on a screen nobody navigated with a key.
   *
   * TWO ANSWERS, in the order the player would want them:
   *
   *  1. THE SAME CONTROL, when the re-render kept it — a track bought at tier
   *     1 still offers tier 2 from the same card. focusOn rather than focus(),
   *     so ui/padnav.ts's own reveal arbitrates the last few pixels: it is the
   *     one piece of code that knows a selection is the CARD and not the
   *     button (canvas D4), and after a purchase the card above it may have
   *     left the shelf.
   *  2. THE NEAREST THING THE PLAYER CAN SEE, when it did not — a bought
   *     unlock leaves the shelf for the ✓ Owned strip. Only when the landed
   *     selection is genuinely off screen: padnav's pickInView reads the
   *     restored viewport and picks the target showing the most of itself, and
   *     a selection that is merely low in the pane is left exactly where the
   *     render put it.
   *
   * AND WHEN THE RESTORED VIEW HAS NOTHING TO SELECT, the selection wins and
   * the offset is spent bringing it in. That is not a corner case invented for
   * completeness: buy the last option on the Workshop shelf and what is left
   * at the bottom of the pane is the ✓ Installed and ✓ Owned strips and the
   * gated cards — spans and prices, not one focusable control (13 targets, all
   * of them above the fold, in the measurement above). Keeping the offset
   * there would mean keeping a ring the player cannot see, and this whole
   * method exists to say that the two must agree. focusOn's reveal is what
   * spends it, so the shelf moves exactly as far as showing the selection
   * needs — which is also, precisely, the behaviour of the render before any
   * of this existed.
   */
  private reseatPadSelection(held: string): void {
    if (!this.landsFocus()) return;
    const back = held ? this.overlay.querySelector<HTMLElement>(held) : null;
    // A control that came back DISABLED is not a selection: the purchase can
    // spend the last affordable salvage, and a disabled button cannot take
    // focus at all — so focusing it would leave the ring wherever the render's
    // own landing put it while `reveal` scrolled the pane away from it, which
    // is the exact failure this method is here to end. Fall through and pick
    // something live instead.
    if (back && !(back as HTMLButtonElement).disabled) { focusOn(back); return; }
    const el = document.activeElement as HTMLElement | null;
    const port = el?.closest<HTMLElement>("[data-scroll]");
    if (!el || !port) return;
    const pr = port.getBoundingClientRect();
    const er = el.getBoundingClientRect();
    // Any of it on screen at all is enough to leave alone: a selection low in
    // the pane is where the render meant to put it, and moving a ring the
    // player can already see is its own kind of lost place.
    if (Math.min(er.bottom, pr.bottom) - Math.max(er.top, pr.top) > 0) return;
    const targets = focusTargets(port);
    const idx = pickInView(
      targets.map((t) => {
        const r = t.getBoundingClientRect();
        return { x: r.left, y: r.top, w: r.width, h: r.height };
      }),
      { x: pr.left, y: pr.top, w: pr.width, h: pr.height },
    );
    focusOn(idx >= 0 ? targets[idx] : el);
  }

  /**
   * DOES THIS PLAYER'S DEVICE WANT FOCUS LANDED FOR THEM — the one predicate
   * behind both the landing (syncPadFocus) and the re-seat after a scroll
   * restore (reseatPadSelection), so the two can never disagree about who
   * gets a ring.
   *
   * THE PAD, ALWAYS: it has no other way in. A stick cannot move focus that
   * does not exist, so every fresh screen has to be given some (focusInitial),
   * and a pad is never held by accident.
   *
   * THE KEYBOARD, ONCE IT IS BEING USED — and the second clause is the whole
   * of the care here. `profile` is "keyboard" for every fine pointer from boot
   * (see the setProfile at startup: mouse and keyboard are ONE profile,
   * deliberately, because D2's hint table has one rendering for them), so a
   * profile test alone would paint a focus ring on every screen a mouse-only
   * desktop player opens — which is exactly what the old comment here refused
   * to do, in the same words, and rightly. `keyDriven` is the missing half:
   * the last input this player gave was a KEY, so a ring is the answer to
   * something they did rather than a decoration they never asked for. A mouse
   * press takes it straight back off (the pointerdown capture listener).
   *
   * WHAT IT FIXES. Every renderOverlay rewrites innerHTML wholesale, so on a
   * full screen transition a keyboard player's focus falls to <body> and
   * nothing re-landed it: press P and the pause card arrives with focus
   * nowhere, so reaching Resume meant Tab-walking nine controls that were
   * UNDER the scrim (the seal in renderOverlay's tail has since taken those
   * out of the order, which is what makes this landing land somewhere useful
   * rather than merely somewhere). In-place patches restored focus already —
   * the data-bind and data-toggle restores in renderOverlay — so the gap was
   * only ever the transitions, which is to say every modal in the game.
   */
  private landsFocus(): boolean {
    return this.profile === "gamepad" || (this.profile === "keyboard" && this.keyDriven);
  }

  /** A pad player needs focus to EXIST before the D-pad can move it: land it
   *  on each fresh screen's primary action (ui/padnav.ts's focusInitial) — and
   *  so does a keyboard player, who would otherwise start every screen at
   *  <body> and Tab in from the top (see landsFocus for which profiles and
   *  why). Never over focus that survived the render (the data-bind restore
   *  above, a browser-preserved input). */
  private syncPadFocus(): void {
    if (!this.landsFocus() || this.state === "playing") return;
    // Nothing to land on yet while a run-end scrim is held back for the dial
    // collapse: padNavRoot falls back to the whole overlay when no scrim is
    // up, so focusing now would put the ring on the dead bay's rail. The
    // hold's own timer calls this again the moment the modal is in.
    if (this.endScrimTimer !== null) return;
    const root = this.padNavRoot();
    const el = document.activeElement as HTMLElement | null;
    if (el && root.contains(el)) return;
    // Remembered, because a landing this render placed is what an AUTOREPEAT
    // of the key that caused the render would press next (onGlobalKey's
    // repeat guard). The pad needs no such guard — game/gamepad.ts emits
    // edges only, so a held A cannot fire two screens — and the keyboard's
    // repeat is the browser's.
    if (focusInitial(root)) this.keyLandedFocus = true;
  }

  /** The subtree pad navigation may roam. The modal states render the HUD
   *  and the modal into ONE overlay (renderOverlay concatenates them), so
   *  querying the whole overlay offered the covered rail, pause and
   *  fullscreen buttons under the scrim as focus targets — found in review:
   *  moving right off a modal's last action could walk focus onto an
   *  invisible control and the next A would press it, fullscreen included.
   *  The scrim covers everything beneath it, so while one is up it IS the
   *  navigable screen.
   *
   *  THE LAST SCRIM, NOT THE FIRST, and the difference is the whole bug this
   *  method exists to prevent, one layer up. The refit yard and the draft are
   *  THEMSELVES scrims, so a first-encounter card over either (refitIntroModal,
   *  draftIntroModal) puts two in the overlay — and `querySelector` returns the
   *  screen UNDERNEATH. On a pad, entering the yard for the first time focused
   *  `refit-done` behind the explanation and A undocked the ship; the first
   *  draft focused a `pick-hazard` and A ratcheted an axis. Both left their
   *  "seen" flag false, so the card came back next time over a decision the
   *  player had already been made to take blind.
   *
   *  Later in the overlay is painted on top — every scrim shares one z-index
   *  and renderOverlay appends the card after the screen — so the last one is
   *  the one the player can actually see. */
  private padNavRoot(): HTMLElement {
    const scrims = this.overlay.querySelectorAll<HTMLElement>(".modal-scrim");
    return scrims.length > 0 ? scrims[scrims.length - 1] : this.overlay;
  }

  /**
   * Points the menu's attract demo (game/attract.ts) at the canvas this render
   * just created, or stops it when the menu isn't on screen.
   *
   * Run from renderOverlay rather than setState because the menu re-renders
   * for reasons that aren't state changes at all (a store entitlement
   * resolving, a Workshop purchase returning here), and each one replaces the
   * canvas element the demo was drawing into. AttractDemo.mount keeps the bay
   * running across the swap; only leaving the menu tears it down.
   *
   * Also called from onResize, for the portrait rotate-guard: it is opaque and
   * covers the entire app, so a phone held upright would otherwise sit there
   * simulating a physics world behind a "Rotate your device" card.
   *
   * `is-live` is added optimistically and taken back if the demo declines
   * (reduced motion, no 2D context) — the class is what hides the description
   * paragraph the demo replaces, so it must never outlive a demo that isn't
   * actually drawing. Added BEFORE mount() because it is also what gives the
   * canvas its box: measured while still `display: none`, the demo would size
   * its backing store to nothing.
   */
  private syncAttract(): void {
    const covered = this.guard.classList.contains("show");
    // TWO HOSTS, ONE DEMO. The menu's panel plays MENU_BAY and the Full Game
    // preview's plays PREVIEW_BAY, and they are never up at the same time — so
    // they share this one AttractDemo instance rather than owning one each, and
    // whichever screen is on mounts it with the bay it wants. A second instance
    // would be a second physics world stepping for a screen nobody is looking
    // at, which is exactly what stop() exists to prevent.
    const panel = covered
      ? null
      : this.state === "menu"
        ? { sel: ".menu__demo", bay: MENU_BAY }
        : this.state === "preview"
          ? { sel: ".fullgame__demo", bay: PREVIEW_BAY }
          : null;
    const host = panel ? this.overlay.querySelector<HTMLElement>(panel.sel) : null;
    if (!host || !panel) {
      this.attract.stop();
      return;
    }
    const canvas = host.querySelector("canvas");
    host.classList.add("is-live");
    if (!canvas || !this.attract.mount(canvas, panel.bay)) host.classList.remove("is-live");
  }

  /** Reflects fullscreen STATE onto every fullscreen control currently
   *  mounted: the web-only in-game buttons (the HUD icon and the pause modal's
   *  row) AND the Settings switch. renderOverlay() recreates them from scratch
   *  on every state change, so this re-runs each time, not just at startup.
   *  Availability is decided earlier: where no Fullscreen API can do anything
   *  (the native shells, iPhone Safari), screens.ts renders no control at all —
   *  see platform.ts's fullscreenSupported/fullscreenButtonShown — so there is
   *  nothing here to hide, only state to keep honest.
   *
   *  The Settings switch is the reason this exists beyond labels: it is a LIVE
   *  mirror (onToggle writes no setting), so its aria-checked must follow the
   *  window — an F11 while Settings is open, or a rejected request — rather than
   *  the click that was aimed at it. */
  private syncFullscreenControls(): void {
    const fs = isFullscreen();
    this.overlay.querySelectorAll<HTMLElement>('[data-action="fullscreen"]').forEach((btn) => {
      btn.setAttribute("aria-label", fs ? "Exit fullscreen" : "Fullscreen");
      const label = btn.querySelector<HTMLElement>(".fs-label");
      if (label) label.textContent = fs ? "Exit Fullscreen" : "Fullscreen";
    });
    this.overlay.querySelectorAll<HTMLElement>('[data-toggle="fullscreen"]').forEach((row) => {
      row.setAttribute("aria-checked", String(fs));
    });
  }

  private onFullscreenChange = (): void => {
    this.syncFullscreenControls();
    // LEAVING FULLSCREEN MID-BAY IS A PAUSE, the same pause as ⏸ or the
    // portrait guard (onResize), and for the same reason: the viewport just
    // changed under a live bay and the layout is re-solving beneath it. It is
    // also the only way Escape can keep its promise. In browser fullscreen
    // Chromium consumes Escape whole — the page is never handed the keydown —
    // and the Electron shell claims it the same way (desktop/main.js), so a
    // player pressing the pause card's Esc in fullscreen got a fullscreen
    // exit and a bay still running. Pausing HERE, off the transition itself,
    // means every exit pauses whichever key or button caused it. Entering
    // fullscreen does nothing: it is the player's own gesture on a button.
    if (!isFullscreen() && this.state === "playing") this.pause();
  };

  /** Arm (or extend) the dimension watchdog for `ms`. See the WATCHDOG_*
   *  constants at the top of this file for what it is and why it exists.
   *
   *  Extending rather than restarting matters: boot arms a ten-second burst and
   *  the landscape lock resolving inside it must not shorten that, nor start a
   *  second interval racing the first. */
  private armWatchdog(ms: number): void {
    this.watchdogUntil = Math.max(this.watchdogUntil, Date.now() + ms);
    if (this.watchdogTimer !== null) return;
    this.watchdogTimer = window.setInterval(this.watchdogTick, WATCHDOG_TICK_MS);
  }

  private disarmWatchdog(): void {
    if (this.watchdogTimer !== null) window.clearInterval(this.watchdogTimer);
    this.watchdogTimer = null;
  }

  /**
   * THE DENSITY WATCH — the other axis a viewport can change on.
   *
   * Everything above this watches the viewport's SIZE, because every event a
   * page is given is about size: resize, orientationchange, visualViewport,
   * the watchdog's own comparison of innerWidth/innerHeight. None of them fire
   * when the display's DEVICE-PIXEL RATIO changes underneath a box that did
   * not move — drag a window from a 1x monitor to a 2x one, or plug in an
   * external display and have the OS move the window to it, and the CSS
   * viewport is identical in every number this file reads. The canvas kept its
   * old backing store and the field went on rasterising at half the resolution
   * the panel could show, permanently, until something else happened to
   * trigger a resize.
   *
   * A MediaQueryList is the event the platform does give for it, and this
   * RE-ARMS on every solve because such a list asks a fixed question: the one
   * that was watching "is the ratio still 1x" has nothing left to say once the
   * answer is 2x, so each change installs the next watch as its last act.
   *
   * It deliberately routes through onResize rather than resizing the canvas
   * itself. onResize is where renderScale's ceiling lives (MAX_RENDER_DPR, and
   * the lower COMPACT_MAX_RENDER_DPR on a phone-sized box), and a path that
   * sized the backing store from the raw devicePixelRatio would be a way to
   * spend three times the fill rate the frame budget was measured at by
   * plugging in a monitor. Re-solving is also what re-publishes --field-* for
   * the DOM chrome, which is free here and wrong to skip.
   */
  private armDprWatch(): void {
    const mm = window.matchMedia;
    if (!mm) return;
    this.dprMQ?.removeEventListener?.("change", this.onDprChange);
    this.dprMQ = null;
    for (const q of dprQueries(window.devicePixelRatio || 1)) {
      const mq = mm.call(window, q);
      // A query describing the ratio RIGHT NOW that does not match right now is
      // a query this engine cannot evaluate — an older WebKit meeting the range
      // form, say — and registering on it would be registering on a watch that
      // can never fire. Fall through to the next candidate instead.
      if (!mq.matches) continue;
      mq.addEventListener?.("change", this.onDprChange);
      this.dprMQ = mq;
      return;
    }
  }

  /** The ratio moved off the one the layout was solved at. Re-solve, which also
   *  re-arms this watch at the new ratio (see armDprWatch). */
  private onDprChange = (): void => {
    this.onResize();
  };

  private watchdogTick = (): void => {
    // Disarm on EXPIRY, not on a clean tick: the whole point is that the
    // viewport can go on being wrong for a while, so "it agreed once" is not
    // evidence that the burst is finished.
    if (Date.now() >= this.watchdogUntil) {
      this.disarmWatchdog();
      return;
    }
    this.resolveIfStale(true);
  };

  /**
   * Re-solve the layout if a fresh reading disagrees with the one the published
   * layout was made from. The heart of the watchdog, and the only place that
   * decides a stale layout is stale.
   *
   * `withInsets` is the cost dial. The frame loop calls this with `false`
   * sixty times a second and pays nothing for it: no probe, no allocation,
   * just the two numbers it is about to hand render() anyway (layout.ts's
   * sizeChanged). An inset-only change is invisible to that path by design —
   * the interval calls this with `true`, and owns exactly that case.
   */
  private resolveIfStale(withInsets: boolean): void {
    const w = window.innerWidth;
    const h = window.innerHeight;
    if (!withInsets) {
      if (sizeChanged(this.lastSolve, w, h)) this.onResize();
      return;
    }
    if (viewportChanged(this.lastSolve, readingOf(w, h, applySafeAreaInsets()))) this.onResize();
  }

  /** A layout solve that arrived while a text field on the overlay had focus,
   *  held until the field blurs — see onResize. */
  private solveDeferred = false;

  /** Is the player typing into a text field on the overlay? The question
   *  onResize asks before it touches the chrome. */
  private typingInOverlay(): boolean {
    const el = document.activeElement;
    if (!el || !this.overlay.contains(el)) return false;
    if (el instanceof HTMLTextAreaElement) return true;
    // Text-shaped inputs only. A range slider or a checkbox with focus has no
    // keyboard to wait for, and a window resized with one of those focused
    // would otherwise sit on a stale layout until the control blurred.
    return el instanceof HTMLInputElement
      && ["text", "search", "email", "url", "tel", "number", "password"].includes(el.type);
  }

  /**
   * A viewport change. Re-solves and publishes the layout — UNLESS a text
   * field on the overlay is being typed into, in which case the solve waits
   * for the field to blur (onOverlayFocusOut).
   *
   * The wait exists because of the soft keyboard. There is no keyboard plugin
   * and Android's default soft-input mode is adjustResize, so the IME SHRINKS
   * THE WEBVIEW by close to half its height, and window.innerHeight moves
   * mid-keystroke — once when the keyboard opens, once when it closes, and on
   * some IMEs once more per suggestion strip. Every one of those used to be a
   * full solve: --chrome-zoom, data-density, data-layout and the --field-*
   * rect rewritten under the player's finger. Measured at the run-end card
   * (sim/systems.ts, "Typing a name under a soft keyboard"): on a 1600x1000
   * tablet the keyboard's box solves to zoom 1.389 → 1 and roomy → regular,
   * and the focused field shrinks from 64px to 48px tall and moves; on a
   * 792x360 phone the mode flips wide → tall and --field-h halves. None of
   * it is for the player's benefit — the field it lays out is under a scrim —
   * and all of it is why the card felt "quirky to type in". The canvas's
   * backing store is the one thing kept honest meanwhile: it is not chrome,
   * and render() reads the window every frame and would draw stretched.
   *
   * The loop's belt (resolveIfStale) keeps asking while the size disagrees
   * with the last solve, which is the point: the moment the field is gone —
   * blurred, or removed by a re-render, which fires no focusout — the next
   * frame's ask goes through.
   */
  private onResize = (): void => {
    if (this.typingInOverlay()) {
      this.sizeCanvas(window.innerWidth, window.innerHeight);
      this.solveDeferred = true;
      return;
    }
    this.solveLayout();
  };

  /** The deferred solve's one trigger. Solves DIRECTLY rather than through
   *  onResize: document.activeElement is not reliably cleared while focusout
   *  is being dispatched, and a solve that re-asked the typing guard could
   *  defer itself forever. */
  private onOverlayFocusOut = (): void => {
    if (!this.solveDeferred) return;
    this.solveLayout();
  };

  /** The visual viewport's resize — the IME opening or closing, on top of
   *  every change the layout viewport also reports. Same solve as onResize,
   *  plus the one thing only this moment can do: keep the field being typed
   *  into in view. `nearest` because under adjustResize the scrim
   *  (overflow-y: auto) is what shrank, so the field is scrolled exactly as
   *  far as it must be and a card that still fits is not yanked. */
  private onViewportResize = (): void => {
    this.onResize();
    const el = document.activeElement;
    if (this.typingInOverlay() && el instanceof HTMLElement) {
      el.scrollIntoView({ block: "nearest", inline: "nearest" });
    }
  };

  /** The canvas's backing store for a CSS box. How many device pixels one
   *  CSS px gets: the ceiling depends on the viewport — a phone-sized one
   *  gets a lower one, because the frame is fill-bound and a 2017 phone
   *  cannot hold the budget at the ratio a desktop can. The whole derivation,
   *  with the numbers, is over renderScale in game/render.ts. Only the CANVAS
   *  is affected: the DOM chrome keeps the device's real ratio, so every
   *  letterform on screen stays as crisp as the panel can draw it.
   *
   *  Assigned only when the size actually moved: assigning canvas.width
   *  throws the backing store away and allocates a fresh one (see render.ts's
   *  note on the same), and the settle timers and the typing guard both
   *  arrive here at sizes that did not. */
  private sizeCanvas(w: number, h: number): void {
    this.dpr = renderScale(window.devicePixelRatio || 1, w, h);
    if (this.canvas.width !== Math.floor(w * this.dpr)
      || this.canvas.height !== Math.floor(h * this.dpr)) {
      this.canvas.width = Math.floor(w * this.dpr);
      this.canvas.height = Math.floor(h * this.dpr);
    }
  }

  /** The solve and publish onResize guards. */
  private solveLayout(): void {
    this.solveDeferred = false;
    const w = window.innerWidth;
    const h = window.innerHeight;
    this.sizeCanvas(w, h);
    // ...and re-aim the density watch at the ratio this solve was made at. It
    // has to be re-armed rather than registered once: a MediaQueryList asks a
    // FIXED question, so the list that was watching "still 1x" has nothing to
    // say once the answer is 2x. See armDprWatch.
    this.armDprWatch();

    // Safe-area insets first: the layout solver subtracts them from the usable
    // box, so they have to be current before computeLayout runs. Measured from
    // real CSS env() values (see lib/platform's applySafeAreaInsets) rather
    // than guessed per-device.
    const safe = applySafeAreaInsets();
    // Everything this solve is a function of, recorded BEFORE the solve so the
    // watchdog's question ("does a fresh reading still agree?") is asked
    // against the numbers actually used, whatever happens downstream.
    this.lastSolve = readingOf(w, h, safe);

    // Publish the solved layout (see game/layout.ts) to CSS: the letterboxed
    // field rect the canvas actually draws in, the rail's button size, and the
    // layout MODE as a `data-layout` attribute on <html>. The DOM HUD chrome
    // (plant panel, conveyor belt, side rail, kbd-hint) anchors to the FIELD at
    // any window aspect rather than drifting with the viewport edges, and the
    // rail's placement rules key off the mode — see app.css's --field-*/--fpx
    // and [data-layout] consumers.
    const l = computeLayout(w, h);
    const rs = document.documentElement.style;
    rs.setProperty("--field-x", `${l.ox}px`);
    rs.setProperty("--field-y", `${l.oy}px`);
    rs.setProperty("--field-w", `${l.fw}px`);
    rs.setProperty("--field-h", `${l.fh}px`);
    // The same world->CSS scale as --fpx, UNITLESS, for the rules that need it
    // as a multiplier rather than as a length. --fpx is px-valued (it is one
    // world pixel), and CSS has no way to divide a length back down to a bare
    // number — so a `transform: scale()` that has to track the field, like the
    // drag hint's pull-back arc, cannot be written from --fpx alone.
    rs.setProperty("--fscale", String(l.scale));
    // Gutters actually available OUTSIDE the field on each axis — what the rail
    // positions against. In "snug" this is the reserved band, in "wide"/"tall"
    // the natural letterbox gutter; either way the rail reads one number and
    // never has to know which mode produced it.
    rs.setProperty("--gutter-r", `${Math.max(0, w - l.ox - l.fw)}px`);
    rs.setProperty("--gutter-l", `${Math.max(0, l.ox)}px`);
    rs.setProperty("--gutter-b", `${Math.max(0, h - l.oy - l.fh)}px`);
    rs.setProperty("--rail-btn", `${l.railSize}px`);
    // The gap the solver budgeted the column with — the CSS reads it back so
    // the rendered stack matches the fit prediction exactly.
    rs.setProperty("--rail-gap", `${RAIL_GAP}px`);
    // The CRT comb's line and period, as CSS lengths that land on whole DEVICE
    // px (render.ts's scanlineMetrics). A stylesheet can only write CSS px and
    // a CSS px is not a pixel, so the authored `1px in 3px` only repeats
    // cleanly on a whole-number ratio. Published from HERE because the ratio is
    // precisely what can change under a window that never moved, and this path
    // is where armDprWatch lands when it does.
    //
    // From the RAW devicePixelRatio, not renderScale's capped answer: the cap
    // exists because the frame is fill-bound and says how much CANVAS the
    // budget can afford. It has nothing to say about a CSS gradient, which
    // rasterises at the panel's real density like the rest of the chrome.
    const comb = scanlineMetrics(window.devicePixelRatio || 1);
    rs.setProperty("--scanline-line", `${comb.line}px`);
    rs.setProperty("--scanline-period", `${comb.period}px`);
    // How far the chrome is magnified above its authored box (game/layout.ts's
    // chromeZoom). app.css's screen-anchored scaffolds put this straight into
    // `zoom`, so a browser window bigger than the reference renders the
    // reference LAYOUT at the reference PROPORTIONS rather than rendering
    // phone-sized furniture in the middle of a desktop.
    //
    // Its counterpart — how far the chrome had to shrink BELOW that box — is
    // still not published, and for the reason it never was: no rule can use a
    // shrink factor, because under the reference the answer is a structural
    // change rather than a smaller font. `data-density` is that channel, and
    // remains the solver's only switch into the stylesheet.
    rs.setProperty("--chrome-zoom", String(l.chromeZoom));
    document.documentElement.dataset.layout = l.mode;
    document.documentElement.dataset.density = l.density;

    const mobile = "ontouchstart" in window || w < 900;
    const covered = isPortrait() && mobile;
    this.guard.classList.toggle("show", covered);
    // The guard is opaque and covers the whole app, and it used to cover a bay
    // that KEPT RUNNING — physics stepping, the shift clock draining — behind a
    // card the player can neither see through nor reach past, so a rotation
    // (or a system overlay that resizes to portrait) could lose the run blind.
    // Going portrait mid-bay is a pause, exactly as if ⏸ had been tapped;
    // rotating back lands on the pause modal and resuming is the player's own
    // tap, never an ambush back into live physics.
    if (covered && this.state === "playing") this.pause();
    // The guard just went up or came down — the demo follows it (see
    // syncAttract). Cheap when nothing changed: mount() is a no-op once it's
    // already running against this canvas.
    this.syncAttract();
    // The field rect just moved, so the panel's roof moved with it even where
    // the panel's own box did not change size — which is precisely the case the
    // ResizeObserver cannot see. One rect read per resize (see syncPlantRoof),
    // after the properties it converts through have been published.
    this.syncPlantRoof();
  }

  // ---------------- game lifecycle ----------------
  /** "Play"/"Play again": starts a brand-new 10-bay run. Called synchronously
   *  from the Play/Start button's click handler (see onClick) — that's the
   *  one user gesture this auto-requests fullscreen from; browsers ignore
   *  fullscreen requests made outside a direct user-activation event, and
   *  every later transition (draft advance, bay restart) reuses whatever
   *  fullscreen state this call already established. */
  private startGame(): void {
    const selected = this.towerState().selected;
    if (!this.fullGame() && selected !== S.SANDBOX_TIER
      && (selected === S.SKYDECK_TIER || selected > FREE_TIER_LIMIT)) {
      this.offerFullGame();
      return;
    }
    // THE DOOR, RE-ASKED WHERE THE RUN ACTUALLY STARTS. Two buttons reach here
    // — the menu's primary and the Workshop's Start Run — and both render
    // themselves disabled while the floor is shut, so this is the guard rather
    // than the message: a state reachable by a route nobody has thought of yet
    // (a stale screen, a pad press landing on a re-rendered button, a
    // hand-edited save) must refuse rather than fly a run the tower says the
    // player has not earned. Same argument the sandbox's own re-check makes.
    //
    // BELOW the paywall offer, deliberately. An unentitled floor is also a
    // floor tierOpen refuses, and refusing it silently here would swallow the
    // one refusal on this screen that is an OFFER rather than a lock.
    if (!S.tierOpen(this.towerState(), selected)) return;
    void autoEnterFullscreenForRun();
    // The run gets a SNAPSHOT of the player's unlocks (see run.ts's
    // RunState.unlocks): a Workshop purchase made mid-run can't retroactively
    // change this run's draft pool, and the run never has to reach back into
    // localStorage.
    const startingScrap = this.meta.unlocks.includes("scrap-cache") ? 30 : 0;
    // THE SKYDECK IS A DIFFERENT RUN, not a Mark-10 run with a flag on it —
    // the day writes its clauses, the yard never opens and a bay costs one
    // notch (game/skydeck.ts). Built by that module for the same reason a Tier
    // S run is built by sandbox.ts: newRun states what a run IS, and a mode is
    // a small set of overrides on top of it.
    //
    // The LOADOUT is the one thing it shares with the ladder — safeLoadout,
    // bought against Mark 10's build budget. That is the whole of "you play
    // with the rig you have".
    if (this.towerState().selected === S.SKYDECK_TIER) {
      this.run = skydeckRunFor(safeLoadout(this.meta), this.meta.unlocks);
    } else {
      this.run = newRun(
        Date.now() >>> 0,
        this.meta.unlocks,
        startingScrap,
        safeLoadout(this.meta),
        // The floor the tower's car is parked on, not simply the unlocked Mark.
        // Flying a Mark already beaten earns nothing and advances nothing —
        // meta.ts's recordRunEnd gates its tier bookkeeping on
        // `runMark === markUnlocked(meta)` — so the lower floors are practice
        // and no rule had to change to make them safe.
        //
        // The LOADOUT stays the one bought against the unlocked Mark's budget
        // (safeLoadout above). Re-validating it against the picked floor would
        // mean dropping to a stock rig to fly an easier tier, which is the
        // opposite of what picking one is for.
        this.runMark(),
      );
    }
    this.contract = null;
    this.contractMusic = null;
    this.drill = null;
    this.lesson = null;
    this.lessonCard = null;
    this.submitted = false;
    this.lastTier = null;
    this.graduation = false;
    telemetry.startRun(this.run.mark, this.run.tiers, this.run.unlocks);
    this.startLevel();
  }

  /** (Re)starts the Game for the run's current levelIndex. Level 1 plays at
   *  the base level's startingFunds; every later bay's LevelConfig already
   *  has startingFunds bumped by the carried surplus (see run.ts's
   *  levelForRun) — so the Game itself needs no run-awareness at all. */
  private startLevel(): void {
    if (!this.run) return;
    this.pulse?.dispose();
    this.pulse = undefined;
    this.game?.destroy();
    this.congestion = 0;
    // Per-BAY state: a new bay forgets whatever beat the last one ended on.
    // Only here, not in startContract or startDrill — a Contract has
    // timeLimitSec 0 and the attract loop is untimed, so neither family can
    // reach the cue at all.
    this.timeBeat = -1;
    this.lastLaunchesSeen = -1;
    this.strokeCueHalf = -1;
    // levelForRun already seeds the bay's Bond Breaker charges from the run's
    // remaining magazine (RunState.bondCharges) — a consumable, not a per-bay
    // refill — so the config arrives complete and nothing is patched here.
    const cfg = levelForRun(this.run);
    // Tier S's belt override, and ONLY on a Tier S run.
    //
    // This used to be gated on SANDBOX — correct while the whole mode was a
    // developer build, and a silent no-op the moment it shipped: the screen
    // would have offered a Belt control that did nothing in every build a
    // player can install. It is gated on the RUN instead, which is also the
    // stricter rule: a ladder run cannot pick up a parade belt left selected
    // on the sandbox screen, however the mode was opened.
    if (this.run.sandbox) applySandboxMaterials(cfg, this.sandbox.material);
    this.game = new Game(cfg, {
      onShoot: (info) => {
        telemetry.shot(info); void tapHaptic(); playFx("shoot");
        if (!info.auto) this.pulse?.shot();
        this.dismissDragHint(); this.coachOnShoot();
      },
      onLineClear: (n, g) => {
        telemetry.lineClear(n, this.game?.elapsedMs ?? 0, g);
        this.onAchievementClear(n);
        void successHaptic(); playLineClear(n); this.excellenceCue(g);
        this.pulse?.clear();
        this.flashGoal(); this.coachOnLineClear();
      },
      onPieceLost: () => { void impactHaptic(); playFx("pieceLost"); },
      onBondBreak: () => {
        telemetry.ability("bond", this.game?.elapsedMs ?? 0); void impactHaptic(); playBondBreak();
      },
      // …and the lance, ON THE EVENT rather than at the button. Every input
      // path converges on Game.useThawLance — the rail, the plant chip, the
      // keyboard's C and the pad's LT — so a record wired to onGameAction
      // counted only the two that go through the DOM and quietly under-reported
      // every keyboard and gamepad use. That is the exact contract the event
      // exists for (see game.ts's onBombArmed note), and it is why bond is
      // recorded here and not at its own four call sites.
      //
      // The cue is a TAP, not the Bond Breaker's thump: one cube changed state,
      // and a field-wide impact for it would tell the player something bigger
      // happened than did.
      onThawLance: () => {
        telemetry.ability("thaw", this.game?.elapsedMs ?? 0); void tapHaptic();
        playFx("thawLance");
      },
      onSettleStart: () => { void successHaptic(); playFx("settleStart"); this.showSettleNote(true); },
      onImpact: (strength) => playImpact(strength),
      // A shipment clipping the top of the press on its way over. Quiet: this
      // is a GLANCE, not a landing, and the piece it happens to is still in the
      // air with its real impact still to come — a cue as loud as the landing
      // would make the smaller event sound like the bigger one.
      onCompactorHit: () => playFx("compactorImpact", { gain: 0.5 }),
      onCryoShatter: () => playFx("cryoShatter"),
      onExplosion: (kind) => { void impactHaptic(); playExplosion(kind); },
      // THE TWO SYSTEMS THAT ONLY EXIST ON A RIG, and the reason neither is
      // wired into startDrill or startContract below: a drill flies
      // makeBaseLevel(0) and a Contract flies levelForContract, and neither
      // runs applyUpgrades — so there is no hood and no liner in either mode,
      // and a handler there could only ever be a line that never fires.
      //
      // The hood gets a haptic as well as a cue. It is the one of the two that
      // answers something the PLAYER did on purpose (aiming an unusable
      // shipment into the flue), and a success the thumb can feel is how the
      // rest of this list marks a deliberate act.
      onIncinerate: (relief) => { void successHaptic(); playIncinerate(relief); },
      // The liner's is sound only. It rides on a landing that already fired
      // onImpact in the same frame, and a second buzz on top of that one would
      // read as the phone stuttering rather than as a system reporting.
      onCushionAbsorb: () => playCushionAbsorb(),
      onBombArmed: (armed) => playFx("bombArm", { rate: armed ? 1 : 0.85 }),
      onCongestion: (tier, tiers) => this.setCongestion(tier, tiers),
      // THE SHIFT ENDING, not the run ending. Overtime is still live: shots
      // already paid for are still in the air, their lines still pay, and a
      // payout here can still WIN the bay — so this is deliberately not a
      // funeral. It plays under the settling field for as long as that takes,
      // and whatever verdict lands replaces it (playStinger stops the previous
      // stinger, and syncMusic fires bayClear/gameOver on the status change).
      //
      // Stopping the bed is the point rather than a side effect: the clock is
      // out, no further launch is accepted, and the music dropping away is what
      // says so. This is the one moment mid-bay where that is correct.
      // The chime lands ON zero and the piece carries the settle that follows.
      // Both, not either: timeFinal is a 20s stinger whose job is the overtime,
      // and a stinger fading up is not an ANNOUNCEMENT — the instant the clock
      // hits zero needs an edge. Fired first, and it survives the stinger
      // because it is on the fx bus while playStinger only touches the bed.
      onTimeUp: () => {
        void impactHaptic();
        playFx("timeUp");
        playStinger("timeFinal");
      },
      // The bankroll's twin of the clock, and ALMOST the same shape: `broke` is
      // the moment the grace countdown starts and brokeSettle plays under the
      // bay while it converges.
      //
      // The difference is that this one can be UNDONE, and the first wiring did
      // not survive it. A line clear pays more than a launch costs, so a player
      // can climb back out mid-bay — and playStinger stops the bed, so a rescued
      // bay played on in total silence for the rest of its length. Found in
      // play: "a line cleared and my balance went up again... now my bay is all
      // silent."
      //
      // So the bed is kept and muted (playStinger's keepBed) rather than
      // stopped, and the rescue hands it back where it would have been. The
      // stinger IS stopped on the way out — the piece is about a countdown that
      // is no longer running — but nothing else announces the recovery: that is
      // the line clear's own cue, and a second sound saying the danger passed
      // would talk over the payout that ended it.
      onBroke: (stuck) => {
        if (!stuck) {
          stopStinger();
          restoreBed();
          return;
        }
        void impactHaptic();
        playFx("broke");
        playStinger("brokeSettle", true);
      },
      onStatus: (s) => this.onGameStatus(s),
    }, this.run.seed);
    telemetry.startBay({
      bay: this.run.levelIndex + 1,
      mark: this.run.mark,
      seed: this.run.seed,
      // The Skydeck is its own mode to the analyser, not a Mark-10 Deep Run
      // with different numbers: fixed daily seed, no refit behind it, standing
      // clauses on it. sim/playtest.ts groups on this, and pooling the two
      // would move the medians the ladder is tuned against.
      mode: telemetry.runMode(this.run),
      target: cfg.targetScore,
      timeLimitSec: cfg.timeLimitSec,
      cooldownMs: cfg.cooldownMs,
      launchCost: cfg.launchCost,
      scorePerLine: cfg.scorePerLine,
      compactorSpeed: compactorSpeedFor(cfg),
      compactorOpenCells: cfg.compactorOpenCells,
      compactorMinLineCells: cfg.compactorMinLineCells,
      tiers: this.run.tiers,
      notches: axisNotchList(this.run.ratchets),
      pieceSize: cfg.pieceSize,
    });
    // The coach runs on the FIRST bay of a Deep Run until it has been finished
    // or skipped once — set before setState so renderOverlay("playing") mounts
    // it with the HUD. A restart of bay 1 mid-tutorial starts it over, which
    // is the honest reset (the steps not yet performed weren't learned).
    this.tutorialStep =
      this.run.levelIndex === 0 && !this.settings.seenTutorial ? 0 : null;
    this.baysPlayed = bumpBaysPlayed();
    this.setState("playing");
    this.armDragHint();
  }

  /** Shows the finger-drag onboarding hint immediately on a brand-new
   *  player's very first bay (persisted via settings.seenDragHint);
   *  otherwise arms it as a once-per-session fallback if 15s pass at this
   *  bay's start with no shot fired. */
  private armDragHint(): void {
    if (this.dragHintTimer !== null) { window.clearTimeout(this.dragHintTimer); this.dragHintTimer = null; }
    // Back to the onboarding anchor. The misfire guide borrows this element and
    // leaves it pinned to wherever the last fumble was, which is nowhere in
    // particular by the time a new bay opens.
    this.overlay.querySelector("#drag-hint")?.classList.remove("drag-hint--at");
    // D3: past the first three bays the hint retires for good — the gesture
    // is learned, the rail is the control surface, and a looping finger over
    // a veteran's bay is chrome pretending to teach. (The counter is bumped
    // at bay start, so bays 1-3 still get the first-play and idle paths.)
    if (this.baysPlayed > 3) return;
    if (!this.settings.seenDragHint) {
      this.overlay.querySelector("#drag-hint")?.classList.remove("drag-hint--hidden");
    } else if (!this.dragHintShownThisSession) {
      this.dragHintTimer = window.setTimeout(() => {
        this.dragHintShownThisSession = true;
        this.overlay.querySelector("#drag-hint")?.classList.remove("drag-hint--hidden");
      }, 15_000);
    }
  }

  /**
   * A release that never pulled hard enough to count (cannon.ts's
   * MIN_FIRE_RATIO). Nothing was fired and nothing was spent — this is purely
   * the telling.
   *
   * Two layers, because they answer different questions and a player needs both
   * at different moments. The SOUND always plays: it answers "did anything
   * happen", which is the question a fumbled tap raises every single time, and
   * it costs nothing to answer. pieceLost pitched up and quiet, so the ear
   * files it under "cargo didn't make it" rather than under a new alarm.
   *
   * The GUIDE answers "what should I have done", and that one goes stale fast —
   * a player fumbling three times in four seconds is not failing to understand
   * the gesture, they are fighting their grip, and re-teaching them mid-fumble
   * is nagging. Hence the rate limit, and hence it stands down entirely while
   * the onboarding hint is already on screen showing the same thing.
   */
  private onMisfire = (clientX: number, clientY: number): void => {
    playFx("pieceLost", { rate: 1.5, gain: 0.42 });
    this.showMisfireGuide(clientX, clientY);
  };

  /**
   * Replay the finger-drag hint AT THE THUMB, as a correction rather than an
   * invitation.
   *
   * The same element and the same keyframes as the onboarding loop — its dot
   * already travels down and left, which is the gesture — repositioned and run
   * once. `drag-hint--at` is what switches its anchor from the fixed
   * field-relative one to the release point; the CLAMPING lives in the
   * stylesheet with the rest of that arithmetic, because the reason it exists
   * (the gesture reaches below its anchor and the plant panel is down there) is
   * already written down at --hint-clear, and splitting the two would let one
   * drift without the other.
   */
  private showMisfireGuide(clientX: number, clientY: number): void {
    const hint = this.overlay.querySelector<HTMLElement>("#drag-hint");
    if (!hint) return;
    // The onboarding loop is already demonstrating this. Two copies of one
    // lesson, one of them jumping to the thumb, reads as a glitch.
    if (!hint.classList.contains("drag-hint--hidden")) return;
    const now = performance.now();
    if (now - this.lastMisfireGuide < MISFIRE_GUIDE_MIN_GAP_MS) return;
    this.lastMisfireGuide = now;

    if (this.misfireGuideTimer !== null) window.clearTimeout(this.misfireGuideTimer);
    const at = this.fitGuideToField(hint, clientX, clientY);
    hint.style.setProperty("--hint-ax", `${at.x}px`);
    hint.style.setProperty("--hint-ay", `${at.y}px`);
    hint.classList.add("drag-hint--at");
    hint.classList.remove("drag-hint--hidden");
    // RESTART the keyframes, or this guide plays exactly once per page load.
    // `drag-hint--at` overrides duration/iteration-count/fill-mode but NOT
    // animation-name, so it re-parameterises the same hint-dot/hint-arc
    // animations rather than starting new ones. At iteration-count 1 with
    // fill-mode forwards, the first misfire runs them to their finished state
    // and they STAY there — re-adding the class on the second misfire changes
    // nothing, and the player gets an anchored, invisible box holding the last
    // keyframe (dot released, arc faded). Toggling the class cannot fix it for
    // the same reason: the animation is the same one throughout.
    //
    // cancel() then play() is the restart that works on a CSS animation whose
    // name never changed. Ordered after the class flip so the animations are
    // already carrying the --at timing, and after --hidden is dropped so they
    // are not still play-state: paused. Guarded because the reduced-motion
    // rule sets `animation: none`, where this correctly finds nothing to run.
    if (typeof hint.getAnimations === "function") {
      for (const anim of hint.getAnimations({ subtree: true })) {
        anim.cancel();
        anim.play();
      }
    }
    this.misfireGuideTimer = window.setTimeout(() => {
      this.misfireGuideTimer = null;
      hint.classList.add("drag-hint--hidden");
      // Held until the fade finishes: dropping --at at the same moment would
      // teleport the box back to its onboarding anchor mid-fade, so the last
      // thing the player sees is the guide sliding across the bay.
      window.setTimeout(() => hint.classList.remove("drag-hint--at"), MISFIRE_GUIDE_FADE_MS);
    }, MISFIRE_GUIDE_MS);
  }

  /**
   * Nudge the guide's anchor until the whole gesture is somewhere the player
   * can actually watch it.
   *
   * Two obstacles, and only one of them is unconditional. HORIZONTALLY the
   * field's edges always bound it — the pull travels left, so a thumb near the
   * left wall would drag the dot off the world. VERTICALLY only the plant panel
   * blocks, and only where the panel IS: it is opaque and sits above the canvas
   * (z-index 6), so a gesture drawn beneath it is a gesture nobody sees — but
   * the panel covers the bottom-LEFT, and a fumble out over the bay has clear
   * air under it. An earlier version clamped vertically without checking, and
   * hauled every right-hand fumble a couple of hundred px up the screen to
   * dodge a panel it was never over.
   *
   * The panel is MEASURED, not derived from its frame fractions, which is what
   * makes the tutorial's taller panel (and a Contract's shorter one) need no
   * special case at all — each is simply a different rect.
   *
   * The gesture's own dimensions come back out of the stylesheet (--hint-reach,
   * --hint-pull-x), so this and the animation cannot disagree about how far the
   * finger travels. Both are registered as <length> in app.css precisely so
   * they read back as numbers.
   */
  private fitGuideToField(hint: HTMLElement, clientX: number, clientY: number): { x: number; y: number } {
    const cs = getComputedStyle(hint);
    const num = (prop: string, fallback: number): number => {
      const v = parseFloat(cs.getPropertyValue(prop));
      return Number.isFinite(v) ? v : fallback;
    };
    // The box is 160px square and centred on its anchor (app.css's negative
    // margins), so the anchor sits HALF in from each edge of it.
    const HALF = 80;
    const reach = num("--hint-reach", 146);
    const pullX = num("--hint-pull-x", -35); // negative — the pull goes left
    const root = getComputedStyle(document.documentElement);
    const fx = parseFloat(root.getPropertyValue("--field-x")) || 0;
    const fy = parseFloat(root.getPropertyValue("--field-y")) || 0;
    const fw = parseFloat(root.getPropertyValue("--field-w")) || window.innerWidth;

    // Horizontal: the dot starts a little right of the anchor and travels
    // pullX left of that. Keep both ends on the field, with a little air.
    const PAD = 20;
    const minX = fx + PAD - pullX;
    const maxX = fx + fw - PAD;
    const x = Math.max(minX, Math.min(maxX, clientX));

    let y = Math.max(fy + 8, clientY);
    const plant = this.overlay.querySelector(".plant")?.getBoundingClientRect();
    if (plant && plant.height > 0) {
      // Does the gesture pass over the panel at all? Its span runs from the
      // dot's furthest reach left to a little right of the anchor.
      const gestureLeft = x + pullX - PAD;
      const gestureRight = x + PAD;
      if (gestureRight > plant.left && gestureLeft < plant.right) {
        // Same bound the onboarding anchor takes: the dot's deepest point
        // (box top + reach) must land above the panel, plus a little daylight.
        y = Math.min(y, plant.top - reach + HALF - 8);
      }
    }
    return { x, y: Math.max(fy + 8, y) };
  }

  /** Hides the drag hint for good once a real shot fires, and marks it seen. */
  private dismissDragHint(): void {
    if (this.dragHintTimer !== null) { window.clearTimeout(this.dragHintTimer); this.dragHintTimer = null; }
    // A real shot retires the misfire guide too. The --at anchor is NOT cleared
    // here: the element is mid-fade, and moving it back to the onboarding
    // anchor in the same frame would send the guide sliding across the bay on
    // its way out. armDragHint clears it instead, which is the moment the
    // anchor next has to be right.
    if (this.misfireGuideTimer !== null) {
      window.clearTimeout(this.misfireGuideTimer);
      this.misfireGuideTimer = null;
    }
    this.overlay.querySelector("#drag-hint")?.classList.add("drag-hint--hidden");
    if (!this.settings.seenDragHint) {
      this.settings.seenDragHint = true;
      saveSettings(this.settings);
    }
  }

  // ---------------- interactive coach (first-run tutorial, issue #23) -------
  /** Move the coach forward to step `to` (never backward — actions can arrive
   *  out of order, e.g. a shot fired straight from the aim step skips rotate
   *  rather than un-teaching it). */
  private coachAdvance(to: number): void {
    const g = this.game;
    if (this.tutorialStep === null || g === null || to <= this.tutorialStep) return;
    this.tutorialStep = to;
    // Entering the rotate step: rotation counts from here, not from bay start,
    // so a rotate tapped earlier can't satisfy the step retroactively. Safe to
    // snapshot even though the step is entered from a shot: onShoot fires
    // AFTER markShot resets the fresh piece's rotation, so the baseline read
    // here is the new piece's, and only a real ⟲/⟳ tap can move it.
    if (to === 1) this.tutorialTurns = g.cannon.quarterTurns;
    this.mountCoach(S.coachHTML(to, g.level, this.profile));
    this.syncCoachReveal();
  }

  /** Puts the coach's or the lesson's card INSIDE the plant panel, as its first
   *  child — where app.css lifts it into a LAYER over the panel's box while
   *  `data-carded` is set (see that section's overlay rules).
   *
   *  The DOM position is the same one this method has always used and it is
   *  still load-bearing, for a new reason: `.plant` is `position: absolute`, so
   *  being its child is what makes the panel the card's containing block. A
   *  card mounted as a sibling of the HUD would have to re-derive the panel's
   *  rect from `--field-*` and would drift from it the moment either changed.
   *
   *  What the card no longer does is take height out of the panel's column. It
   *  used to be a block in that flow, with `[data-carded]` rules hiding the
   *  readout beneath it to make the room — which meant that while a card was up
   *  the panel WAS the card, and the owner reported exactly that: closing a tip
   *  had to reveal a HUD nobody knew was there. The readout stays mounted and
   *  visible at whatever its reveal stage allows now, and the card sits over it.
   *
   *  renderOverlay emits the card AFTER the HUD string (it cannot nest it
   *  there without threading markup through hudHTML), so the freshly-parsed
   *  node gets moved in here; coachAdvance's later swaps replace it in place
   *  and keep the position. */
  private mountCoach(html: string): void {
    const plant = this.overlay.querySelector(".plant");
    const existing = this.overlay.querySelector("#coach");
    if (existing) {
      existing.outerHTML = html;
      return;
    }
    if (plant) plant.insertAdjacentHTML("afterbegin", html);
    else this.overlay.insertAdjacentHTML("beforeend", html);
  }

  /** Publishes the coach's step onto the HUD as `data-coach`, which is what
   *  drives the plant panel's PROGRESSIVE REVEAL (see app.css's
   *  `.hud[data-coach]` rules): a first-time player meets the readout one
   *  block at a time — Reload/Launches once the first shot is away (step 1),
   *  and the economy tier (title, Funds/Target, Time, the meta row, Build)
   *  when the card leaves and its space in the panel comes back. See the CSS
   *  for why that last tier waits for dismissal rather than landing on the
   *  step that explains it.
   *
   *  An ATTRIBUTE rather than a re-render: the plant's readouts are patched
   *  per-frame by syncHud against live element ids, so rebuilding the HUD on
   *  every step would fight that. CSS hides; nothing about the HUD's markup
   *  or its sync path changes. Absent attribute = full HUD, which is what
   *  every non-tutorial run (and every run after finishTutorial) gets. */
  private syncCoachReveal(): void {
    const hud = this.overlay.querySelector<HTMLElement>("#hud");
    if (!hud) return;
    if (this.tutorialStep === null) delete hud.dataset.coach;
    else hud.dataset.coach = String(this.tutorialStep);
    this.syncCarded(hud);
  }

  /**
   * "A TEACHING CARD IS SHARING THE PLANT PANEL'S COLUMN" — the one fact a
   * dozen layout rules in app.css actually need, published as `data-carded`.
   *
   * It exists because those rules were all written against `data-coach`, back
   * when the four-card deck was the only card there was. Flight School mounts
   * its card into the same slot (mountCoach, .coach) and deliberately does NOT
   * set `data-coach` — a lesson has a stage, not a step — so every one of them
   * silently stopped applying the moment the ladder shipped. Measured on the
   * live app at 640x360, lesson 1:
   *
   *   - the plant kept `pointer-events: auto`, so the bottom-left 41% x 37% of
   *     the screen SWALLOWED THE SLINGSHOT DRAG — under a card reading "pull
   *     back anywhere on the field". The stylesheet comment above that rule
   *     predicts this exact failure in as many words;
   *   - `max-height: calc(0.52 * var(--field-h))` — the card's height cap, the
   *     number the whole deck-vs-panel argument rests on — read `none`;
   *   - the aim-through fade did not fire, so the panel stayed opaque over the
   *     arc the player was pulling, in the mode that teaches the arc;
   *   - the panel stayed `space-between` with most blocks hidden, stranding one
   *     row at the bottom of an empty box.
   *
   * SEPARATE FROM BOTH `data-coach` AND `data-reveal`, and that is the whole
   * point: `data-coach` carries the old deck's STEP (two rules key on a
   * specific one), `data-reveal` carries a lesson's STAGE, and neither of those
   * numbers is what a layout rule wants to ask. This asks the question they
   * were all really asking.
   */
  private syncCarded(hud: HTMLElement): void {
    const carded = this.tutorialStep !== null || (this.lesson !== null && this.lessonCard !== null);
    if (carded) hud.dataset.carded = "1";
    else delete hud.dataset.carded;
  }

  /** Per-frame step detection (called from syncHud, so it reads the same live
   *  game state the HUD does). Only the rotate step advances from here — a
   *  ⟲/⟳ tap has no event of its own, so it's read off the cannon. The aim
   *  step deliberately does NOT advance on live drag state any more: it waits
   *  for coachOnShoot, i.e. the gesture COMPLETING. Advancing on mid-drag
   *  thresholds is what made the old deck's Power and Launch cards flash past
   *  unread — see coachSteps' one-card-per-completable-action note. */
  private syncCoach(g: Game): void {
    if (this.tutorialStep === 1 && g.cannon.quarterTurns !== this.tutorialTurns) {
      this.coachAdvance(2);
    }
  }

  /** The first completed shot finishes the aim/power/release card — unless
   *  the shot just loaded an O. The O is the one rotation-invariant piece, so
   *  mounting the rotate card over it would demonstrate that the button does
   *  nothing (playtest, 2026-08-09: "the rotate example ends up on a
   *  square"). Staying on the fire card one more shot costs little — the
   *  7-bag deals at most one O per seven shipments. */
  private coachOnShoot(): void {
    if (this.tutorialStep !== 0) return;
    if (this.game?.cannon.currentType === "O") return;
    this.coachAdvance(1);
  }

  /** A cleared row finishes the row step — and the rotate step too, if the
   *  player got there without ever tapping ⟲/⟳: a completed line is proof the
   *  lesson's GOAL is understood, and holding the card hostage to one specific
   *  input would stall the coach for a player who is already succeeding. */
  private coachOnLineClear(): void {
    if (this.tutorialStep === 1 || this.tutorialStep === 2) this.coachAdvance(3);
  }

  /** Finish or skip: drop the coach and persist the seen-flag so it never
   *  auto-runs again (the How to Play screen can replay it on demand). */
  private finishTutorial(): void {
    this.tutorialStep = null;
    this.overlay.querySelector("#coach")?.remove();
    // Skipping is a request for the full HUD, not a stripped one — the reveal
    // is a teaching aid, so it ends when the teaching does, however it ended.
    this.syncCoachReveal();
    if (!this.settings.seenTutorial) {
      this.settings.seenTutorial = true;
      saveSettings(this.settings);
    }
  }

  /** Composite leaderboard/best score for the run that just ended (`won` =
   *  the bay-10 clear; every other end is a loss). Bays cleared and lines
   *  weigh far more than the funds in hand — see run.ts's finalRunScore. */
  private finalScore(g: Game, won: boolean): number {
    const cleared = (this.run?.levelIndex ?? 0) + (won ? 1 : 0);
    return finalRunScore(cleared, (this.run?.linesTotal ?? 0) + g.linesTotal, g.score);
  }

  /**
   * Fly one guide drill (game/drills.ts).
   *
   * Modelled on startContract line for line, because a drill is the same kind
   * of bay: no run to advance, no clock unless the lesson IS the clock, and a
   * loss that costs nothing. The differences are all subtractions —
   *
   *  - No telemetry. `startBay`/`startRun` record a session the balance sweeps
   *    read, and a drill is not one: it ships authored material rates far above
   *    anything the ladder deals, so counting it would poison the very numbers
   *    it was built beside. sim/ constructs drills directly when it wants them.
   *  - No coach. The guide IS the coach here; a tutorial card over a drill card
   *    would be two lessons on one screen.
   *  - No music roll. A drill takes the menu bed's neighbour rather than a
   *    Contract's rolled special — see syncMusic.
   *
   * `topic` is carried rather than the DrillSpec alone so the result card can
   * point back at the paragraph the player came from, and so "Try Again"
   * rebuilds from the same row.
   */
  private startDrill(topic: GuideTopic): void {
    if (!topic.drill) return;
    this.game?.destroy();
    this.congestion = 0;
    this.run = null;
    this.contract = null;
    this.contractMusic = null;
    this.nextContract = null;
    this.submitted = false;
    this.tutorialStep = null;
    this.lesson = null;
    this.lessonCard = null;
    this.graduation = false;
    this.drill = topic;
    const cfg = levelForDrill(topic.id, topic.drill);
    // The seed is FIXED per drill (drillSeed), so "Try Again" is the same bay —
    // same wind, same 7-bag deal, same standing wall. A lesson you can only
    // half-repeat is not a lesson; the same argument restartBay makes for a
    // Contract.
    this.game = new Game(cfg, {
      onShoot: (info) => {
        telemetry.shot(info); void tapHaptic(); playFx("shoot");
        this.dismissDragHint();
      },
      onLineClear: () => { void successHaptic(); playLineClear(1); this.flashGoal(); },
      onPieceLost: () => { void impactHaptic(); playFx("pieceLost"); },
      onBondBreak: () => { void impactHaptic(); playBondBreak(); },
      onThawLance: () => { void tapHaptic(); playFx("thawLance"); },
      onSettleStart: () => { void successHaptic(); playFx("settleStart"); this.showSettleNote(true); },
      onImpact: (strength) => playImpact(strength),
      onCompactorHit: () => playFx("compactorImpact", { gain: 0.5 }),
      onCryoShatter: () => playFx("cryoShatter"),
      onExplosion: (kind) => { void impactHaptic(); playExplosion(kind); },
      onBombArmed: (armed) => playFx("bombArm", { rate: armed ? 1 : 0.85 }),
      onCongestion: (tier, tiers) => this.setCongestion(tier, tiers),
      onStatus: (st) => this.onGameStatus(st),
    }, drillSeed(topic.id));
    this.setState("playing");
    this.armDragHint();
  }

  /**
   * Fly one Flight School lesson (game/school.ts).
   *
   * startDrill's sibling, and subtractive from it in exactly one place and
   * additive in one other. Like a drill it records no run, no tier tick, no
   * salvage, no leaderboard entry and no telemetry — a lesson ships authored
   * geometry a real bay never deals, so counting it would poison the numbers it
   * was built beside. Unlike a drill it DOES write one thing: the licence
   * (meta.ts's recordLesson), which is the whole point of the ladder.
   *
   * The deck rides inside the HUD while the bay runs. Card 0 names the first
   * action; performing it animates card 1 into place.
   */
  private startLesson(index: number): void {
    const lesson = lessonAt(index);
    if (!lesson) return;
    this.game?.destroy();
    this.congestion = 0;
    this.run = null;
    this.contract = null;
    this.contractMusic = null;
    this.nextContract = null;
    this.submitted = false;
    this.drill = null;
    // The old coach is not a thing that can be running here. A lesson IS the
    // tutorial now, and two card decks over one bay would be two lessons on one
    // screen — the argument startDrill already makes for having no coach.
    this.tutorialStep = null;
    this.graduation = false;
    this.lesson = lesson;
    this.lessonIndex = index;
    this.lessonTotal = schoolLength(this.meta);
    // A deck with no cards would clamp to index -1 and dereference undefined in
    // lessonCardHTML. sim/systems.ts pins every lesson to at least one card, so
    // this is a guard rather than a live path — and a guard that costs nothing.
    this.lessonCard = lesson.cards.length > 0 ? 0 : null;
    // FIXED SEED (school.ts's lessonSeed), so a retry is the same bay. Eight of
    // the nine are fully authored and would not notice; "Lost Cargo" deals a
    // real 7-bag and this is what makes its deal the same one every attempt.
    // THE PLAYER'S RIG, on every lesson that has an economy for it to move
    // (school.ts's levelForLesson). Through safeLoadout, exactly as the exam
    // and every Deep Run bay do, so a stowed system or an over-budget loadout
    // is masked here the same way it is masked there — a lesson must never be
    // the one bay that flies a rig the tower would refuse.
    this.game = new Game(levelForLesson(lesson, safeLoadout(this.meta)), {
      onShoot: (info) => {
        telemetry.shot(info); void tapHaptic(); playFx("shoot");
        this.dismissDragHint();
        // Lesson cards are prompts, not a pre-flight slide deck. Completing
        // the action on the first card brings the next idea in immediately.
        if (this.lessonCard === 0) this.lessonAdvance(true);
      },
      onLineClear: (n, g) => {
        void successHaptic(); playLineClear(n); this.excellenceCue(g); this.flashGoal();
        this.lessonSuccess();
      },
      onPieceLost: () => { void impactHaptic(); playFx("pieceLost"); },
      onBondBreak: () => { void impactHaptic(); playBondBreak(); },
      onThawLance: () => { void tapHaptic(); playFx("thawLance"); },
      onSettleStart: () => { void successHaptic(); playFx("settleStart"); this.showSettleNote(true); },
      onImpact: (strength) => playImpact(strength),
      onCompactorHit: () => playFx("compactorImpact", { gain: 0.5 }),
      onCryoShatter: () => playFx("cryoShatter"),
      onExplosion: (kind) => { void impactHaptic(); playExplosion(kind); },
      onBombArmed: (armed) => playFx("bombArm", { rate: armed ? 1 : 0.85 }),
      onCongestion: (tier, tiers) => this.setCongestion(tier, tiers),
      onStatus: (st) => this.onGameStatus(st),
    }, lessonSeed(index));
    if (lesson.id === "close-the-row") {
      // Aim the opening tableau at the centre of the authored trench. These
      // are the same live dots the player's eventual shot will follow.
      //
      // AND AT THE BAY'S OWN LOFT, which this used to overwrite with 0. Zero is
      // the RETIRED default — cannon.ts's AIM_LOFT_DEFAULT is 1, and the note
      // on it records why in the owner's own words: the flat drive "ploughs
      // through the compactor bar", reported twice on a play pass, and the arc
      // that comes down onto the spot is the ordinary shot while the flat one
      // is the special case. Nothing here put the dial back, so the whole of
      // lesson 1 — the bay whose subject IS aiming — solved every mouse target
      // on the model the game had abandoned, and the tableau it opens with drew
      // a shot the player cannot reproduce anywhere else.
      this.game.aimAt({ x: WALL_INNER - 3.5 * CELL - CELL / 2, y: WORLD.height - CELL / 2 });
    }
    // A lesson is learned on the live machine. The card shares the HUD rather
    // than owning the game state, so the press, trajectory and reload remain
    // visibly responsive while the player follows it. Reload motion remains
    // around the cannon itself, where the next action happens.
    this.game.paused = false;
    this.setState("playing");
    if (lesson.id === "close-the-row") {
      this.armDragHint();
      // Flight School is an explicit request to learn, so demonstrate even if
      // the general once-ever hint was dismissed in an earlier run.
      this.overlay.querySelector("#drag-hint")?.classList.remove("drag-hint--hidden");
    }
  }

  /**
   * Fly the GRADUATION FLIGHT — the ground floor's tenth and last step.
   *
   * startLesson's sibling and its opposite in every way that matters. A lesson
   * is an authored board with the economy stripped, a card riding the HUD and a
   * reveal stage hiding most of the readout; this is Tier 1 bay 1 exactly as a
   * Deep Run deals it — the full readout, the real target, the launch price,
   * the shift clock, the spill fine and a plain seeded 7-bag — because the
   * owner's call is that it should be "just the regular game equivalent of tier
   * 1 bay 1". The rig the school's sixth step bought is aboard, applied by the
   * run's own pipeline (run.ts's levelForGraduation), so what the player flies
   * is the bay their first Deep Run will open on, with the ship they own.
   *
   * WHAT IT IS NOT is a run. `this.run` stays null, so the refit stop, the
   * draft, the carry, the leaderboard submit, the `runs` counter and the seal
   * are all unreachable from here — not suppressed, unreachable. The one thing
   * it writes is the licence, on the win, exactly as a lesson does.
   *
   * The HUD needs no reveal stage: syncRevealStage deletes the attribute
   * whenever no LESSON is on screen, which is what "the whole readout" means
   * everywhere else in the app, so the full panel arrives here for free.
   */
  private startGraduation(): void {
    this.game?.destroy();
    this.congestion = 0;
    this.run = null;
    this.contract = null;
    this.contractMusic = null;
    this.nextContract = null;
    this.submitted = false;
    this.drill = null;
    this.lesson = null;
    this.lessonCard = null;
    this.tutorialStep = null;
    this.graduation = true;
    this.lessonIndex = GRADUATION_FLIGHT;
    this.lessonTotal = schoolLength(this.meta);
    this.timeBeat = -1;
    this.lastLaunchesSeen = -1;
    this.strokeCueHalf = -1;
    const cfg = levelForGraduation(safeLoadout(this.meta));
    // FIXED SEED (school.ts's graduationSeed), the ladder's own idiom: this is
    // the one flight whose deal a reroll could genuinely make easier, and an
    // exam you can reroll until it is easy is not an exam.
    this.game = new Game(cfg, {
      onShoot: (info) => {
        telemetry.shot(info); void tapHaptic(); playFx("shoot");
        this.dismissDragHint();
      },
      onLineClear: (n, g) => {
        void successHaptic(); playLineClear(n); this.excellenceCue(g); this.flashGoal();
      },
      onPieceLost: () => { void impactHaptic(); playFx("pieceLost"); },
      onBondBreak: () => { void impactHaptic(); playBondBreak(); },
      onThawLance: () => { void tapHaptic(); playFx("thawLance"); },
      onSettleStart: () => { void successHaptic(); playFx("settleStart"); this.showSettleNote(true); },
      onImpact: (strength) => playImpact(strength),
      onCompactorHit: () => playFx("compactorImpact", { gain: 0.5 }),
      onCryoShatter: () => playFx("cryoShatter"),
      onExplosion: (kind) => { void impactHaptic(); playExplosion(kind); },
      // The rig is aboard on this bay and on no other teaching bay, so these
      // two are wired here and nowhere else in the school: a lesson flies
      // makeBaseLevel(0) with no applyUpgrades over it, so there is no hood and
      // no liner in one and a handler there could only ever be a line that
      // never fires.
      onIncinerate: (relief) => { void successHaptic(); playIncinerate(relief); },
      onCushionAbsorb: () => playCushionAbsorb(),
      onBombArmed: (armed) => playFx("bombArm", { rate: armed ? 1 : 0.85 }),
      onCongestion: (tier, tiers) => this.setCongestion(tier, tiers),
      onStatus: (st) => this.onGameStatus(st),
    }, graduationSeed());
    this.game.paused = false;
    this.setState("playing");
    this.armDragHint();
  }

  /** Leave the ground floor for the tower — the one way out of every bay on
   *  it, whichever card the player pressed it from.
   *
   *  Back with the car parked on the floor the ladder has just opened, where
   *  one exists. A player who finishes school and is returned to a menu still
   *  pointing at the lobby has to work out for themselves that anything
   *  changed — and after the graduation flight something enormous did. */
  private leaveSchool(): void {
    this.lesson = null;
    this.lessonCard = null;
    this.graduation = false;
    if (licenceDone(this.meta)) {
      this.pickedTier = 1;
      // Stamped, or towerState's staleness clamp drops the pick on the way
      // back in (`pickedAtMark === meta.mark` is what makes a pick fresh).
      this.pickedAtMark = this.meta.mark;
    }
    // Back to the hub, where the tower shows the ladder that just opened and the
    // unlock ceremony rides — not the front door, which has no tower. Through
    // toHub rather than setState so the arrival is the same arrival as every
    // other, and the pick stamped above survives it: toHub clears the
    // run/lesson transients, which this method has already cleared, and touches
    // neither pickedTier nor pickedAtMark.
    //
    // A BAY LEFT HALF-WAY IS STILL A LADDER PART-WAY CLIMBED. This is the door
    // every card on the ground floor shares — the lesson result's quiet exit,
    // the exam failure's "Back to the tower" — which made it the widest of the
    // force-graduation paths the hub used to take: walking out of lesson 5
    // granted the licence for lesson 5 and every rung above it, and walking out
    // of the exam granted the one the player had just failed to earn. The hub no
    // longer reads an exit as a decision about the school (meta.ts's
    // arriveAtHub), so what the player finds there is the ladder where they left
    // it, with the lobby back on the tower and its Play pointed at the owed rung.
    this.toHub();
  }

  /** The next FLIGHT the ground floor owes (meta.ts's nextFlightAfter). The
   *  rule lives there rather than here so sim/systems.ts can pin it: it is two
   *  callers asking one question from different places, which is exactly the
   *  shape that drifts. */
  private nextFlightIndex(after: number | null = null): number | null {
    return nextFlightAfter(this.meta, after);
  }

  /** Advance the lesson's live tip, or dismiss it. Player activation and a
   *  completed first action share this one transition. */
  private lessonAdvance(react = false): void {
    const lesson = this.lesson;
    if (!lesson || this.lessonCard === null) return;
    const next = this.lessonCard + 1;
    if (next >= lesson.cards.length) {
      this.lessonCard = null;
      this.overlay.querySelector("#coach")?.remove();
      this.syncRevealStage();
      this.armDragHint();
      return;
    }
    this.lessonCard = next;
    this.mountCoach(S.lessonCardHTML(
      lesson, schoolStepOfFlight(this.lessonIndex), next, this.lessonTotal, this.profile,
    ));
    if (react) this.overlay.querySelector("#coach")?.classList.add("coach--advance");
    this.syncRevealStage();
  }

  /** Let the card acknowledge a correct result without covering the result UI. */
  private lessonSuccess(): void {
    const coach = this.overlay.querySelector<HTMLElement>("#coach");
    if (!coach) return;
    coach.classList.remove("coach--success");
    // Force only the animation restart, not a HUD rebuild whose live ids are
    // being patched by syncHud.
    void coach.offsetWidth;
    coach.classList.add("coach--success");
  }

  /**
   * Publish how much of the readout this bay shows, as `data-reveal` on the
   * HUD — which is what app.css hides the blocks against.
   *
   * THREE ATTRIBUTES, THREE QUESTIONS, and the split is load-bearing.
   * `data-coach` carries the old four-card deck's STEP and now drives only the
   * two rules that name a specific one; `data-carded` says a teaching card is
   * sharing the panel's column, which is what every LAYOUT rule was really
   * asking (syncCarded); and this carries the lesson's STAGE, which is what the
   * readout's hide-list keys on. Folding any two together means a lesson's
   * reveal, its card position and its panel layout have to be one number, and
   * they are not: a lesson has one stage and a deck of two or three cards, and
   * its card comes and goes inside the bay while the stage never moves.
   *
   * An ATTRIBUTE rather than a re-render, for the reason syncCoachReveal
   * states: the plant's readouts are patched per-frame by syncHud against live
   * element ids, so rebuilding the HUD per stage would fight that.
   *
   * Absent = the whole readout, which is what every bay outside Flight School
   * gets and what a finished lesson's own bay gets the moment it ends.
   */
  private syncRevealStage(): void {
    const hud = this.overlay.querySelector<HTMLElement>("#hud");
    if (!hud) return;
    if (!this.lesson || this.lesson.reveal >= REVEAL.all) delete hud.dataset.reveal;
    else hud.dataset.reveal = String(this.lesson.reveal);
    // ...and whether a card is currently sharing the panel's column, which is
    // what the layout rules key on (syncCarded). A lesson's card is mounted and
    // dismissed inside the bay, so this moves without the stage moving.
    this.syncCarded(hud);
    // ...and the rail control this lesson wants pointed at (Lesson.spotlight).
    // Published on the same node and in the same place, because both are "what
    // this lesson is showing the player" and a second sync would be a second
    // thing to remember to call.
    if (!this.lesson?.spotlight) delete hud.dataset.hilite;
    else hud.dataset.hilite = this.lesson.spotlight;
  }

  /**
   * Begin a Contract. Deliberately a separate path from startGame(): a Contract
   * has no RunState at all — no carried funds, no drafted mods, no refit stops,
   * nothing to advance — so routing it through the run machinery would mean
   * guarding every one of those with "unless it's a contract". Clearing
   * this.run is what keeps the two modes from bleeding into each other.
   */
  private startContract(c: Contract, fromSandbox = false): void {
    if (!fromSandbox
      && !canStartContract(c, this.meta.claimedContracts, this.fullGame(), dailySeed())) {
      // Back to wherever this tier's cards live: the board for the roof and
      // the school, the hub for a tier (see the "contracts" action).
      if (isSkydeckBoard(c.tier) || !licenceDone(this.meta)) this.setState("contracts");
      else this.toHub();
      return;
    }
    this.game?.destroy();
    this.congestion = 0;
    this.run = null;
    this.drill = null;
    this.lesson = null;
    this.lessonCard = null;
    this.graduation = false;
    this.contract = c;
    // New daily Contracts default to real play; retries explicitly preserve
    // their source so a Tier S practice puzzle cannot become a paid clear.
    this.sandboxContract = fromSandbox;
    this.contractMusic = contractBed(c);
    this.nextContract = null;
    this.contractBoardComplete = false;
    // No coach in Contract mode — it teaches the Deep Run economy, and half
    // its steps (funds, target) don't exist here.
    this.tutorialStep = null;
    const cfg = levelForContract(c);
    // As in startLevel, and gated the same way: only a Contract launched FROM
    // Tier S takes the belt override. The daily board's Contracts are the real
    // thing and must ship what the generator dealt them.
    if (this.sandboxContract) applySandboxMaterials(cfg, this.sandbox.material);
    this.game = new Game(cfg, {
      onShoot: (info) => {
        telemetry.shot(info); void tapHaptic(); playFx("shoot");
        this.dismissDragHint();
      },
      onLineClear: (n, g) => {
        telemetry.lineClear(n, this.game?.elapsedMs ?? 0, g);
        this.onAchievementClear(n);
        void successHaptic(); playLineClear(n); this.excellenceCue(g); this.flashGoal();
      },
      onPieceLost: () => { void impactHaptic(); playFx("pieceLost"); },
      onBondBreak: () => {
        telemetry.ability("bond", this.game?.elapsedMs ?? 0); void impactHaptic(); playBondBreak();
      },
      // …and the lance, ON THE EVENT rather than at the button. Every input
      // path converges on Game.useThawLance — the rail, the plant chip, the
      // keyboard's C and the pad's LT — so a record wired to onGameAction
      // counted only the two that go through the DOM and quietly under-reported
      // every keyboard and gamepad use. That is the exact contract the event
      // exists for (see game.ts's onBombArmed note), and it is why bond is
      // recorded here and not at its own four call sites.
      //
      // The cue is a TAP, not the Bond Breaker's thump: one cube changed state,
      // and a field-wide impact for it would tell the player something bigger
      // happened than did.
      onThawLance: () => {
        telemetry.ability("thaw", this.game?.elapsedMs ?? 0); void tapHaptic();
        playFx("thawLance");
      },
      onSettleStart: () => { void successHaptic(); playFx("settleStart"); this.showSettleNote(true); },
      onImpact: (strength) => playImpact(strength),
      onCompactorHit: () => playFx("compactorImpact", { gain: 0.5 }),
      onCryoShatter: () => playFx("cryoShatter"),
      onExplosion: (kind) => { void impactHaptic(); playExplosion(kind); },
      onBombArmed: (armed) => playFx("bombArm", { rate: armed ? 1 : 0.85 }),
      onCongestion: (tier, tiers) => this.setCongestion(tier, tiers),
      onStatus: (s) => this.onGameStatus(s),
    }, c.seed);
    telemetry.startRun(0, {} as UpgradeTiers, []);
    telemetry.startBay({
      bay: 1, mark: c.tier, seed: c.seed, mode: "contract",
      target: cfg.objectiveLines,
      timeLimitSec: 0, cooldownMs: cfg.cooldownMs, launchCost: 0,
      scorePerLine: cfg.scorePerLine, tiers: {} as UpgradeTiers,
      compactorSpeed: compactorSpeedFor(cfg),
      compactorOpenCells: cfg.compactorOpenCells,
      compactorMinLineCells: cfg.compactorMinLineCells,
      notches: [c.brief], pieceSize: cfg.pieceSize,
    });
    this.baysPlayed = bumpBaysPlayed();
    this.setState("playing");
    this.armDragHint();
  }

  private saveAchievements(next: MetaState): void {
    const reconciled = reconcileAchievements(next);
    if (reconciled === this.meta) return;
    this.meta = reconciled;
    this.meta = saveMeta(this.meta);
  }

  private onAchievementClear(lines: number): void {
    if (!this.game) return;
    const eligible = (this.run !== null && !this.run.sandbox)
      || (this.contract !== null && !this.sandboxContract && !isSchoolContract(this.contract.id));
    this.saveAchievements(recordClearAchievements(this.meta, lines, this.game.cubes.length, eligible));
  }

  private onGameStatus(s: GameStatus): void {
    const g = this.game;
    if (!g) return;
    // DRILL: not progress, in any sense the rest of this method understands.
    // Routed out ABOVE the Contract branch and above finishRun so that none of
    // their bookkeeping can run — no claimed-contract id, no tier tick, no
    // salvage, no run count, no leaderboard submit, no end-of-bay telemetry.
    // A drill is a bay the player was shown; nothing about the save may
    // remember it happened.
    // FLIGHT SCHOOL: read first, and the one teaching bay that writes to the
    // save. Everything a drill is routed out of applies here too — no run
    // record, no tier tick, no salvage, no leaderboard, no telemetry — and the
    // single exception is the licence itself, which is the ladder's whole
    // point. Recorded on the WIN only: a lesson you lost is a lesson you have
    // not been taught.
    // THE GRADUATION FLIGHT, read above the lesson branch and routed out of
    // every one below it for the same reason both of those are: it is a bay the
    // player was shown, not a run, and nothing about the save may remember it
    // except the licence. It writes that on the win — the tenth rung — and it
    // takes the same free retry a lesson does on a loss.
    if (this.graduation) {
      if (s !== "won" && s !== "lost") return;
      this.showSettleNote(false);
      if (s === "won") {
        void successHaptic();
        const next = recordLesson(this.meta, GRADUATION_FLIGHT);
        // The graduating win, captured BEFORE the write for the reason the
        // lesson flags are: this read is exactly what the write makes false.
        this.lessonIssuedLicence = !licenceDone(this.meta) && licenceDone(next);
        if (next !== this.meta) {
          this.meta = next;
          this.meta = saveMeta(this.meta);
        }
      } else {
        void impactHaptic();
      }
      this.setState(s === "won" ? "exam-clear" : "exam-fail");
      return;
    }
    if (this.lesson) {
      if (s !== "won" && s !== "lost") return;
      this.showSettleNote(false);
      if (s === "won") {
        void successHaptic();
        const wasFinished = this.meta.licence >= LESSON_COUNT;
        const next = recordLesson(this.meta, this.lessonIndex);
        this.lessonFinishedCourse = !wasFinished && next.licence >= LESSON_COUNT;
        if (next !== this.meta) {
          this.meta = next;
          this.meta = saveMeta(this.meta);
        }
        // THE LICENCE RETIRES THE OLD COACH. Nothing else sets seenTutorial for
        // a player who never met it, so a school graduate's first Deep Run bay
        // would otherwise open with the four-card deck over it — the system
        // this ladder replaced, teaching the same four things again on a
        // randomly dealt bay. The flag stays the honest record of "this player
        // has been taught"; what changed is which teacher.
        if (basicsDone(this.meta) && !this.settings.seenTutorial) {
          this.settings.seenTutorial = true;
          saveSettings(this.settings);
        }
      } else {
        void impactHaptic();
      }
      this.setState("lesson-end");
      return;
    }
    if (this.drill) {
      if (s !== "won" && s !== "lost") return;
      this.showSettleNote(false);
      if (s === "won") void successHaptic();
      else void impactHaptic();
      this.setState("drill-end");
      return;
    }
    // CONTRACT: no run to advance, no salvage, no leaderboard. A loss here is
    // free by design — the whole point of the mode is that you can retry it.
    if (this.contract) {
      if (s !== "won" && s !== "lost") return;
      telemetry.endBay({
        result: s, reason: g.lossReason, secs: g.elapsedMs / 1000,
        // This call fires for both Contract kinds, but the HUD only has a
        // "Lost" column (screens.ts's hudHTML) on a "lines" one — see
        // BayRecord.lostPieces for what the field actually counts.
        lines: g.linesTotal, lostPieces: g.lostTotal, endScore: g.score,
      });
      telemetry.endRun(s === "won", 0);
      if (s === "won" && this.sandboxContract) {
        // TIER S: a practice Contract banks nothing, exactly as a Tier S Deep
        // Run does (see finishRun). This branch is not an optimisation of the
        // one below — it is the gate. A sandbox Contract is generated from an
        // arbitrary seed at an arbitrary tier, and recordContractClear checks
        // neither: it asks only whether the id is unclaimed and whether the
        // tier matches, so a Contract rolled at the player's own tier and
        // cleared here would have banked a real milestone's salvage, on a
        // puzzle the daily board never dealt and the player could re-roll
        // until it was easy.
        void successHaptic();
        this.contractAward = null;
        this.contractBoardComplete = false;
        this.nextContract = null;
        this.showSettleNote(false);
        this.setState("contract-end");
        return;
      }
      if (s === "won") {
        void successHaptic();
        // Log ONCE per Contract, ever — meta.claimedContracts is both the
        // once-ever gate and what ticks the board. A first clear at the
        // current tier advances tier progress, and may complete the tier —
        // which is the only event that pays salvage now (see meta.ts's
        // recordContractClear/advanceTier).
        const result = recordContractClear(this.meta, this.contract);
        if (result.firstClear) {
          this.meta = result.meta;
          this.meta = saveMeta(this.meta);
        }
        const board = availableContracts(
          this.contract.tier, this.meta.claimedContracts, this.fullGame(), dailySeed(),
        );
        const remaining = board.filter((c) => !this.meta.claimedContracts.includes(c.id)
          && canStartContract(c, this.meta.claimedContracts, this.fullGame(), dailySeed()));
        this.contractBoardComplete = remaining.length === 0;
        this.nextContract = remaining.find((c) => c.id !== this.contract?.id) ?? null;
        this.contractAward = result;
      } else {
        void impactHaptic();
        this.contractAward = null;
      }
      this.showSettleNote(false);
      this.setState("contract-end");
      return;
    }
    if (!this.run) return;
    this.saveAchievements(recordBayAchievements(this.meta, this.run, s === "won", g.fullChain));
    if (s === "won" || s === "lost") {
      telemetry.endBay({
        result: s,
        reason: g.lossReason,
        secs: g.elapsedMs / 1000,
        lines: g.linesTotal,
        lostPieces: g.lostTotal,
        endScore: g.score,
      });
    }
    if (s === "won") {
      void successHaptic();
      this.showSettleNote(false);
      if (this.run.levelIndex < RUN_LEVELS - 1) {
        // Mid-run clear: CELEBRATE first, then draft. The Game is deliberately
        // NOT destroyed here — status "won" makes update() a no-op, so the rAF
        // loop keeps re-rendering the settled field (and its bayclear sweep FX)
        // behind the banner until startLevel() tears it down.
        // The offer is a function of the run seed, the bay and the Mark — NOT of
        // what the player owns. A hazard draft asks what you are prepared for,
        // so the table has to be the same whatever you brought to it.
        //
        // The ratchets are the one exception and a narrow one: they are read
        // only on a materials-only bay, and only to name the axis the run has
        // already committed to when there is a single material to pair with it
        // (hazards.ts's hardestActive). That is still not "what you own" — it
        // is what you have already chosen to suffer, which is exactly what the
        // rule above is protecting.
        //
        // Unless this is the LAST draft, which deals the Final Inspection
        // instead (finals.ts): two clauses on the final bay, one of which the
        // player accepts. A ratchet taken here would be a permanent commitment
        // one bay before permanence expires, which is the whole reason the last
        // draft deals something else.
        if (finalDraftFor(this.run)) {
          this.pendingFinals = finalsForTier(this.run.mark);
          this.pendingOffers = [];
        } else {
          this.pendingFinals = [];
          this.pendingOffers = hazardOffers(
            this.run.seed, this.run.levelIndex, this.run.mark, undefined, this.run.ratchets,
          );
        }
        this.pendingPicks = [];
        this.pendingFinal = null;
        this.setState("bayclear");
        this.bayClearTimer = window.setTimeout(() => this.afterBayClear(), S.BAY_CLEAR_MS);
      } else {
        // Bay 10 cleared: the run is complete.
        this.finishRun(true);
      }
    } else if (s === "lost") {
      void impactHaptic();
      this.showSettleNote(false);
      // Arm the dial collapse's beat of clear screen. Set for EVERY Deep Run
      // loss rather than only the two economic ones, because whether a dial
      // actually collapses is a question about the panel that was rendered
      // (a bay with no clock has no clock to crush), and mountEndScrim settles
      // it by looking at the markup instead of re-deriving the rule here.
      // Both routes out of this branch mount a scrim over the HUD — the
      // tutorial's failure card and the run-end modal use the same
      // `.modal-scrim` — so both want the hold.
      this.endScrimHeld = true;
      // A loss WHILE THE COACH IS RUNNING is a teaching moment, not a run end.
      // The tutorial explains what happened and offers the bay back (see
      // screens.ts's coachFailHTML) — deliberately BEFORE finishRun, so none
      // of its bookkeeping happens: no recordRunEnd (a fumbled tutorial must
      // not spend the player's run count or their tier progress), no saveBest,
      // no leaderboard submit on a run that scored nothing. The bay telemetry
      // above is already recorded, which is the half worth keeping.
      if (this.tutorialStep !== null) {
        this.setState("coach-fail");
        return;
      }
      this.finishRun(false);
    }
  }

  /**
   * Put a run-end scrim (the end modal, or the tutorial's failure card) on top
   * of the HUD renderOverlay has just written — immediately, or one beat late
   * so the dial collapse can be seen happening.
   *
   * WHY THE BEAT. `.modal-scrim` is a 72%-opaque wash with a 4px backdrop blur
   * (app.css), which is exactly what it should be for a modal and exactly what
   * a teaching animation cannot survive underneath: the collapse would be a
   * dim smear behind frosted glass, playing correctly and reaching nobody. The
   * scrim waits DIAL_COLLAPSE_HOLD_MS instead, which is most of the crunch,
   * and then fades in over its tail — so the run-end screen still arrives
   * promptly and the crushed red readout is still legible under it, which is
   * what lets the modal's "The clock ran out" point at something.
   *
   * WHY IT IS PATCHED IN rather than re-rendered. The obvious shape — render
   * the HUD now, call renderOverlay() again when the timer fires — rebuilds
   * the HUD too, and a rebuilt element restarts its CSS animation from frame
   * one. The player would watch the number spring back to full size and flare
   * white a second time, half-visible, just as the scrim faded over it. So the
   * HUD is left strictly alone and only the scrim is appended; the collapse
   * plays out its own tail undisturbed underneath.
   *
   * The hold is a ONE-SHOT (endScrimHeld, armed by the loss itself) that also
   * has to see a `.dial-collapse` hook in the markup that was just written.
   * Both conditions, because either alone is wrong: without the latch a resize
   * mid-modal would pull the scrim off the screen and hold it again, and
   * without the DOM check a loss that collapses nothing — a topout, or a
   * "broke" verdict on a panel with no Funds column — would stall the run-end
   * screen for two thirds of a second for no visible reason.
   */
  private mountEndScrim(html: string): void {
    const holding =
      this.endScrimTimer !== null ||
      (this.endScrimHeld && this.overlay.querySelector(".dial-collapse") !== null);
    this.endScrimHeld = false;
    if (!holding) {
      this.overlay.insertAdjacentHTML("beforeend", html);
      return;
    }
    // Already counting down (a re-render arrived mid-hold): the pending timer
    // owns the mount and its markup describes the same dead bay, so let it.
    if (this.endScrimTimer !== null) return;
    this.endScrimTimer = window.setTimeout(() => {
      // Cleared FIRST: everything below reads this as "is the hold still on",
      // and the two pad guards and syncPadFocus in particular would otherwise
      // refuse to touch the screen they are being called to finish.
      this.endScrimTimer = null;
      this.overlay.insertAdjacentHTML("beforeend", html);
      this.overlay.style.pointerEvents = "auto";
      // THE BOARD, REPAINTED. `html` was built one hold ago, out of whatever
      // this.boards held at the time — and finishRun kicks off refreshBoard()
      // immediately before the transition that lands here, so on any network
      // slower than localhost the fetch resolves DURING the hold. It writes
      // the cache and then repaints through renderBoardRows, which finds no
      // #lb-body (this modal is still a string) and returns; nothing would
      // repaint afterwards, so the run-end screen would show the board as it
      // was before the run that just ended. Repainting here rather than
      // re-fetching, and through renderBoardRows rather than a re-render, for
      // the reason that method exists: it patches #lb-body in place, so the
      // modal cannot pop its entrance animation a second time. Idempotent
      // when nothing landed — same cache, same rows — so it needs no guard.
      // The tutorial's failure card has no #lb-body at all and no-ops.
      this.renderBoardRows(loadName() || undefined);
      // The tail of renderOverlay, for the half of the screen that arrives
      // late: the bay underneath has to leave the tab order now that there is
      // a panel over it, a pad player needs focus to land on the modal's
      // primary action, and the fullscreen control inside a pause-style scrim
      // needs its label. The seal goes first for the reason renderOverlay's own
      // tail states — inert blurs what it covers, so a landing placed before it
      // would be thrown away.
      sealBehindScrim(this.overlay);
      this.syncPadFocus();
      this.syncFullscreenControls();
    }, S.DIAL_COLLAPSE_HOLD_MS);
  }

  /** Drop a pending end-scrim hold. Only the timer — never `endScrimHeld`,
   *  which is armed by the loss BEFORE the setState that clears this and would
   *  be thrown away on the way to the very screen it was armed for. */
  private clearEndScrimHold(): void {
    if (this.endScrimTimer === null) return;
    window.clearTimeout(this.endScrimTimer);
    this.endScrimTimer = null;
  }

  /** Toggles the "target met — settling" HUD note (see screens.ts's
   *  .settle-note). Patched in place rather than via a full renderOverlay so it
   *  can't restart the plant panel's entrance animation mid-bay. */
  private showSettleNote(on: boolean): void {
    this.overlay.querySelector("#settle-note")?.classList.toggle("show", on);
  }

  /** End of the bay-clear celebration: bank the bay into the run, then route to
   *  a REFIT stop if this clear earned one (every REFIT_EVERY-th bay — see
   *  run.ts's refitAfterBay), otherwise straight to the modifier draft. Both paths
   *  end at the draft, so the refit is an extra stop rather than a replacement:
   *  ship upgrades and drafted contracts are different decisions and the player
   *  makes both. Idempotent — a tap-through and the timer both land here. */
  private afterBayClear(): void {
    if (this.bayClearTimer !== null) {
      window.clearTimeout(this.bayClearTimer);
      this.bayClearTimer = null;
    }
    if (this.state !== "bayclear") return;
    const g = this.game;
    if (!g || !this.run) return;
    // Bank the cleared bay NOW (not at draft-dismiss time) so the refit screen
    // can spend the scrap this bay just earned. advanceRun also steps
    // levelIndex, so everything downstream — the draft's "next bay" name, the
    // refit's bay counter — reads the same post-clear run state.
    this.run = advanceRun(
      this.run,
      g.score,
      g.target,
      g.linesTotal,
      // The bay's payout, banked WHATEVER THE MODE. This line used to zero the
      // Skydeck's scrap outright, because the roof had no yard to spend it in;
      // the yard is back (run.ts's refitAfterBay carries the history) and the
      // roof's tighter rate is now a property of the BAY instead — level.ts's
      // applySkydeckEconomy halves g.level.scrapPerLine/scrapPerBay before the
      // bay is ever played. Which is the right seam for it: the run banks what
      // the bay paid, and only one place decides what a bay pays.
      g.scrapEarned + g.level.scrapPerBay,
      [],
      // What the bay ENDED with: Bond Breakers are the run's consumable, so
      // whatever this bay did not spend is what the next one opens with.
      g.bondCharges,
      g.salvagedFunds,
      g.volatileLosses,
      // And what the bay left in the LANCE. advanceRun ignores this on the
      // ladder — the rack is resupplied between bays there — and it is the
      // whole of the magazine on the Skydeck, where nothing resupplies.
      g.thawCharges,
      // ...and what the hood took off this bay's loss bills. A STAT, like
      // salvagedFunds and volatileLosses above: the discount was already taken
      // when each cube was billed, so this only ever accumulates a readout.
      g.incineratedFunds,
      // ...and HOW the bay was played (grades.ts). The last of the tail's
      // stats, and the only one that is a judgement rather than a sum of money:
      // the end card is where a run gets told what its rows were actually
      // worth, and a judgement nobody is shown is one that was never made.
      g.gradeTally,
    );
    // refitAfterBay takes the just-CLEARED bay's index, which advanceRun has
    // already stepped past — hence the -1. Still asked of the RUN rather than
    // of the bay number: the predicate is the one place the schedule is stated,
    // and it is the seam a future mode with its own yard hangs on.
    // A fresh yard ticket every stop: an order is tentative by construction, so
    // one that survived a bay would be scrap queued against a rig and a bankroll
    // that have both moved since.
    this.refitOrder = {};
    this.setState(refitAfterBay(this.run, this.run.levelIndex - 1) ? "refit" : "draft");
  }

  /** Common run-end path for both a bay-10 win and any loss: record the run
   *  against tier progress (meta.ts's recordRunEnd — a WON run is one of the
   *  two halves of tier completion, and completion is the only salvage
   *  source), persist meta + best, refresh the board, show the end modal. */
  private finishRun(won: boolean): void {
    const g = this.game;
    if (!g || !this.run) return;
    this.saveAchievements(recordRunAchievements(this.meta, this.run, won));
    const score = this.finalScore(g, won);
    // TIER S: the run is real, the score is real, and NONE of the bookkeeping
    // happens. No recordRunEnd, so no salvage, no run count, no bestBay, no
    // tier tick — a practice run flown at Mark 10 from bay 9 on a rig nobody
    // paid for must not be able to move a single number the ladder reads. The
    // best and the board it lands on are its own (lib/api.ts's BOARD_SANDBOX),
    // which is what lets it keep a score at all.
    //
    // This is the ONE gate that makes the mode safe to ship, so it is the
    // first thing in the function rather than a flag threaded through it.
    if (this.run.sandbox) {
      this.lastTier = null;
      telemetry.endRun(won, 0);
      saveBest(score, BOARD_SANDBOX);
      void this.refreshBoard(BOARD_SANDBOX);
      this.setState(won ? "won" : "lost");
      return;
    }
    // THE SKYDECK: a real run, a real score, and NO LADDER BOOKKEEPING — the
    // same gate Tier S gets above, for a different reason and with a different
    // exception.
    //
    // The reason. recordRunEnd ticks the tier whose Deep Run half is not yet
    // done, and the tier it asks about is markUnlocked(meta), which SATURATES
    // at MARK_COUNT (meta.ts). The Skydeck opens only once the whole ladder is
    // beaten, so every player who can reach it is already parked on that
    // saturated tier — which means an unguarded Skydeck win would set
    // tierRunDone, bank a salvage milestone and print Tier 10 completion copy,
    // EVERY DAY, forever. A daily that pays the ladder's once-per-tier reward
    // on repeat is a salvage faucet, and it would also quietly claim the
    // Mark-10 seal (recordRunEnd's `sealed` is deliberately NOT gated on the
    // Mark being current) for a run flown under rules Mark 10 does not have.
    //
    // The SCORE is filed apart too, now, exactly as Tier S's is. This run used
    // to go to the Mark-10 board on the argument that it flies Mark 10's bays
    // on a Mark-10 loadout, so a harder run could only under-rank itself — safe
    // in direction, but it made the Tier 10 board a mix of two different runs
    // and gave the day's run no board of its own to be a day on. The roof now
    // has one, keyed by (BOARD_SKYDECK, the day it was dealt) — see runBoard
    // and lib/api.ts. Scores pooled onto Tier 10 before this build stay where
    // they are: nothing on the row distinguishes them, so filtering them would
    // be a guess applied to other people's scores.
    //
    // lastTier stays null so the end modal prints no tier line at all — the
    // completion copy is the visible half of the bug above, and the modal
    // already renders nothing when there is no result to render.
    if (!tracksLadder(this.run)) {
      this.lastTier = null;
      telemetry.endRun(won, 0);
      saveBest(score);
      void this.refreshBoard();
      this.setState(won ? "won" : "lost");
      return;
    }
    const result = recordRunEnd(
      this.meta, this.run.mark, won, this.run.levelIndex + 1, this.run.restarts,
      // A run can end twice now: the game-over card's Retry Bay hands this same
      // RunState back (retryBay), so a run that dies at bay 7 and wins at bay
      // 10 files here as a loss and again as a win. The flag is what keeps the
      // lifetime counter a count of RUNS rather than of endings — see
      // meta.ts's recordRunEnd, which explains why every other consequence
      // needs no such guard.
      this.run.filed,
    );
    // Stamped BEFORE the modal so the retry that reads it cannot race the
    // write, and on the run rather than on `this` so advanceRun carries it
    // through every bay the resumed run goes on to clear.
    this.run = { ...this.run, filed: true };
    this.lastTier = result;
    this.meta = result.meta;
    telemetry.endRun(won, result.salvage);
    this.meta = saveMeta(this.meta);
    saveBest(score);
    void this.refreshBoard();
    this.setState(won ? "won" : "lost");
  }

  /** The refit stop's markup. Built here rather than inline in renderOverlay
   *  because refreshRefit renders it a second time, into a detached container,
   *  to lift the live regions out — two call sites, one set of options. Same
   *  idiom as draftHTML. */
  private refitHTML(): string {
    const run = this.run!;
    // The order as the yard would actually install it. buyUpgrades is the same
    // call Undock makes, so the projection is drawn against the run the player
    // will really be flying rather than against a second model of the purchase
    // — including the Bond Emitter's magazine delta, which lives in the commit
    // and not in the tier table. A refused order (impossible from the staging
    // rules, possible from a hand-edited attribute) projects as no change,
    // which is exactly what it would buy.
    const installed = buyUpgrades(run, this.refitOrder, MAX_TIER) ?? run;
    return S.refitScreen({
      // levelIndex has already been stepped past the cleared bay by
      // afterBayClear, so it IS the just-cleared bay's 1-based number, and
      // makeBaseLevel(levelIndex) is the bay about to be played.
      bayNum: run.levelIndex,
      nextBayName: makeBaseLevel(run.levelIndex, run.mark).name,
      scrap: run.scrap,
      tiers: run.tiers,
      mark: run.mark,
      order: this.refitOrder,
      // Both sides come from levelForRun — the real pipeline the bay is built
      // from. The notch this bay's draft will add is deliberately not modelled:
      // it has not been offered yet, and folding a guess into both sides would
      // price the order against a bay nobody has chosen.
      //
      // NO BANKED RATCHETS, unlike the draft. Passing them pins every axis the
      // run carries as ACTIVE, which promotes it to "core" and puts it beyond
      // the compact grid's reach — and on a landscape phone four unmoved
      // pressure tiles were a whole row, pushing the rows the ORDER moved off
      // the bottom of the panel. On the draft that pin is right, because there
      // the decision IS the pressure (preview.ts's `active`, Codex #1); here
      // the decision is the ship, and a projection that crowds out its own
      // answer with context has failed at the job it exists for. Left as
      // ordinary context rows they still show wherever there is height for
      // them and drop only at compact density, which is the existing rule
      // doing exactly what it was written for. (The belt tile is the one
      // exemption a landscape phone makes, and app.css states why: its
      // breakdown is the only account of the cargo this screen has.)
      //
      // The run's notches still travel, as the `tally` the belt breakdown
      // quotes beside each material's share (preview.ts) — that argument is
      // about PROMOTING rows, and quoting a count promotes nothing.
      preview: previewRows(levelForRun(run), levelForRun(installed), {}, run.ratchets),
    });
  }

  /** Refit stop: STAGE one tier of a system into the order. Nothing is bought
   *  here — the tiers live in `refitOrder` until "refit-done" commits the lot,
   *  which is what lets the yard redraw the next bay's projected numbers under
   *  a whole build before a point of scrap is spent.
   *
   *  The staging rules themselves live in upgrades.ts's stageTier, next to the
   *  ladder they price against and where the sim can reach them. A rejected
   *  stage (not installed, maxed, or more than the order can still afford) is a
   *  silent no-op — the button was already disabled, so this is the gate rather
   *  than the feedback. */
  private onStageUpgrade(id: string): void {
    if (this.state !== "refit" || !this.run) return;
    // Only tracks this stop actually SHOWS (upgrades.ts's refitShelf: this
    // Mark's tracks, narrowed to the ones aboard) — the screen never renders
    // the others, so this is belt-and-braces against a stale or hand-edited
    // data-upgrade. Asking refitTracks alone would have let a tier-0 track
    // through this guard and left stageTier as the only thing refusing it.
    if (!refitShelf(this.run.tiers, this.run.mark).some((u) => u.id === id)) return;
    const next = stageTier(this.run.tiers, this.refitOrder, id as UpgradeId, this.run.scrap);
    if (!next) return;
    this.refitOrder = next;
    void successHaptic();
    this.refreshRefit();
  }

  /** Refit stop: take a track's staged tiers back off the order — the second
   *  half of the card's one cycling button (upgrades.ts's clearTrack, which is
   *  where the all-not-one rule and its reasoning live). */
  private onUnstageUpgrade(id: string): void {
    if (this.state !== "refit" || !this.run) return;
    const next = clearTrack(this.refitOrder, id as UpgradeId);
    if (next === this.refitOrder) return;
    this.refitOrder = next;
    this.refreshRefit();
  }

  /** "refit-done": INSTALL the whole order, then undock into the draft.
   *
   *  The one commit of the stop (run.ts's buyUpgrades), and all-or-nothing: an
   *  order the run cannot actually pay for leaves the scrap banked rather than
   *  part-installing a build the player never saw projected. An empty order is
   *  the ordinary case — plenty of stops are worth walking past — so it undocks
   *  without touching the run at all. */
  private onRefitDone(): void {
    if (this.state !== "refit" || !this.run) return;
    const before = this.run;
    if (orderSize(before.tiers, this.refitOrder) > 0) {
      const next = buyUpgrades(before, this.refitOrder, MAX_TIER);
      if (next) {
        // One event per rung, each carrying the balance BEFORE that rung.
        // telemetry.ts stores the field as `scrapBefore`, and a yard that buys
        // six rungs at once must not report the post-batch balance for all six
        // — that is what makes refit affordability readable after the fact ("at
        // what balance did they stop buying?"), and a flat final figure answers
        // it wrong for every event including a single-rung order.
        //
        // The sequence is upgrades.ts's orderRungs, which is the same walk
        // buyUpgrades installs by, so the reconstruction cannot drift from the
        // purchase: subtracting each rung's price in turn lands exactly on
        // next.scrap.
        let scrap = before.scrap;
        for (const rung of orderRungs(before.tiers, this.refitOrder)) {
          telemetry.refit(before.levelIndex + 1, scrap, rung.id);
          scrap -= rung.cost;
        }
        this.run = next;
        void successHaptic();
        playFx("transactionConfirm");
      }
    } else {
      // Undocking with nothing staged. No money moved, so no till — but the
      // press still has to be answered, and actionFeedback has stepped aside
      // for this action. It is the ordinary commit blip it would have got.
      playUiConfirm();
    }
    this.refitOrder = {};
    this.setState("draft");
  }

  /** Re-render the refit stop's live regions IN PLACE after a stage, rather
   *  than calling renderOverlay(). A full re-render recreates the
   *  `.panel.modal.pop` node, replaying its entrance animation on every tap —
   *  so a player assembling a three-tier order watches the whole modal fly in
   *  three times. Same reasoning (and same idiom) as refreshDraft and
   *  renderBoardRows patching their own live regions. */
  private refreshRefit(): void {
    if (!this.run || this.state !== "refit") return;
    // The innerHTML patch destroys the node keyboard focus is sitting on —
    // here that is the button the player just tapped, so a keyboard or D-pad
    // flow lost its place on every staged tier (D4, and the same fix
    // refreshDraft carries).
    const active = document.activeElement as HTMLElement | null;
    const btn = active?.closest("[data-upgrade]") as HTMLElement | null;
    const focusSel = btn
      ? `[data-action="${btn.getAttribute("data-action")}"][data-upgrade="${btn.getAttribute("data-upgrade")}"]`
      : active?.closest('[data-action="refit-done"]')
        ? '[data-action="refit-done"]'
        : null;
    // Render the screen to a detached container and lift the live regions out
    // — keeps one source of truth for the markup (screens.ts's refitScreen)
    // instead of a second copy that could drift.
    const tmp = document.createElement("div");
    tmp.innerHTML = this.refitHTML();
    for (const id of ["#refit-grid", "#refit-order", "#refit-preview", "#refit-foot"]) {
      const live = this.overlay.querySelector(id);
      const fresh = tmp.querySelector(id);
      // innerHTML, not textContent: every one of these regions carries drawn
      // glyphs (screens.ts's scrapHTML, the tier icons), and copying their text
      // alone would leave bare figures behind.
      if (live && fresh) live.innerHTML = fresh.innerHTML;
    }
    // The staged button can vanish (a track that just hit MAX loses it), so
    // fall back to the card's undo before giving up on focus entirely.
    const back = focusSel
      ? this.overlay.querySelector<HTMLElement>(focusSel)
        ?? (btn ? this.overlay.querySelector<HTMLElement>(`[data-upgrade="${btn.getAttribute("data-upgrade")}"]`) : null)
      : null;
    back?.focus();
  }

  /** Workshop: buy a permanent unlock with salvage. */
  private onBuyUnlock(id: string): void {
    const def = unlockById(id);
    if (!def) return;
    if (this.meta.unlocks.includes(id)) return;
    // Marks BEATEN, not the Mark attemptable — a capstone gated on Mark 3 must
    // need three clears, not two clears and permission to try the third. This
    // is the purchase path, so it is where the gate has to actually hold: the
    // Workshop's disabled button is presentation, this is enforcement.
    if (!unlockAvailable(def, this.meta.unlocks, this.meta.mark)) return;
    if (this.meta.salvage < def.cost) {
      this.refuseShort(def.name, def.cost);
      return;
    }
    this.meta = {
      ...this.meta,
      salvage: this.meta.salvage - def.cost,
      unlocks: [...this.meta.unlocks, id],
    };
    this.meta = saveMeta(this.meta);
    void successHaptic();
    playFx("transactionConfirm");
    // The shelf the player just bought from is the shelf they are still
    // shopping in — see renderKeepingScroll, which is what the four purchase
    // handlers on this screen use instead of a bare renderOverlay.
    this.renderKeepingScroll();
  }

  /** Workshop: read a different system.
   *
   *  THE ONE ACTION THAT SPENDS NOTHING, which is what the plates were missing.
   *  A plate used to be `data-action="mount"` — the only control a system had,
   *  and it toggled the rack — so browsing the loadout meant changing it. Now a
   *  press selects, mounting is a button in the detail, and the two decisions
   *  are two controls.
   *
   *  Unknown ids are IGNORED rather than stored, and that is ASKED rather than
   *  assumed (found in review — this comment claimed the check and the code
   *  only tested for a non-empty string). A stale attribute must not be able to
   *  park the field on something the panel does not draw: the screen resolves
   *  such an id back to its default, so the ring would be on one plate while
   *  `workshopSelected` named another, which is exactly the drift the shared
   *  resolver exists to prevent, re-introduced one layer up. screens.ts owns
   *  the answer (workshopHasPlate) so the question cannot be asked two ways.
   *
   *  No save, no sound, no haptic — nothing here is a transaction. */
  private onSelectSystem(id: string): void {
    if (!id || id === this.workshopSelected) return;
    if (!S.workshopHasPlate(this.meta, id)) return;
    this.workshopSelected = id;
    this.renderKeepingScroll();
  }

  /** Workshop: install a ship system with salvage.
   *
   *  Every refusal — gated Mark, already installed, unaffordable, over the
   *  Mark's build budget — lives in meta.ts's buyInstall, so a click the shop
   *  should not have offered is a no-op here rather than a second copy of the
   *  rules that could disagree with the first. */
  private onBuyInstall(id: string): void {
    const track = id as UpgradeId;
    // A FIRST INSTALL, not an uprate — asked BEFORE the purchase, because
    // afterwards the track is owned either way and the two are indistinguishable.
    const firstInstall = (this.meta.loadout[track] ?? 0) === 0;
    // SHORT, and the button is pressable on purpose (screens.ts's shortAttrs):
    // the answer to the press is the card, not silence. Asked with the same
    // price the button printed, so the card can never name a different one.
    const inst = installById(track);
    if (inst && this.meta.salvage < uprateCost(inst)) {
      this.refuseShort(upgradeById(track)?.name ?? track, uprateCost(inst));
      return;
    }
    const next = buyInstall(this.meta, track);
    if (!next) return;
    this.meta = next;
    this.meta = saveMeta(this.meta);
    void successHaptic();
    playFx("transactionConfirm");
    // THE SYSTEM EXPLAINS ITSELF, once, at the moment it becomes the player's.
    // Its practice bay already existed (drills.ts's `sys-<id>`); nothing had
    // ever offered one. Gated on the first install and on never having asked
    // before, so the shop teaches rather than nags.
    //
    // NOT MID-SCHOOL. The Reactor is the ladder's own purchase, and the rung
    // after it is a lesson that already flies with the system aboard
    // (school.ts's levelForLesson applies the loadout), so a practice bay here
    // would be a bay outside the ladder trying a thing the next rung shows —
    // "from the perspective of the user there is nothing to try" (owner,
    // playing staging): the reactor changes what a line pays, not what the
    // player does. It would also break the one journey this screen exists to
    // keep unbroken: the drill is a regular bay with loose pieces and a target,
    // and the lessons would resume two screens later. The offer is not
    // recorded either — a first install is asked about once, and this one has
    // been shown, in the HUD, on every bay from lesson 5 up.
    if (firstInstall && licenceDone(this.meta)
      && !systemDrillOffered(this.meta, track) && DRILLS[`sys-${track}`]) {
      // Recorded on the OFFER rather than on the acceptance: declining is an
      // answer, and asking again would not respect it.
      this.meta = recordSystemDrillOffer(this.meta, track);
      this.meta = saveMeta(this.meta);
      this.drillOffer = track;
      this.setState("sys-drill-offer");
      return;
    }
    this.renderKeepingScroll();
  }

  /**
   * A PRICE THE PLAYER CANNOT PAY, answered. The bankroll's own cue (`broke`
   * is the run's "you are out of money", and this is the shop's), a tap's
   * haptic, and the shortfall card over the shop — see screens.ts's
   * salvageShortModal for what it says and offers. The shop is redrawn under
   * the card rather than left as it was so the pressed price is still the one
   * on screen when the card names it.
   */
  private refuseShort(name: string, cost: number): void {
    playFx("broke", { gain: 0.6 });
    void tapHaptic();
    this.shortfall = { name, cost };
    this.setState("ws-short");
  }

  /**
   * WHAT THE SHORTFALL CARD CAN OFFER — the day's Contracts that would bank
   * something on a tap, and the tier's run while it still pays. The same three
   * readings the hub's earn row makes (todaysContracts, the claimed list, the
   * day's allowance, the tier's quota), so the card and the rail can never
   * disagree about which Contract is worth playing.
   */
  private shortfallOffers(): {
    cards: { slot: number; name: string; pays: number }[];
    runPays: number | null;
  } {
    const p = tierProgressFor(this.meta);
    const quotaOpen = p.contracts < p.needed;
    const allowance = this.contractAllowance();
    const cards = quotaOpen && licenceDone(this.meta)
      ? this.todaysContracts().flatMap((c, slot) =>
        !this.meta.claimedContracts.includes(c.id)
          && (allowance.fullGame || allowance.remaining > 0)
          ? [{ slot, name: c.name, pays: p.milestone }]
          : [])
      : [];
    return { cards, runPays: p.runDone ? null : p.milestone };
  }

  /** Workshop: buy one more rack slot (meta.ts's buySlot). Same three lines as
   *  every other purchase on this screen, and the same silent return on a
   *  refusal — the button is already disabled when the salvage is short, so
   *  reaching here with too little means a stale DOM attribute rather than a
   *  player decision. */
  private onBuySlot(): void {
    const price = slotPrice(slotsFor(this.meta));
    if (price !== null && this.meta.salvage < price) {
      this.refuseShort("A rack slot", price);
      return;
    }
    const next = buySlot(this.meta);
    if (!next) return;
    this.meta = next;
    this.meta = saveMeta(this.meta);
    void successHaptic();
    playFx("transactionConfirm");
    this.renderKeepingScroll();
  }

  /** Workshop: move one owned system between the rack and the shed.
   *
   *  PERSISTED, unlike the refit yard's staged order, and the difference is
   *  which side of the run the decision lives on. The yard stages because it is
   *  spending scrap inside a run and a plan you cannot revise before committing
   *  is "just a run of irreversible taps" (upgrades.ts's REFIT ORDER note).
   *  Mounting spends nothing at all and is revised by tapping again, so there
   *  is no commit to stage toward — the rack simply IS what the next run
   *  undocks with, and it should still be that after the app is closed.
   *
   *  A refusal (unowned id, or a full rack) leaves the save untouched and
   *  re-renders nothing, which is what the player sees when they tap a shed
   *  system with every slot taken: they have to stow something first. */
  private onMount(id: string): void {
    const next = toggleMount(this.meta, id as UpgradeId);
    if (!next) return;
    this.meta = next;
    this.meta = saveMeta(this.meta);
    void tapHaptic();
    // Read off the SAVED state rather than tracked across the toggle: which way
    // the system just went is what the rack now says, and asking the new state
    // is the one form of the question that cannot fall out of step with
    // toggleMount's own rules.
    playRackMove(isMounted(this.meta, id as UpgradeId));
    this.renderKeepingScroll();
  }

  /** Workshop: switch shop halves. Anything other than the two known ids is
   *  ignored rather than defaulted, so a stale attribute cannot silently park
   *  the player on Systems forever. */

  /** "pick-hazard": TOGGLE one axis in the tentative hand. Nothing is banked
   *  here — the picks live in `pendingPicks` until "confirm-hazards" commits
   *  them, which is what lets the modal redraw the next bay's projected numbers
   *  under each candidate before the player spends the notch.
   *
   *  The toggle rules themselves live in hazards.ts's togglePick, next to the
   *  picksForRun quota they depend on and where the sim can reach them.
   *
   *  There is still no skip: confirming is gated on a full hand (see
   *  onConfirmHazards), so the ratchet remains the mandatory price of the bay
   *  just cleared. */
  private onPickHazard(id: string): void {
    if (!this.run || this.state !== "draft") return;
    if (!hazardById(id)) return;
    // Only from the hand actually dealt — a stale or hand-edited data-hazard
    // must not let a player ratchet an axis their Mark has not opened.
    if (!this.pendingOffers.some((h) => h.id === id)) return;
    this.pendingPicks = togglePick(
      this.pendingPicks, id as HazardId, picksForRun(this.run),
      // A forced-material hand caps its partner card at one seat — see
      // togglePick. The draft edits the hand dealt after clearing
      // run.levelIndex, the same index pendingOffers was dealt from.
      isMaterialDraft(this.run.levelIndex),
    );
    this.refreshDraft();
  }

  /** "pick-final": SELECT one Final Inspection clause, or clear it by tapping
   *  the one already selected.
   *
   *  A plain radio group rather than hazards.ts's togglePick, because the hand
   *  is exactly one at every Tier and the two clauses are alternatives rather
   *  than a hand being filled — there is no "double this one" reading of an
   *  inspection to preserve. Nothing is banked until "confirm-hazards", the
   *  same contract the ratchet draft keeps, which is what lets the projection
   *  redraw the final bay under each clause before the player commits. */
  private onPickFinal(id: string): void {
    if (!this.run || this.state !== "draft") return;
    // Only from the hand actually dealt — a hand-edited data-final attribute
    // must not let a player accept another Tier's clause.
    if (!this.pendingFinals.some((f) => f.id === id)) return;
    this.pendingFinal = this.pendingFinal === id ? null : (id as FinalId);
    this.refreshDraft();
  }

  /** The bay-clear ratchet modal's markup. Built here rather than inline in
   *  renderOverlay because refreshDraft renders it a second time, into a
   *  detached container, to lift the live regions out — two call sites, one
   *  set of options. */
  private draftHTML(g: Game): string {
    const run = this.run!;
    if (this.pendingFinals.length) return this.finalHTML(g, run);
    return S.draftScreen({
      // levelIndex has already been stepped past the cleared bay by
      // afterBayClear, so it IS the just-cleared bay's 1-based number, and
      // makeBaseLevel(levelIndex) is the bay about to be played.
      bayNum: run.levelIndex,
      // The sentinel, not the mark, for the same reason as hudOpts: the
      // eyebrow names the floor being flown, and a Skydeck run's floor is the
      // Skydeck (screens.ts's tierText), not the Mark it borrows numbers from.
      tier: run.skydeck ? S.SKYDECK_TIER : run.mark,
      // …and the Mark itself beside it, unsentinelled: the cards quote what a
      // notch costs on THIS run's ladder, and a Skydeck run flies a Mark's
      // numbers however the eyebrow names its floor.
      mark: run.mark,
      funds: g.score,
      // Read the carry the RUN actually recorded rather than recomputing it, so
      // what's displayed can't drift from what the next bay's float is really
      // getting (see advanceRun).
      carry: run.carry,
      // The forced-material hands cap their partner card at one seat
      // (togglePick), and the card's own footer has to say so.
      forced: isMaterialDraft(run.levelIndex),
      offers: this.pendingOffers,
      ratchets: run.ratchets,
      selected: this.pendingPicks,
      picksNeeded: picksForRun(run),
      // Both sides of the projection come from levelForRun, so what the player
      // reads here is the config the bay is actually built from — run.ts stays
      // the single source of a bay's numbers, and a notch's effect is never
      // modelled twice.
      preview: previewRows(
        levelForRun(run),
        levelForRun({ ...run, ratchets: withPicks(run.ratchets, this.pendingPicks) }),
        // The BANKED ratchets, not the tentative hand: an axis with notches
        // already on the run is live pressure on the next bay whatever this
        // draft selects, so its rows stay on the projection flagged ACTIVE.
        run.ratchets,
      ),
      scrap: run.scrap,
      // Bay-CLEARS until the next refit stop, counting the bay about to be
      // played; 1 means "clear this one and you dock". Null late in a run when
      // no stop remains.
      baysToRefit: baysUntilRefitFor(run),
      // What the cards call a press (D7). The draft re-renders on every toggle
      // (refreshDraft), so a pad picked up mid-draft corrects the footers on
      // the player's first pick rather than needing a relabel of its own.
      profile: this.profile,
      // The Skydeck's tally, which takes the scrap cell's slot (screens.ts).
      // Counted off the run's own schedule rather than kept as a second
      // number, so it cannot disagree with what levelForRun is applying.
      standing: run.skydeck
        ? {
            active: standingClauses(run).length,
            total: run.skydeck.clauses.length,
            // +1 because StandingClause.from is a 0-based levelIndex and the
            // cell prints a BAY. The one place this off-by-one is invisible.
            nextBay: nextClauseBay(run),
          }
        : undefined,
    });
  }

  /** The Final Inspection modal's markup — the last draft of a run (finals.ts).
   *
   *  Shares refreshDraft and the confirm action with the ratchet draft rather
   *  than growing a second app state: it is the same moment in the loop (a bay
   *  cleared, a cost accepted, the next bay begun) with a different hand, and a
   *  parallel state would have meant a parallel copy of the focus-restoring
   *  live-region patch below. */
  private finalHTML(g: Game, run: RunState): string {
    return S.finalScreen({
      bayNum: run.levelIndex,
      tier: run.mark,
      funds: g.score,
      carry: run.carry,
      offers: this.pendingFinals,
      selected: this.pendingFinal,
      // Both sides come from levelForRun, so the projection is drawn from the
      // config the final bay is actually built from — the same rule the ratchet
      // draft follows, and the reason a clause's effect is never modelled twice.
      preview: previewRows(
        levelForRun(run),
        levelForRun({ ...run, final: this.pendingFinal }),
        run.ratchets,
      ),
      scrap: run.scrap,
      profile: this.profile,
    });
  }

  /** Re-render the draft's live regions IN PLACE on every toggle — the cards,
   *  the projection, the confirm button and the notch tally — rather than
   *  calling renderOverlay(). A full re-render recreates `.modal-scrim` and
   *  `.panel.modal.pop`, so their fade and entrance animations replay on every
   *  tap: the whole screen flashes, which is exactly the feedback the
   *  projection is trying to give with a 220ms pop on the tiles that MOVED.
   *  Same idiom as refreshRefit and renderBoardRows — render the screen to a
   *  detached container and lift the live regions out, so screens.ts stays the
   *  one source of the markup. */
  private refreshDraft(): void {
    if (!this.run || this.state !== "draft") return;
    const g = this.game;
    if (!g) return;
    // The innerHTML patch destroys the node keyboard focus is sitting on —
    // mid-draft that is the card the player just toggled, so a keyboard (or
    // D-pad) flow lost its place on every single choice. Remember which
    // control held focus and put it back on the fresh copy (D4).
    const active = document.activeElement as HTMLElement | null;
    // Both hands' cards, since the inspection reuses this patch (finalHTML).
    const card = active?.closest("[data-hazard]") ?? active?.closest("[data-final]");
    const attr = card?.hasAttribute("data-hazard") ? "data-hazard" : "data-final";
    const focusSel = card
      ? `[${attr}="${card.getAttribute(attr)}"]`
      : active?.closest('[data-action="confirm-hazards"]')
        ? '[data-action="confirm-hazards"]'
        : null;
    const tmp = document.createElement("div");
    tmp.innerHTML = this.draftHTML(g);
    for (const id of ["#draft-cards", "#draft-preview", "#draft-confirm", "#draft-notches", "#draft-quota"]) {
      const live = this.overlay.querySelector(id);
      const fresh = tmp.querySelector(id);
      if (live && fresh) live.innerHTML = fresh.innerHTML;
    }
    if (focusSel) this.overlay.querySelector<HTMLElement>(focusSel)?.focus();
  }

  /** "confirm-hazards": bank the tentative hand onto the run and fly the next
   *  bay. The bay itself was already banked into the run by afterBayClear (so a
   *  refit stop could spend its scrap), so this ONLY records the choice — it
   *  must not call advanceRun again or the run would skip a bay.
   *
   *  Re-checks the quota rather than trusting the button's disabled state: the
   *  gate is what makes the ratchet mandatory, and a gate that lives only in
   *  the markup is not a gate. */
  private onConfirmHazards(): void {
    if (!this.run || this.state !== "draft") return;
    // The Final Inspection banks a clause instead of notches. Gated on a chosen
    // clause for the same reason the ratchet is gated on a full hand: the pick
    // is the mandatory price of the bay just cleared, and a gate that lives
    // only in the markup is not a gate.
    if (this.pendingFinals.length) {
      if (!this.pendingFinal) return;
      this.run = { ...this.run, final: this.pendingFinal };
      this.pendingFinals = [];
      this.pendingFinal = null;
      this.startLevel();
      return;
    }
    if (this.pendingPicks.length < picksForRun(this.run)) return;
    this.run = { ...this.run, ratchets: withPicks(this.run.ratchets, this.pendingPicks) };
    this.pendingPicks = [];
    this.startLevel();
  }

  private pause(): void {
    if (this.state !== "playing" || !this.game) return;
    this.game.paused = true;
    this.setState("paused");
  }
  private resume(): void {
    if (this.saveQuiesced || this.state !== "paused" || !this.game) return;
    this.game.paused = false;
    this.last = performance.now();
    this.acc = 0;
    // Zeroing the accumulator on a bay that is already running means the next
    // frame is handed alpha 0, which reads as "one step ago" — so the bay would
    // resume by walking everything in flight backwards by the part-step the
    // pause froze it mid-way through. Collapsing the window first makes alpha
    // moot for that one frame. See Game.collapseStepWindow.
    this.game.collapseStepWindow();
    this.setState("playing");
  }

  /** Replay the bay the tutorial just lost — the failure card's "Try this bay
   *  again", and also "Skip tutorial", which drops the coach for good and then
   *  comes straight back through here to hand the same bay back (see onClick's
   *  "coach-skip-run"). Distinct from restartBay only in the state it will
   *  accept: restartBay is the pause-menu path, this one is the failure card's,
   *  and neither should fire from the other's screen.
   *
   *  It goes through resetBay rather than calling startLevel itself so the
   *  retry is COUNTED. A tutorial retry leaves the run untouched exactly as the
   *  pause modal's restart does — same un-advanced levelIndex, same carry, same
   *  scrap, same magazine — so a run that took three of them and then went the
   *  distance is not a run flown "without ever restarting" and must not wear
   *  the seal. Booking it here rather than adding a second increment at the
   *  "coach-skip-run" call site keeps resetBay the one place restarts are
   *  counted, and the one place the Tier S exclusion lives (the coach can arm
   *  on a sandbox bay-1 run — sandbox.ts's sandboxRunFor leaves levelIndex 0
   *  for target bay 1).
   *
   *  The drill and Contract branches inside resetBay are unreachable from here:
   *  startDrill and startContract both null `this.run`, and startGame nulls
   *  `this.drill` and `this.contract`, so a run in coach-fail always falls
   *  through to startLevel() — the identical rebuild this used to do inline. */
  private coachRetry(): void {
    if (this.state !== "coach-fail" || !this.run) return;
    this.resetBay();
  }

  /** Restart the bay in play, from scratch. The single door for all three
   *  routes into it: the pause modal's "Restart Bay", the held pause button,
   *  and the tutorial failure card's retry. They differ only in the screen they
   *  fire from — the bay itself is rebuilt identically either way, and unlike
   *  startGame()/"restart" this leaves `this.run` untouched, so startLevel()
   *  rebuilds the Game from the same un-advanced levelIndex, keeping the run's
   *  carried surplus and drafted mods exactly as they were at this bay's entry.
   *
   *  Every caller has its OWN, narrower guard — restartBay: paused; the held
   *  pause button: playing; coachRetry: coach-fail; retryBay: lost; and the
   *  seal-break notice's confirm, which fires from its own screen with the
   *  first three already behind it. This list is the floor under all of them,
   *  so no future caller can rebuild a bay from a screen the player is not
   *  standing in.
   *
   *  "lost" IS THE NEW ONE, and it is the same rebuild seen from the far side
   *  of a run end. `this.run` was never advanced past the bay that killed it —
   *  advanceRun runs on a CLEAR (afterBayClear), never on a loss — so the
   *  carry, scrap, ratchets and Bond magazine sitting on it are still that
   *  bay's entry values, and startLevel below hands back exactly the bay the
   *  pause modal would have. The run's END has already been filed against the
   *  ladder by then (RunState.filed); the run itself has not ended. */
  private resetBay(): void {
    if (
      this.state !== "playing" && this.state !== "paused"
      && this.state !== "coach-fail" && this.state !== "lost"
      && this.state !== "seal-break"
    ) return;
    // A hold that restarted the bay must not leave its own meter counting on a
    // button the rebuild is about to replace, and the Autoloader must not stay
    // held down through a bay that no longer exists. setState does NOT do the
    // second one for us here: it releases the trigger only when it is LEAVING
    // play, and this path ends on "playing" again. The pointerup that would
    // have released it may also never arrive — a touch pointer's implicit
    // capture dies with the button renderOverlay is about to remove, and a
    // pointerup dispatched at a detached node reaches no window listener.
    // (Both are already no-ops on the coach-fail route, and cost nothing there.)
    this.clearHold();
    this.releaseAutoTrigger();
    // …and the mid-bay MUSIC belongs to the attempt being thrown away too.
    // Same shape as the two lines above, and the same reason they are here
    // rather than in setState: this path ends on "playing" from "playing", so
    // nothing downstream can tell a rebuilt bay from a resumed one.
    //
    // syncMusic's "playing" branch cannot clean this up on its own — it would
    // either resume the dead bay's suspended piece (returning before any bed
    // is chosen) or stop that piece and then no-op on playMusic, because the
    // bed it is about to ask for is the same one still running, muted, under
    // the piece it just stopped. Reported from play as "restarting with the
    // hold button does not restart the music and sometimes stays quiet";
    // reproduced in a harness at bed gain 0.000 for the whole rebuilt bay.
    // resetBayAudio is the audio module's own name for "that bay is gone", so
    // syncMusic's "playing" branch runs against a clean channel and remains
    // the one place a bed is chosen.
    resetBayAudio();
    // Deep Run only, and the ONE place a restart is booked. `this.run` is
    // exactly that test: startContract and startDrill both null it, so a
    // Contract or drill re-deal cannot reach here with a run in hand. A
    // Contract re-deal costs nothing and is the mode working as designed; Tier
    // S climbs no ladder (see RunState.restarts). Written as a replacement
    // rather than a `+= 1`: nothing else in this file mutates `this.run` in
    // place, and one field that did would be the exception a later aliasing
    // bug hides behind.
    if (this.run && !this.run.sandbox) {
      this.run = { ...this.run, restarts: this.run.restarts + 1 };
    }
    // …and the ONE place a FILED run is un-filed for the recorder. A retry that
    // arrives here on a run finishRun already closed (RunState.filed — only the
    // game-over card's Retry Bay can produce that) is the run carrying on, so
    // the recorder has to carry on with it: telemetry.endRun nulled its
    // module-level run, which makes startBay's `!run` guard silently drop the
    // retried bay and every bay after it, and makes the run's real ending
    // no-op. Found in review (codex, PR #134).
    //
    // resumeRun rather than startRun, and the reason is the same one `refiled`
    // exists for one layer up: the continuation is the SAME run, so it must be
    // the same record. A second startRun would file it as a second run and put
    // the analyser's count at odds with meta.runs. Idempotent and self-gating —
    // a resumed run that later restarts a bay from the pause modal comes back
    // through here with nothing left to re-open — so it needs no test beyond
    // the field itself, and none at all when recording is off.
    if (this.run?.filed) telemetry.resumeRun();
    // A LESSON RESTARTS FROM ITS OWN FIXED SEED (school.ts's lessonSeed), so
    // this hands back the identical bay — the drill's reasoning exactly, and
    // asked first for the same reason a lesson is read first everywhere else.
    //
    // Its absence was not a missing feature, it was a dead button. A lesson
    // nulls `run`, `contract` AND `drill`, so every branch below missed and the
    // method fell out of `if (!this.run) return` having done nothing — while
    // bayRetryOffered (`!this.run`) was answering TRUE, so the pause card drew
    // Restart Bay and startPauseHold armed the hold gesture. Tapping did
    // nothing; holding filled the meter, fired the success haptic and did
    // nothing, which is the exact failure startPauseHold's own note says it
    // exists to prevent. Worst on the two lessons with no scaffolding and a
    // finite launch budget, where a buried bay has no other way out.
    if (this.lesson) {
      this.startLesson(this.lessonIndex);
      this.last = performance.now();
      this.acc = 0;
      return;
    }
    // A drill restarts from its own fixed seed (drillSeed), so pausing and
    // restarting hands back the identical lesson — same reasoning as the
    // Contract below.
    if (this.drill) {
      this.startDrill(this.drill);
      this.last = performance.now();
      this.acc = 0;
      return;
    }
    // Restarting a Contract re-generates the same bay from its seed, which is
    // the whole point of the mode — retry the identical puzzle, not a reroll.
    if (this.contract) {
      this.startContract(this.contract, this.sandboxContract);
      this.last = performance.now();
      this.acc = 0;
      return;
    }
    if (!this.run) return;
    this.startLevel();
    this.last = performance.now();
    this.acc = 0;
  }

  /** The pause modal's "Restart Bay". Keeps its own state guard so neither
   *  entry point can fire from the other's screen — the same split coachRetry
   *  makes against this one. */
  private restartBay(): void {
    if (this.state !== "paused") return;
    this.requestBayRetry();
  }

  /** The game-over card's "Retry Bay" — the bay handed back after the run has
   *  already been filed as a loss. Its own guard, same split as above. */
  private retryBay(): void {
    if (this.state !== "lost") return;
    this.requestBayRetry();
  }

  /**
   * EVERY DOOR INTO A BAY RETRY THAT CAN CHARGE THE SEAL passes through here,
   * and its only job is to make sure the charge is quoted once before it is
   * ever made (screens.ts's sealBreakModal says why once and not every time).
   *
   * Three doors: the pause modal's Restart Bay, the held ⏸, and the loss
   * card's Retry Bay. The tutorial's failure card is deliberately NOT one of
   * them — coachRetry goes straight to resetBay. That retry happens on bay 1
   * of a first-ever run, to a player who has not yet been told what a Mark is,
   * let alone a seal; the panel would be a lecture about a record they cannot
   * yet read, delivered in the middle of the lesson that teaches them to aim.
   * It still counts as a retry and still breaks the seal — the cost is the
   * same, it is the NOTICE that is held back until the player is somewhere it
   * can mean something.
   *
   * THE STAKES TEST is what stops the panel firing where there is nothing to
   * charge: a run the ladder does not track keeps no seal at all (Tier S never
   * increments `restarts`, and the Skydeck is never offered a retry), a run
   * that has already retried a bay has already spent it, and a run re-flying a
   * Mark whose stamp is ALREADY on the tower can never spend anything at all.
   * Quoting a price that has been paid — or one that cannot be charged — is how
   * a warning teaches itself to be ignored.
   */
  private requestBayRetry(): void {
    const run = this.run;
    // PERMADEATH IS REFUSED AT THE DOOR, not hidden behind one (run.ts's
    // bayRetryable). The Skydeck's bays are the day's seeded single attempt,
    // and a retry there was free in every sense: no seal to charge, so the
    // panel below never fired, and resetBay rebuilds the SAME bay from the same
    // run seed with the score back at zero — a run could grind bay 6 until it
    // went perfectly and file the result against everyone who flew it once.
    //
    // The run-end card had already refused it (renderOverlay's `retryBay`), but
    // on `sealStateFor !== null`, which is a question about the seal that
    // happens to answer this one — and the pause card and the ⏸ hold asked
    // nothing at all. The refusal belongs here, under every door, so removing
    // the three affordances above is a matter of not showing a dead control
    // rather than the only thing standing between the mode and a retry.
    if (run && !bayRetryable(run)) return;
    // A RETRY THAT BREAKS NOTHING GOES STRAIGHT THROUGH, and that is the half
    // of this rule that protects the other half. Confirming a free action would
    // train the player to click past the panel, and the one press it has to
    // stop is the press that spends something. Tier S, the Skydeck, every retry
    // after the first in a run, and every re-fly of an already-sealed Mark all
    // land here (run.ts's retryBreaksSeal).
    //
    // THE SEALED-MARK CASE was found in review (codex, PR #135) and is the one
    // this test could not see on its own: recordRunEnd only ever APPENDS to
    // sealedMarks, so a Mark's stamp survives any later run however messy, and
    // a fresh re-fly of one was being charged for something no retry can take.
    // The saved record is what the run alone cannot know, so it is passed in.
    if (!run || !retryBreaksSeal(run, this.meta.sealedMarks)) {
      this.resetBay();
      return;
    }
    // …and one that DOES break something is confirmed every time, not just the
    // first time ever (playtest: "we can also keep the confirmation on breaking
    // the seal"). retryBreaksSeal is true at most once per run, so this costs a
    // player at most one panel per run — asked at the moment the irreversible
    // thing happens, which is the only moment a confirmation is worth anything.
    //
    // THE WATERMARK NO LONGER DECIDES WHETHER THE PANEL EXISTS, only how much
    // of it there is: the long explainer is a first-session lesson and is shown
    // once, and every later confirmation is the short form. Burned on SHOW
    // rather than on confirm, as before — the player who reads it and backs out
    // has been taught, and making the lesson depend on which button they
    // pressed would replay it until they finally agreed.
    const explain = sealBreakOwed(this.meta);
    this.sealBreakExplain = explain;
    if (explain) {
      this.meta = sealBreakShown(this.meta);
      this.meta = saveMeta(this.meta);
    }
    // Where "Keep the seal" hands them back. From play (the held ⏸) that is
    // the pause modal rather than the live bay: the gesture had already taken
    // the bay away from them, and dropping them back into a field mid-flight
    // after reading two paragraphs is worse than dropping them on the menu
    // that offers the same choice again. `game.paused` is set for the same
    // reason resume() sets it back — the loop's gate is the state, but the
    // Game's own flag has to agree or the bay resumes on a stale clock.
    this.sealBreakBack = this.state === "lost" ? "lost" : "paused";
    if (this.game) this.game.paused = true;
    this.setState("seal-break");
  }

  /** The notice's two answers. "Keep the seal" returns to whichever screen
   *  asked; "Retry Bay" does what the button that opened the panel meant. */
  private onSealBreak(go: boolean): void {
    if (this.state !== "seal-break") return;
    if (!go) {
      this.setState(this.sealBreakBack);
      return;
    }
    // The stamp being voided. Placed on the CONFIRM rather than on the panel
    // opening, because the panel is a question and this is the answer — and it
    // is the only genuinely irreversible press in the meta, which until now
    // confirmed with the same blip a Back button gets.
    playFx("sealBreak");
    // Straight to resetBay rather than back through requestBayRetry: the
    // watermark is already burned, so the round trip would be a no-op with one
    // more chance to get a state guard wrong. Asked from THIS screen rather
    // than by restoring the one behind it first — a setState back to "lost"
    // would replay the game-over stinger and re-arm the end scrim's collapse
    // hold for a card nobody is going to see, which is a whole second of
    // ceremony for a frame.
    this.resetBay();
  }

  /** Back to the FRONT DOOR, with the mode state the trip invalidates cleared.
   *  The doors out of the hub's family are this call — the hub's own back,
   *  Settings, How to Play, the account and store sheets. The doors out of a
   *  RUN are not: quitting a bay (requestQuitRun, the ungated pause Quit, the
   *  coach-fail card's Menu) lands on the hub, because what a player does
   *  after abandoning a run is a button on the hub and not on the splash — see
   *  onClick's "menu" arm and toHub. */
  private toMenu(): void {
    this.contract = null; this.contractMusic = null; this.drill = null;
    this.lesson = null; this.lessonCard = null;
    this.setState("menu");
  }

  /** The front door's Play, and the door back OUT of Contracts/Workshop: land
   *  on the tier hub. Clears the same transient run/lesson state toMenu does, so
   *  arriving here from a settled Contract never leaves one dangling. Entering
   *  "tiers" is what arms the tierlevator's unlock ceremony (setState). */
  private toHub(): void {
    this.contract = null; this.contractMusic = null; this.drill = null;
    this.lesson = null; this.lessonCard = null;
    // ONBOARDING IS OPTIONAL, so the hub is where a DECLINED school stops being
    // owed: a player who never took the offer — or a grandfathered save that
    // never had one — arrives licensed with Tier 1 open, and the tower never has
    // to draw the old Flight School lobby at them.
    //
    // …AND A SCHOOL PART-WAY CLIMBED IS NOT A DECLINED ONE. This used to grant
    // the licence to anyone who was not already licensed, which made every door
    // out of the ground floor a graduation: the lesson-4 card's forward primary,
    // a bay quit half-way (leaveSchool), and the Final Exam's own failure card,
    // whose quiet way out handed the player the licence they had just failed to
    // earn. Nothing said anything, nothing needed a reload, and afterwards
    // schoolProgress reported ten of ten for four bays flown. The rule that
    // tells the two apart is meta.ts's arriveAtHub, and it lives there rather
    // than here because it is a fact about the ladder and sim/systems.ts pins
    // it. Written only when it actually granted something — the rule hands back
    // the same object otherwise, and a save touched on every trip to the hub is
    // a save whose write is doing nothing but risk.
    const arrived = arriveAtHub(this.meta);
    if (arrived !== this.meta) {
      this.meta = arrived;
      this.meta = saveMeta(this.meta);
    }
    this.setState("tiers");
  }

  /**
   * THE ONE DOOR THAT ABANDONS A LIVE RUN, and the arming that stands in it.
   *
   * A run leaves through here without being settled: finishRun is never
   * reached, so recordRunEnd never runs and the run banks no score, no bay
   * record and no place in the lifetime count. Every OTHER exit from a run
   * files it first — bay 10 wins it, a loss files it, and a bay retry hands
   * the same run back. This is the only press in the game that throws the work
   * away, and it used to be one tap on a ghost button beside Resume.
   *
   * So the FIRST press arms and the second press quits. The gate is
   * quitLosesProgress (bay 1 and Tier S go straight through, on the same
   * reasoning requestBayRetry lets a free retry through: a confirmation on a
   * press that costs nothing teaches the player to click past the one that
   * does), and it is asked here as well as at render time because a stale card
   * must not be able to talk this method into skipping it.
   *
   * …AND THE SECOND PRESS HAS TO BE A SECOND PRESS. Two ACTIVATIONS is not the
   * promise this control makes: with the button keyboard-focused, a held Enter
   * makes Chromium dispatch a native click per keydown repeat, so one physical
   * press armed and then immediately confirmed — the warning flashing under the
   * player's own finger, which is worse than no warning. The arm machine
   * (ui/padnav.ts) therefore refuses every activation until the one that armed
   * has been RELEASED; armQuitRelease below is what tells it. Found in review
   * (codex, PR #167) and reproduced on a real run, Enter and Space both.
   *
   * ARMING PATCHES THE MOUNTED CARD rather than re-rendering it. renderOverlay
   * would rebuild `.panel.modal.pop` and replay the card's entrance for a state
   * change that is not an entrance — and it would destroy the button the pad
   * or the keyboard is focused on, which on a two-press control means the
   * second press has nothing to land on. Same reason renderBoardRows patches.
   */
  private requestQuitRun(): void {
    if (this.state !== "paused") return;
    // Both exits land on the HUB (toHub), not the front door: a player who has
    // just thrown a run away is going to fly another, or clear a Contract, or
    // spend what the last one banked, and every one of those is a button on
    // the tower's rail. The front door has none of them. toHub clears the same
    // transient run state toMenu does, so nothing here needs a second cleanup.
    const run = this.run;
    if (!run || !quitLosesProgress(run)) {
      this.toHub();
      return;
    }
    const was = this.quitArm;
    const step = armActivate(was);
    this.quitArm = step.state;
    if (step.confirmed) {
      this.toHub();
      return;
    }
    // A refused repeat leaves the card exactly as it is — no re-patch, no
    // sound of its own, nothing that would read as "something happened". The
    // player is holding a key down; the honest answer is that the button is
    // already saying what the next real press will do.
    if (was.armed) return;
    this.armQuitRelease();
    this.syncQuitArm();
  }

  /** Waits for the arming activation to END, and tells the machine when it has.
   *
   *  One-shot and capture-phase, on the window rather than the button, because
   *  the release that matters may not be delivered to the button at all — a
   *  keyup after focus has moved, a pointer that drifted off before lifting.
   *  `pointercancel` counts as a release for the same reason it does for the
   *  Bond hold: a gesture the browser takes over has ended as far as the player
   *  is concerned.
   *
   *  A POINTER HAS ALREADY RELEASED by the time its click runs, so this looks
   *  like it would strand a mouse or a thumb — it does not. These listeners are
   *  installed DURING that click, and the next tap's pointerup arrives before
   *  the next click, so two distinct taps pass however fast they are. What a
   *  pointer cannot do is repeat, which is the whole reason the gate exists.
   *
   *  THE PAD RELEASES ELSEWHERE (onPadUiButton): it emits no release event at
   *  all, so a pad player would sit armed forever waiting for one. */
  private armQuitRelease(): void {
    this.quitReleaseOff?.();
    const release = (): void => {
      this.quitArm = armRelease(this.quitArm);
      this.quitReleaseOff?.();
    };
    const off = (): void => {
      window.removeEventListener("keyup", release, true);
      window.removeEventListener("pointerup", release, true);
      window.removeEventListener("pointercancel", release, true);
      this.quitReleaseOff = null;
    };
    window.addEventListener("keyup", release, true);
    window.addEventListener("pointerup", release, true);
    window.addEventListener("pointercancel", release, true);
    this.quitReleaseOff = off;
  }

  /** Back to a card whose Quit takes two presses again, with no listener left
   *  waiting on a release nobody is going to care about. */
  private disarmQuit(): void {
    this.quitArm = DISARMED;
    this.quitReleaseOff?.();
  }

  /** Writes the arm onto the mounted pause card: the button's face and
   *  accessible name (screens.ts's quitArmLabel), and the note that names the
   *  loss (quitArmNoteHTML), inserted after the button row.
   *
   *  The note is created and removed as a whole node rather than being mounted
   *  empty and filled: `role="alert"` announces on INSERTION, which is the
   *  behaviour that does not depend on a hidden live region having been
   *  registered with the screen reader first.
   *
   *  Both strings come from screens.ts so the patched card and the rendered one
   *  say the same thing — the split the seal face already makes for its three
   *  doors, made here for two. */
  private syncQuitArm(): void {
    const btn = this.overlay.querySelector<HTMLElement>('[data-action="quit-run"]');
    const face = this.quitFace();
    if (!btn || !face) return;
    btn.dataset.armed = String(face.armed);
    btn.setAttribute("aria-label", S.quitArmLabel(face.armed, face.bayNum));
    const row = btn.parentElement;
    row?.parentElement?.querySelector(".pause__quit-note")?.remove();
    if (face.armed && row) row.insertAdjacentHTML("afterend", S.quitArmNoteHTML(face.bayNum));
  }

  /** Patches the currently-mounted #lb-body in place (no full overlay
   *  re-render). Used both here and by onSubmitScore — a full renderOverlay()
   *  after the fetch resolves would recreate the whole `.panel.modal.pop`
   *  node a second time, replaying its entrance animation on top of the one
   *  that already played when the screen first opened with cached/empty
   *  data. On localhost that race is invisible (near-zero latency hides it),
   *  but on a real device's network it reads as "the leaderboard shows
   *  twice" — the modal visibly pops in, then pops in again a moment later
   *  once the fetch lands. */
  /** A cached board sliced for the screen, or null carried through when the
   *  cache holds a failed fetch (BoardCache) — so every reader draws the
   *  "couldn't load" line rather than an empty board. */
  private boardRows(
    cached: ScoreEntry[] | null, slice: (rows: ScoreEntry[]) => S.BoardRow[],
  ): S.BoardRow[] | null {
    return cached === null ? null : slice(cached);
  }

  /** The player's own row as the Worker filed it on their last post, with
   *  the rank the Worker gave it — for the modal to draw when the board's
   *  top-ten slice has no row by that name (onSubmitScore). Gated by
   *  `submitted` at the reader, which a new run resets, so a previous run's
   *  row is never drawn onto the next run's card. */
  private lastSubmit: { board: BoardId; day: BoardDay; rank: number; entry: ScoreEntry } | null
    = null;

  private renderBoardRows(highlight?: string): void {
    const body = this.overlay.querySelector("#lb-body");
    if (!body) return;
    // Both the standalone screen and the end modal render into #lb-body, so the
    // slice is chosen by state rather than inferred from `highlight`: the screen
    // lists everyone, the modal shows the top 5 plus the player's own row, which
    // is what keeps it inside a 360px landscape viewport without scrolling.
    // Which board's rows: the screen shows the tab you are on, and every modal
    // shows the board the run it is reporting was flown on (runBoard) — never
    // the tab, which belongs to a screen that is not up.
    // …and which DAY of it, by the same rule: the screen is on a day (lbDay,
    // always today), the modal is on the run's. Both parts of the key travel
    // together, so a cached day can never be drawn under another day's heading.
    const screen = this.state === "leaderboard";
    const board = screen ? this.lbBoard : this.runBoard();
    const day = screen ? this.lbDay : this.boardDay();
    const rows = this.boardRows(
      this.boards.get(board, day),
      (cached) => screen ? S.fullBoard(cached) : S.endBoard(cached, highlight),
    );
    // THE PLAYER'S OWN ROW, when the slice has none. endBoard finds it by
    // name in the rows it is given, and the Worker gives ten: a post that
    // ranked below that drew a card with no trace of the score just sent.
    // The post's own answer carried the row and its rank (lastSubmit), so the
    // modal appends it, with the same gap mark endBoard uses for a row that
    // does not follow #5 directly.
    if (!screen && this.submitted && rows && highlight && this.lastSubmit
      && this.lastSubmit.board === board && this.lastSubmit.day === day
      && !rows.some((r) => r.entry.name === highlight)) {
      rows.push({
        entry: this.lastSubmit.entry, rank: this.lastSubmit.rank,
        gapBefore: this.lastSubmit.rank > S.END_BOARD_TOP + 1,
      });
    }
    body.innerHTML = S.leaderboardRowsHTML(rows, highlight, board);
  }

  /** Point the standalone screen at a board and start its fetch. The DAY is set
   *  here rather than by the caller because the screen has exactly one rule for
   *  it — today, always — and a tab tap that could land on another day would be
   *  a history control nothing on this screen offers. */
  private openBoard(board: BoardId): void {
    this.lbBoard = board;
    this.lbDay = board === BOARD_SKYDECK ? dailySeed() : DAY_NONE;
    void this.refreshBoard(board, this.lbDay);
  }

  /** Fetch one board and repaint whatever is showing it. Defaults to the board
   *  the current run belongs to, which is the Deep Run board outside a run —
   *  and to that board's own day, which is DAY_NONE anywhere but the roof. */
  private async refreshBoard(
    board: BoardId = this.runBoard(),
    day: BoardDay = this.boardDay(),
  ): Promise<void> {
    // The token this fetch hands back when it lands — BoardCache's epochs.
    const began = this.boards.begin(board, day);
    const rows = await fetchLeaderboard(board, 10, day);
    // Refused when the player's own post wrote this board while the fetch was
    // out: those rows predate the post, and on a phone's radio this GET can
    // land after that POST. Neither cached nor drawn — the post's rows stay.
    if (!this.boards.settle(board, day, rows, began)) return;
    // A fetch that landed after the player moved on must not repaint over a
    // screen showing the other board.
    if (this.state === "leaderboard" && board !== this.lbBoard) return;
    // won/lost highlight the player's own just-played name; the standalone
    // leaderboard screen doesn't (matches renderOverlay's existing per-state
    // leaderboardRowsHTML args).
    this.renderBoardRows(this.state === "leaderboard" ? undefined : loadName() || undefined);
  }

  // ---------------- main loop ----------------
  private loop = (now: number): void => {
    // THE BELT (see the WATCHDOG_* block at the top of this file). render()
    // below re-derives its own viewport from window.innerWidth/innerHeight
    // every frame, so the canvas is self-healing and the DOM chrome — which
    // only moves when onResize publishes --field-* — is not. Asking the same
    // two numbers whether the published layout still matches them closes that
    // gap permanently and costs two subtractions: no probe, no style recalc,
    // no event, no expiry. `false` is exactly that promise — insets are the
    // interval's job, because they cannot be read without a forced recalc.
    this.resolveIfStale(false);
    // The Gamepad API is a state snapshot, not events — poll once per frame,
    // in every state: the Controls screen needs the Detected chip and rebind
    // capture, and Start has to pause/resume from anywhere.
    this.pad.poll(now);
    const g = this.game;
    if (g && this.state === "playing" && !g.paused) {
      this.acc += now - this.last;
      // Cap the catch-up backlog. The old cap (250ms of debt) let a device
      // that missed one frame owe up to 15 physics steps the next — each
      // frame slower than the last, the classic fixed-step death spiral, and
      // exactly what froze the game on older phones. Bounding the debt to a
      // few steps means a device that can't hold 60Hz plays in brief
      // slow-motion under load and recovers, instead of spiralling.
      if (this.acc > STEP * MAX_CATCHUP_STEPS) this.acc = STEP * MAX_CATCHUP_STEPS;
      let stepped = false;
      while (this.acc >= STEP) {
        g.update(now);
        telemetry.sampleFunds(g.score, g.elapsedMs);
        this.acc -= STEP;
        stepped = true;
      }
      // The dotted arc tracks the wind, which only drifts inside update() —
      // refresh it once per DRAWN frame rather than once per physics step
      // (game.ts no longer recomputes it per step; aim changes refresh it
      // through input.ts, and the sim bots refresh it themselves).
      if (stepped) g.updateTrajectory();
      this.syncHud(g);
    }
    this.last = now;

    // Not while a screen is covering the canvas. `game` is never nulled — a
    // finished run's bay is still here — so without this the app re-painted a
    // field nobody can see, every frame, for as long as the player reads a
    // menu.
    //
    // On the menu that was also actively harmful, which is why this started
    // there: the menu is when the attract demo draws, and render.ts's sprite
    // and background-layer caches each hold ONE viewport, so two canvases at
    // different scales alternating every frame would flush and re-bake both —
    // the whole glow-blur cost those caches exist to remove, paid twice a
    // frame, on the one screen that should be idle.
    //
    // The rest of COVERS_CANVAS is the same waste without that second effect,
    // and it is not small: sim/renderperf puts a full bay's frame at ~22ms of
    // drawing, and the Workshop, the Contracts board and the leaderboard are
    // exactly the screens a player sits on. Every one of them was paying it
    // to paint pixels that an opaque `.screen.neon-backdrop` covers.
    //
    // …and the hub is the worst of them, which is why it was the omission that
    // mattered when the split added it (see COVERS_CANVAS): it is not A screen
    // a player sits on, it is THE screen they sit on, between every run,
    // holding the pile of the run they just left.
    if (g && !COVERS_CANVAS.has(this.state)) {
      const pulse = this.state === "playing" && !g.paused ? this.pulse : undefined;
      const view = render(this.ctx, window.innerWidth, window.innerHeight, this.dpr, {
        pulse: pulse?.active,
        cubes: g.cubes, constraints: g.constraints, compactor: g.compactor, cannon: g.cannon,
        trajectory: g.trajectory, now, aiming: g.aiming,
        effects: g.effects, level: g.level, nextIsBomb: g.nextIsBomb, bombs: g.bombs,
        reload: g.cannon.reloadRatio(now),
        settling: g.settling,
        // The bay has been resolved and the canvas is now backdrop to a result
        // card. `settling` alone cannot say so — it closes at the very instant
        // the status flips — and render.ts's landing hint has to be down for
        // both halves of that handover (see Scene.bayOver).
        bayOver: g.status !== "playing",
        strandWarning: g.strandWarning,
        // WHERE THIS FRAME SITS BETWEEN TWO STEPS. Whatever the accumulator
        // still holds after the while loop above is, by construction, less
        // than one STEP — it is the time the simulation has not caught up to
        // yet — so acc/STEP is 0..1 and needs no clamp. On a 60Hz panel it is
        // ~0 every frame and every body draws exactly where it always did; on
        // a 120Hz one it alternates ~0 and ~0.5, and the frame that used to be
        // a duplicate of its predecessor becomes the half-step between two
        // states. See engine.ts's markPrevStep.
        alpha: this.acc / STEP,
      });
      pulse?.draw(view);
    } else if (!g) {
      this.ctx.setTransform(1, 0, 0, 1, 0, 0);
      this.ctx.clearRect(0, 0, this.canvas.width, this.canvas.height);
    }
    requestAnimationFrame(this.loop);
  };

  private flashGoal(): void {
    const el = this.overlay.querySelector<HTMLElement>("#hud-goal");
    if (el) { el.style.filter = "brightness(1.8)"; setTimeout(() => (el.style.filter = ""), 180); }
  }

  /**
   * Drop everything syncHud remembers about the HUD currently on screen.
   *
   * ONE CALL, because every cache here is remembering the same thing: which
   * elements exist and what is already painted on them. A renderOverlay rewrite
   * invalidates all of it at once, and splitting the reset across call sites is
   * how one of them gets forgotten when a fourth cache is added.
   *
   * The failure mode is silent and long-lived rather than loud, which is why it
   * is worth a method of its own: every guard here skips a write when the value
   * matches what it last wrote, so a stale cache does not throw or flicker — it
   * leaves the NEW element sitting on the stylesheet's default, indefinitely,
   * for as long as the value it is guarding holds still. A crest whose music
   * has settled, a launch quote in an uncongested bay and a reload bar on a
   * loaded cannon are all values that hold still for a long time.
   */
  private forgetHudCache(): void {
    this.hudNodes.clear();
    this.hudShown.clear();
    this.goalHeatShown = null;
    this.abilityShown.clear();
    this.crestHeatShown = -1;
    this.crestStepShown = -1;
    this.crestMatShown = null;
    this.timeSecShown = -1;
    this.chainShown = "";
  }

  /**
   * One HUD node, found on first ask and remembered until the overlay is
   * rebuilt (see hudNodes). Drop-in for `overlay.querySelector` — same
   * selector, same `null` for an absent node — so every reader below reads
   * exactly as it did.
   */
  private hudEl<T extends Element>(sel: string): T | null {
    const hit = this.hudNodes.get(sel);
    // `undefined` is "never looked up"; a stored `null` is "looked up, absent"
    // and is a perfectly good answer to hand back without asking again.
    if (hit !== undefined) return hit as T | null;
    const el = this.overlay.querySelector<T>(sel);
    this.hudNodes.set(sel, el);
    return el;
  }

  /**
   * Scale one bar fill along its own length — the goal bar, the reload bar and
   * the PWR meter (app.css's "THE THREE BAR FILLS").
   *
   * A TRANSFORM RATHER THAN A WIDTH. Each fill is a full-width element scaled
   * about its left edge, which paints identically (a scaled element's
   * background scales with it) and costs the layout engine nothing. That is the
   * whole point: the reload bar is written on essentially every frame of a bay,
   * and as a width it was a layout re-solve of the plant panel at the frame
   * rate. Chromium's own Layout counter over a ten-second live bay fell from
   * 152.4ms to 16.3ms when these three stopped being widths, and over an idle
   * bay from 132.3ms to 3.3ms (sim/hudperf).
   *
   * QUANTISED TO FOUR PLACES, and the guard compares the STRING that would be
   * written rather than the number behind it, so a value that rounds to where
   * it already sits costs nothing at all. Four places is 1e-4 of the fill's own
   * length; the widest bar track this panel produces across the device matrix
   * measures 739 CSS px, where one step is 0.07px — a small fraction of a
   * device pixel at any dpr, so nothing the quantum drops was ever going to be
   * a different picture.
   */
  private barFill(sel: string, ratio: number): void {
    const v = `scaleX(${ratio.toFixed(4)})`;
    if (this.hudShown.get(sel) === v) return;
    const el = this.hudEl<HTMLElement>(sel);
    // Not cached on a miss: a bay that renders no such bar should keep asking
    // hudEl (which remembers the miss for free) rather than recording a value
    // it never wrote, which would then suppress the first real write after a
    // remount that DOES have the bar.
    if (!el) return;
    el.style.transform = v;
    this.hudShown.set(sel, v);
  }

  /**
   * Heat the goal bar as the run nears its target (app.css's
   * .pl-funds[data-heat]). The fill is a scaleX on one gradient, so the colour
   * cannot come from the fill itself — a stretched gradient keeps its hue — and
   * a per-frame background write would undo the paint split. So this is a BAND:
   * a `data-heat` word on .pl-funds, written only when the ratio crosses a
   * threshold, and the stylesheet colours the fill from it.
   *
   * The bands leave the low end alone (cool cyan, no attribute) and stop short
   * of naming the danger axis: launches running low is a different fact and
   * app.css lets its .pl-stat--danger rule outrank every band, so this never
   * has to know about it.
   */
  private goalHeat(ratio: number): void {
    const band = ratio >= 0.9 ? "fire" : ratio >= 0.75 ? "hot" : ratio >= 0.55 ? "warm" : "";
    if (this.goalHeatShown === band) return;
    this.goalHeatShown = band;
    const el = this.hudEl<HTMLElement>(".pl-funds");
    if (!el) return;
    if (band) el.dataset.heat = band;
    else delete el.dataset.heat;
  }

  /**
   * Patch the live HUD from the live Game, once per DRAWN frame.
   *
   * THE SPLIT THIS FUNCTION IS BUILT AROUND. Painting the DOM HUD is worth
   * about 33fps of a 120Hz frame on the CPH2573 — measured, interleaved, in a
   * live bay, and written up in
   * docs/superpowers/specs/2026-08-27-background-layer-split-design.md, which
   * also recorded that gating this call to every eighth frame recovers 21.3 of
   * them. That gate is not what shipped, because a flat clock throttles the
   * reload bar and the bay clock along with everything else, and the two
   * readouts that genuinely move are the two a player would notice stuttering.
   *
   * So the split is by KIND:
   *
   *  - THINGS THAT MOVE EVERY FRAME move through `transform` (see barFill),
   *    which the compositor applies without repainting and without asking the
   *    layout engine anything.
   *  - EVERYTHING ELSE — funds, combo, scrap, launches, the launch quote, the
   *    belt, the abilities — is written only when its value actually changes.
   *    Change-driven rather than time-driven on purpose: a payout is on screen
   *    the next frame, where an eight-frame gate would have shown it up to 66ms
   *    late at 120Hz.
   *  - THINGS THAT CHANGE EVERY FRAME BUT ARE READ ONCE A SECOND — the clock —
   *    are bucketed at the resolution they are displayed at, so the other 119
   *    frames of that second do not even build the string.
   *
   * A NO-OP WRITE IS NOT FREE, which is what makes the guards worth having and
   * is not obvious. Measured in Blink (sim/hudperf, an idle bay, 600 frames):
   * assigning `textContent` a string identical to the one already there
   * produced a childList mutation on all 600 frames — the text node is
   * replaced, not compared — while assigning `style.width` a string identical
   * to the one already there produced none, because inline style DOES compare
   * first. The one unguarded text write on this panel therefore cost a DOM
   * mutation, a style recalc and a layout of the meta line on every frame of
   * every bay, for a number that changes when congestion re-prices a launch.
   */
  private syncHud(g: Game): void {
    // Opt-in diagnostics ride the HUD's own frame, throttled to ~1Hz
    // inside itself. It has to run HERE, mid-run, because the knock-to-open
    // panel lives on the Settings screen, where the game DOM is already gone:
    // build 12's [layout] read `plant absent` while the run's clip was the
    // very thing under investigation. See sampleHudGeometry.
    this.sampleHudGeometry();
    const set = (id: string, v: string) => {
      const el = this.hudEl(id);
      if (el && el.textContent !== v) el.textContent = v;
    };
    // The plant's crest (app.css's .plant__crest — the spike ring around the
    // panel and its PWR cap) speaks in two states the HUD already trusts,
    // toggled here so they survive every renderOverlay remount:
    //  - the congestion tier, the SAME pileTier read the Launch price below
    //    and render.ts's floor rows use — floor, price and machine move on
    //    one rule. In both modes, not just Deep Run: a Contract bay congests
    //    the same way even though it prices no launches.
    //  - the strand warning (game.ts's trajectoryStrands), which is what the
    //    canvas teeth wore before the crest took the spikes over — the crest
    //    turns maw-red for exactly the frames drawChute heats the mouth.
    const plant = this.hudEl<HTMLElement>(".plant");
    if (plant) {
      const crestTier = g.pileTier ? g.level.pileTiers.indexOf(g.pileTier) : -1;
      plant.classList.toggle("plant--congest-warn", crestTier === 0);
      plant.classList.toggle("plant--congest-danger", crestTier >= 1);
      plant.classList.toggle("plant--maw", g.strandWarning);
      // WHAT IS LOADED — the ring takes the colour of the shipment sitting at
      // the muzzle whenever that shipment is not standard (app.css's
      // .plant--mat re-anchors the top of the heat ramp and every ember onto
      // --crest-mat). The intake is painted in what the machine is about to
      // be fed.
      //
      // WHY HERE AND NOT ON A TIMER. This is the same read the belt tile and
      // the transport's own wash already make (see #hud-belt below, and
      // theme.ts's shipmentAura for why the glow is the cube's colour LIFTED
      // rather than the cube's colour): one loaded shipment, one colour, and
      // it changes on exactly the frame the cannon reloads. A launch is the
      // only thing that reloads the cannon, so the ring can only ever change
      // colour on a launch — which is the whole point. It used to drift on
      // the soundtrack, and a border that recolours itself at moments the
      // player did not cause reads as noise however pretty it is.
      //
      // A BOMB IS NOT A MATERIAL. While one is armed the next trigger pull
      // fires the bomb and the loaded shipment stays in the breech, so the
      // ring drops back to base steel rather than advertising cargo that is
      // not going anywhere — same call #hud-loaded makes when it swaps the
      // held tile for the bomb tile.
      //
      // NOT gated on prefers-reduced-motion, unlike the audio signals below. This is colour, not movement, and it is the same doctrine the
      // belt's own material telegraph follows (app.css's mat-aura): a player
      // who asked for less motion has not asked to be told less.
      const loaded: Material = g.bombArmed ? "standard" : g.cannon.currentMaterial;
      if (loaded !== this.crestMatShown) {
        this.crestMatShown = loaded;
        plant.classList.toggle("plant--mat", loaded !== "standard");
        if (loaded === "standard") plant.style.removeProperty("--crest-mat");
        else plant.style.setProperty("--crest-mat", shipmentAura(g.cannon.currentType, loaded));
      }
      // THE BEAT IS GONE, and this is the note that used to argue for it.
      //
      // The crest breathed with the soundtrack: musicLevel()'s RMS, normalised
      // against its own decaying peak, shaped by a fast-rise/slow-fall follower,
      // quantised to 1/40 and written to --crest-beat. app.css fed that into
      // --crest-h, the HEIGHT of twelve absolutely-positioned crest strips, so
      // every change re-solved the plant panel's layout and repainted it.
      //
      // The old note here said it was "left alone on evidence rather than on
      // principle", on a headless count of 49 writes in 600 frames, and admitted
      // that what it would cost against a live bed was unmeasured. It has been
      // measured now, on a CPH2573 in a live bay with music playing, three
      // states rotating every 400ms inside ONE window so they share the panel's
      // state (every arm medianing an 8.3ms rAF gap, so the panel held 120Hz):
      //
      //   crest breathing        84.9fps   65.3% of frames on time
      //   beat not written      108.5fps   89.9%
      //   crest hidden entirely 115.2fps   95.7%
      //
      // +23.6fps for not writing one custom property, and 78% of everything
      // hiding the crest outright would buy. The headless count was not wrong,
      // it was measuring the wrong thing: a write is the INPUT to a repaint,
      // and the repaint here was twelve strips and a layout re-solve.
      //
      // What survives is what a player can point at. THE HEAT below still
      // colours the ring by the passage's loudness on a ~1s follower, and THE
      // MARCH still steps it one cell per shot fired. That march comment already
      // made this argument once — it moved off the live music level because
      // "the bands moved whenever the track happened to get loud, so the border
      // changed at moments with no relationship to anything the player had
      // done". The beat was the last thing on the panel still doing that, and
      // it was the most expensive.
      //
      // Owner played both on the device before this landed and reported the
      // still crest feels "just as snappy" as no crest at all.
      //
      // Nothing in app.css changed: it reads var(--crest-beat, 0), so an unwritten
      // property IS the resting crest. Re-enabling it is one setProperty call,
      // and the numbers above are what it would cost.
      if (!this.motionMQ?.matches) {
        const raw = musicLevel();
        // A dead tap and a silent one both read 0 (see audio.ts's musicTapLive).
        // The BEAT wants 0 from either — no music means no pulse. The HEAT
        // does not: see below.
        const tapLive = musicTapLive();
        this.crestPeak = Math.max(raw, this.crestPeak * 0.998, 0.02);
        const target = (raw / this.crestPeak) * (0.55 + 0.45 * this.congestion);
        // THE BEAT IS NOT WRITTEN. `target` is computed because THE HEAT below
        // needs it; nothing paints it per frame any more. app.css reads
        // `var(--crest-beat, 0)`, so leaving it unwritten is the resting crest
        // exactly as before — no CSS change is required to turn this off.
        // THE HEAT — the same envelope on a much slower follower (~1s here
        // against the beat's ~2 frames). Loudness rather than transients, so
        // it answers "how hard is this machine running", and that is the
        // question the PALETTE should be answering: app.css mixes every rung
        // of the crest's heat ramp toward cold metal by this one number, so a
        // quiet passage cools the whole ring and a loud one brings it up to
        // full molten colour. Quantised at 1/20, coarser than the beat: a
        // colour mix that moved every frame would repaint seven strips for a
        // difference nobody can see.
        //
        // With no tap at all there is no passage to be quiet, so the follower
        // converges on the ramp's resting mix instead of on 0 — otherwise a bay
        // played with music off cooled to dead stock over ~2.4s and stayed
        // there, which is the opposite of what that default is for. Converging
        // rather than skipping the write matters too: music switched off while
        // the ring was hot has to come back DOWN to the resting mix, not freeze
        // at whatever the last bar happened to be.
        const heatTarget = tapLive ? target : CREST_HEAT_REST;
        this.crestHeat += (heatTarget - this.crestHeat) * 0.02;
        const h = Math.round(this.crestHeat * 20) / 20;
        if (h !== this.crestHeatShown) {
          this.crestHeatShown = h;
          plant.style.setProperty("--crest-heat", String(h));
        }
        // THE MARCH — the heat bands step one cell along the run on every shot
        // fired, and stand perfectly still between them.
        //
        // This was a phase accumulated at a rate set by the live music level,
        // and the rate was the problem rather than the crawl: the bands moved
        // whenever the track happened to get loud, so the border changed at
        // moments with no relationship to anything the player had done. Next
        // to a live bay that reads as flicker rather than as machinery, and a
        // border is the last thing on screen that should be asking to be
        // looked at. Keying it to shotsFired makes every change in the ring
        // answerable — the machine advanced because you fed it — and it costs
        // nothing to reason about: no follower, no threshold, no seed. The
        // modulo is the only state, so the ring's colour is a pure function
        // of how many times the player has fired this bay and survives a
        // remount, a pause and a resume with no phase carried across any of
        // them.
        //
        // What rotates is the MAPPING, not the palette — --h<i> is pointed at
        // a different rung of the ramp, and the rungs themselves stay where
        // app.css put them. That is what lets the congestion tiers and the
        // loaded material swap the whole palette underneath without this code
        // knowing they exist.
        //
        // Still inside the reduced-motion guard with the two audio signals,
        // where it always was: a step per launch is slight, but it is the run
        // of cubes visibly moving, and the ring holds the identity mapping
        // there instead. The material tell above is NOT — that one is colour
        // rather than movement, and it is information.
        const step = g.shotsFired % 7;
        if (step !== this.crestStepShown) {
          this.crestStepShown = step;
          for (let i = 0; i < 7; i++) {
            plant.style.setProperty(`--h${i}`, `var(--ramp-${(i + step) % 7})`);
          }
        }
      }
    }
    // On a LINES bay — a Contract, or a lines-shaped drill (see linesBay) —
    // these two slots hold lines and launches instead of funds and launches
    // (screens.ts's hudHTML): neither has a bankroll, so the funds readout
    // would sit at $0 with 0 launches for the whole bay.
    if (this.linesBay(g)) {
      const pattern = this.contract?.kind === "pattern";
      const supply = pattern ? g.piecesLeft : g.launchesLeft;
      // THE NUMERATOR OF WHATEVER THIS BAY IS JUDGED ON, from the one accessor
      // that knows (Game.objectiveCurrent). It used to branch on `this.lesson`
      // because lessons were the only bays counting something other than rows;
      // a SET PIECE Contract counts a streak, so the branch would have needed a
      // second arm saying the same thing. objectiveCurrent already returns
      // linesTotal on every line-counting bay, so this is the identical write
      // everywhere it used to be one.
      set("#hud-score", String(g.objectiveCurrent));
      set("#hud-launches", String(supply === Infinity ? 0 : supply));
      // Gated on `pattern`, matching #hud-queue's and #hud-time's own gates
      // below: a pattern Contract has no #hud-lost element (screens.ts's
      // hudHTML), and gating explicitly — rather than trusting `set`'s
      // silent no-op on a missing node — keeps a typo'd selector or a
      // markup regression from reading as "pattern bay, nothing to do
      // here". The other two Contract rows (conditions, tier progress) are
      // rendered by hudHTML and never patched here.
      if (!pattern) set("#hud-lost", String(g.lostTotal));
      // The same urgency treatment the Deep Run readout gets below, one shot
      // later: a Contract's supply is an exact countdown rather than an
      // estimate of what the bankroll still buys, and it starts small. See
      // screens.ts's LOW_SUPPLY_WARN for why the two thresholds differ.
      this
        .hudEl("#hud-launches-chip")
        ?.classList.toggle("pl-stat--danger", supply <= S.LOW_SUPPLY_WARN);
      // The remaining manifest, re-rendered only when it actually changes —
      // it's HTML (a piece miniature and a count per type), so this can't go
      // through `set`.
      if (pattern) {
        const tally = this.hudEl<HTMLElement>("#hud-queue");
        const html = S.queueTallyHTML(g.piecesRemaining);
        if (tally && tally.innerHTML !== html) tally.innerHTML = html;
      }
    } else {
      set("#hud-score", "$" + g.score);
      // THE LESSON'S GOAL, on the bay-note row beneath the money (lessonBayGoal).
      // `set` is silent on a missing id, and the id only exists on a
      // post-Workshop lesson with something to count — every other bay drawing
      // this readout has no task half to report.
      set("#hud-taskn", String(g.objectiveCurrent));
    }
    // LAUNCHES LEFT — tier 2 of the plant readout (see screens.ts's hudHTML).
    // It turns danger-red and pulses at LOW_LAUNCH_WARN or fewer, because that
    // is the exact point where the right play changes from "keep feeding the
    // bay" to "this shot has to count". Computed from funds, so it also drops
    // when a mod raises launchCost — the warning tracks affordability, not a
    // separate ammo counter — and, for the same reason, when congestion raises
    // the price of the next shot (level.ts's PILE_TIERS). That is the readout
    // doing exactly its job: a bay you have filled up really does hold fewer
    // shots than the same bankroll bought a minute ago, and the number falling
    // as the pile grows is the clearest statement of the rule the HUD can make.
    // NO `#hud-combo` WRITE HERE. There is no such element anywhere in src/ —
    // the meta line that carried it ("Combo ×0 · Launch $20 · Scrap 0") is gone
    // (screens.ts's "NO META LINE"), and the combo is drawn by the chain
    // ladder, which is patched on its own id further down. The write survived
    // the removal as a per-frame no-op with a comment claiming the Flight
    // School streak lesson needed it; that lesson reads the ladder like every
    // other bay. `set` is silent on a missing id, which is why nothing caught
    // it.
    if (!this.linesBay(g)) {
      // The economy readouts, patched in the same Deep-Run-only branch that
      // owns the readout above them: a Contract renders neither the chain
      // ladder nor the stat rail, so writing them there would be writing into
      // nothing.
      set("#hud-scrap", String(g.scrapEarned));
      const launches = Math.floor(g.score / Math.max(1, g.launchCostNow));
      set("#hud-launches", String(launches));
      // The QUOTED price, live. Congestion moves launchCostNow while the bay
      // is running, and this readout is rendered once with the rest of the
      // HUD — so without patching it here the plant would keep advertising the
      // price the bay opened at while charging the congested one. The colour
      // is the same three-step the bay floor is lit in (render.ts's congestion
      // rows): list price plain, first tier amber, second red.
      const tierIdx = g.pileTier ? g.level.pileTiers.indexOf(g.pileTier) : -1;
      const launchEl = this.hudEl("#hud-launch");
      if (launchEl) {
        // THROUGH `set`, and it is the whole reason this branch was rewritten.
        // This was the one readout on the panel assigning its text
        // unconditionally, and per the "a no-op write is not free" note over
        // syncHud that cost a DOM mutation on 600 of 600 frames of an idle bay
        // — the entire per-frame DOM traffic of a bay where nothing was
        // happening, spent re-writing "Launch $20" over "Launch $20". The
        // classList toggles beside it were always free: DOMTokenList.toggle
        // with an explicit force is specified to skip its update steps when
        // the class is already in the state asked for.
        //
        // A BARE PRICE (R4), where this used to prefix an at-sign: the
        // price is a rail row with a mark of its own now, not a footnote hung
        // off the launches figure, and that sign was the join to a figure that
        // is no longer beside it.
        set("#hud-launch", `$${g.launchCostNow}`);
        launchEl.classList.toggle("pl-stat__quote--warn", tierIdx === 0);
        launchEl.classList.toggle("pl-stat__quote--danger", tierIdx >= 1);
      }
      // THE CHAIN LADDER (screens.ts's chainLadderHTML), rewritten only when
      // its state actually moves.
      //
      // The write is a whole subtree — nineteen elements, twelve of them rungs
      // — which is the most expensive spelling on this panel, and that is
      // exactly why the guard is a CACHE rather than a comparison against the
      // DOM: doing it per frame would undo on one row everything the split
      // above this function buys on the rest. The key is the state the markup
      // is a pure function of, so a frame that changes none of it does not even
      // build the string. A typical bay writes this on each CRUSH, on each
      // congestion crossing and once on the winning step — call it a dozen
      // writes against ten thousand frames.
      //
      // Cached in its own field rather than in `hudShown` because what it
      // guards is not a value written to one node: it is the whole subtree's
      // state, and hudShown's contract is "the string this selector was last
      // given". Dropped in forgetHudCache with the rest.
      // The key is four PRIMITIVES rather than the state object, and the object
      // is built only when they move: `capMult` is a pure function of `tierIdx`
      // (both come off the same PileTier), so it carries no information the key
      // does not already have, and keeping it out means the unchanged frame
      // allocates one short string and nothing else.
      const chainKey = `${g.combo}|${tierIdx}|${g.level.scorePerLine}|${g.fullChain ? 1 : 0}`;
      if (chainKey !== this.chainShown) {
        this.chainShown = chainKey;
        const chain = this.hudEl<HTMLElement>("#hud-chain");
        if (chain) {
          // outerHTML, not innerHTML: the state modifiers (--congest, --full)
          // live on the row's OWN class list, and the pure builder is what owns
          // them. Replacing the node means the mount render and every live
          // patch go through one spelling of the ladder — the same discipline
          // the three bar fills' inline transforms follow — instead of this
          // call site keeping a second, hand-maintained copy of which class
          // goes with which state. The replacement detaches the node the cache
          // is holding, so hudNodes is told to forget it; nothing else looks
          // anything up inside this row.
          chain.outerHTML = S.chainLadderHTML(this.chainState(g));
          this.hudNodes.delete("#hud-chain");
        }
      }
      this
        .hudEl("#hud-launches-chip")
        ?.classList.toggle("pl-stat--danger", launches <= S.LOW_LAUNCH_WARN);
      // ...and the same rung said out loud, on the CROSSING. The sharper cue
      // wins a multi-step fall: going 5 -> 1 on one bad price move is "last
      // launch", not "funds low, also last launch".
      //
      // Gated on the clock still SELLING launches, not merely on status:
      // overtime keeps status "playing" while shoot() rejects every launch, and
      // payouts and congestion pricing still move this estimate across the
      // rungs. A warning about purchasing power the clock no longer honours is
      // a lie, and it would land on top of timeFinal.
      if (launches !== this.lastLaunchesSeen) {
        const was = this.lastLaunchesSeen;
        this.lastLaunchesSeen = launches;
        if (was > 1 && launches === 1 && g.status === "playing" && g.timeLeftMs > 0) {
          playFx("lastLaunch");
        }
      }
      // B7: the funds block joins the one urgency treatment at the same
      // threshold — the goal bar is the biggest funds surface on screen, and
      // it stayed serenely cyan while the number beside it flashed.
      this
        .hudEl(".pl-funds")
        ?.classList.toggle("pl-stat--danger", launches <= S.LOW_LAUNCH_WARN);
    }

    // The streak lesson uses the real R3 chain ladder even though its
    // objective gives the surrounding panel a Contract-shaped readout.
    if (this.lesson && this.lesson.reveal >= REVEAL.combo) {
      const tierIdx = g.pileTier ? g.level.pileTiers.indexOf(g.pileTier) : -1;
      const chainKey = `${g.combo}|${tierIdx}|${g.level.scorePerLine}|${g.fullChain ? 1 : 0}`;
      if (chainKey !== this.chainShown) {
        this.chainShown = chainKey;
        const chain = this.hudEl<HTMLElement>("#hud-chain");
        if (chain) {
          chain.outerHTML = S.chainLadderHTML(this.chainState(g));
          this.hudNodes.delete("#hud-chain");
        }
      }
    }

    // objectiveProgress reads whichever win condition this bay is running, so
    // the bar works for a Contract's line goal and a Deep Run's funds target
    // without the HUD needing to know which mode it's in.
    this.barFill("#hud-goal", Math.min(1, g.objectiveProgress));
    this.goalHeat(Math.min(1, g.objectiveProgress));
    // Aim-state ✕ (see screens.ts's .cancel-aim-btn): shown only mid-drag.
    // Also drives the tutorial's aim-through fade — see app.css's Aim-through
    // block, which is scoped to .hud--aiming[data-coach].
    this.hudEl("#hud")?.classList.toggle("hud--aiming", g.aiming);
    // A hold on ⏸ cannot outlive the button. Mid-drag the rail swaps the aim ✕
    // into the pause button's slot (app.css hides [data-action="pause"] under
    // .hud--aiming on coarse pointers), so a thumb that was holding ⏸ while a
    // second finger started a drag is now holding nothing — and letting that
    // count finish would restart the bay out from under a player who is aiming.
    // Bond Breaker's triggers stay put mid-drag, so this is the only hold that
    // can have its button pulled away.
    if (g.aiming && this.hold?.el.dataset.action === "pause") this.clearHold();
    // The LIVE gesture's ratio while a drag is in progress, the cannon's only
    // when there isn't one. They differ in exactly the case that matters: a tap
    // (or a sub-4px wobble) never reaches aimFromDrag, so the cannon still
    // holds the PREVIOUS shot's power — the meter would sit at 80% advertising
    // a launch the release is not going to make. Reading the gesture makes the
    // readout agree with the gate, and drops it to 0 the instant a finger lands.
    const liveRatio = this.input.liveDragRatio;
    const ratio = liveRatio ?? g.cannon.powerRatio;
    const powerPct = Math.round(ratio * 100);
    // The meter and its figure move together but not at the same resolution:
    // the fill carries the ratio to four places, the readout beside it rounds
    // to a whole percent. Both are guarded, so a drag that has stalled between
    // two percent stops still writes nothing.
    this.barFill("#hud-power", ratio);
    set("#hud-power-val", powerPct + "%");
    // Below the floor, mid-drag: the pull as it stands would be discarded as an
    // accidental touch. Shown WHILE the finger is down, which is the only time
    // it can still be acted on — the post-release cue is a consolation prize by
    // comparison. Scoped to a live drag so a freshly loaded cannon sitting at
    // its minimum doesn't wear a warning about a gesture nobody is making.
    this.hudEl("#hud-pwr")?.classList.toggle(
      "pl-pwr--weak", liveRatio !== null && liveRatio < MIN_FIRE_RATIO,
    );

    // RELOAD bar — same value the canvas draws as a ring around the muzzle
    // (render.ts's drawReloadRing). Two views of one number on purpose: the
    // ring is what you read mid-aim with your eyes on the cannon, this is what
    // you catch in peripheral vision while looking at the pile.
    //
    // ON A CONTRACT ONLY, now: the R3 readout spends a Deep Run's peripheral
    // vision on the chain ladder and the stat rail instead, and screens.ts
    // renders no `.pl-load` row there at all. The RATIO is still computed on
    // every bay, because the ready cue below is not a readout — it is the
    // haptic and the sound a player aiming at the pile is actually waiting for,
    // and the ring on the muzzle carries the picture.
    //
    // GATED RATHER THAN LEFT TO MISS. Both writes are already miss-safe —
    // hudEl remembers a null, barFill declines to cache one — but "safe" is not
    // "free": barFill still formats a fresh `scaleX(...)` string and takes two
    // Map lookups on every frame of every Deep Run bay, for an element that
    // provably cannot exist there. `linesBay` is the exact predicate hudOpts
    // builds the panel from, so this cannot drift out of step with the markup.
    //
    // THE ONE READOUT THAT REALLY DOES MOVE EVERY FRAME, and the reason the
    // fix here is a split rather than a throttle: measured over 600 frames of
    // live play, this fill's inline style changed on 563 of them (sim/hudperf).
    // As a `width` that was a layout re-solve of the panel at the frame rate;
    // as a scaleX on a promoted fill it is the compositor's problem, which is
    // where a smooth thing belongs.
    //
    // The 60ms width transition that used to smooth it is gone with the width.
    // A transition on a value rewritten every frame from a continuous source
    // was never a smoothing — it was 60ms of lag, retargeted before it could
    // finish — and the one thing it did change, the snap back to empty on a
    // launch, reads better instant.
    const reload = g.cannon.reloadRatio(performance.now());
    const ready = reload >= 1;
    if (this.linesBay(g) && !this.lesson) {
      this.barFill("#hud-load", reload);
      this.hudEl("#hud-load-row")?.classList.toggle("ready", ready);
    }
    // Audible AND felt, on the RISING edge only. syncHud runs every frame, so
    // testing `ready` alone would retrigger ~60x/sec for as long as the player
    // takes to aim — which, per the telemetry note in cannon.ts, is most of the
    // time. The haptic matters more than the sound here: the whole point of the
    // cue is that it reaches a player whose eyes are on the pile, and phones
    // get played muted. It is deliberately the lightest one in the game
    // (platform.ts's readyHaptic) precisely because it repeats every cycle.
    if (ready && !this.reloadWasReady) {
      playFx("reloadReady", { gain: 0.5 });
      void readyHaptic();
    }
    this.reloadWasReady = ready;

    // THE PRESS, ANTICIPATED. The bar reaching full advance is the beat the bay
    // is played on, so the cue has to PEAK there — which means starting it
    // COMPACTOR_CUE_LEAD_MS earlier, not firing it on arrival. Driven from here
    // rather than from a Game event for exactly that reason: the moment worth
    // announcing is a lead time ahead of the event, and the lead is a property
    // of the sample rather than of the machine, so it belongs on the audio side
    // of the seam.
    //
    // The estimate reads the bar's pace UNDER TODAY'S DRAG: rigid cargo slows
    // the travel by up to 3.88x (game.ts's rigidPressDrag), and arithmetic on
    // the undragged pace fired the cue seconds ahead of a labouring press —
    // finished before the bar arrived, which is not anticipation, it is a
    // sound about nothing. The drag read here is instantaneous, and it can
    // only LIGHTEN mid-stroke (bonds break under the press; none re-form), so
    // the residual error lands the cue a hair early. That is the right way to
    // be wrong: a hair ahead of the crush still reads as anticipation, where
    // late reads as a mistake.
    // THE WEATHER, as a level rather than an event. windMax 0 disables the
    // mechanic entirely (level.ts), and dividing by it would be the one reading
    // here that can produce NaN — so a bay with no wind is asked for silence
    // explicitly rather than arriving at it by arithmetic.
    //
    // The screen-change stop in syncMusic is NOT enough on its own, and the gap
    // is the overtime window. When the clock runs out the bay is over but it is
    // still SETTLING, and settling happens under state "playing" by design — so
    // syncHud keeps running, and the weather kept blowing under timeFinal for
    // the length of the piece. Reported from play as wind audible over the game
    // over. The clock and the status are the honest test of whether a bay can
    // still be played, so they gate it here rather than the screen doing it:
    // timeLeftMs is Infinity on an untimed bay (Contracts, attract), which is
    // never <= 0, so those are unaffected.
    if (g.status !== "playing" || g.timeLeftMs <= 0) stopWind();
    else setWind(g.level.windMax > 0 ? Math.abs(g.windNow) / g.level.windMax : 0);
    // …and as the banner's notch (screens.ts's windNotchHTML). The fill is a
    // signed scale about the centre tick — barFill's transform write, the
    // same one the PWR meter takes, so a windy bay costs the layout engine
    // nothing per frame. The status word only moves on a bay with no
    // stabiliser (a fitted one says STAB, statically); CALM within 5% of
    // zero, else nothing, and the text write is skipped when unchanged.
    if (g.level.windMax > 0) {
      const ratio = Math.max(-1, Math.min(1, g.windNow / g.level.windMax));
      this.barFill("#hud-wind-fill", ratio);
      // ...and the INK beside the scale, from the same magnitude. The scale
      // alone cannot carry strength: it scales the fill's paint, so a gradient
      // would squash rather than reveal and a breeze would render the red stop
      // (see app.css). windInk is screens.ts's, the one windNotchHTML mounted
      // with, so the first live frame agrees with the markup it is patching
      // instead of stepping to a different ramp. Rounded to whole percent
      // there, which is what makes the string-equality cache below hit at all
      // while the wind drifts.
      const ink = S.windInk(ratio);
      if (this.windInkLast !== ink) {
        this.windInkLast = ink;
        (this.hudEl("#hud-wind-fill") as HTMLElement | null)?.style.setProperty("--wind-ink", ink);
      }
      if (g.level.windAssist <= 0) set("#hud-wind-stat", Math.abs(ratio) < S.CALM_WIND ? "CALM" : "");
    }

    const comp = g.compactor;
    if (comp.dir === 1 && this.strokeCueHalf !== comp.halfCycles) {
      // The advance's own length, which is what the lead has to fit inside.
      // Measured across the whole ladder it runs 2222ms (bay 1, stock) down to
      // 1051ms (bay 10 with Press Hydraulics T3 AND three Sweep notches), so
      // today the lead always fits — by 141ms in the worst case. That margin is
      // thin enough that a balance change to compactorSpeed could eat it
      // silently, and the failure would be invisible: the cue would clamp to
      // the start of the advance and drift earlier and earlier as the press got
      // faster, with nothing to say so.
      //
      // So it is clamped HERE and the shortfall handed to the sample instead.
      // The cue is anchored to the crush at every speed by construction rather
      // than by a margin nobody re-measures.
      const strokeMs = (comp.cycleSteps / 2) * STEP_MS * g.rigidPressDrag;
      const lead = Math.min(COMPACTOR_CUE_LEAD_MS, strokeMs);
      const msToStop = (1 - comp.phase) * strokeMs;
      if (msToStop <= lead) {
        this.strokeCueHalf = comp.halfCycles;
        playCompactorStroke(COMPACTOR_CUE_LEAD_MS / lead);
      }
    }

    if (g.timeLeftMs !== Infinity) {
      // BUCKETED AT THE RESOLUTION IT IS READ AT. The clock moves every frame
      // and is displayed to the whole second, which is the third class in the
      // split over syncHud: 119 of every 120 frames at 120Hz have nothing to
      // say here. `set` would already have caught the duplicate — this catches
      // it one step earlier, before formatMMSS builds a string to be thrown
      // away. The bucket is formatMMSS's own arithmetic (components.ts: a ceil
      // over a floor at zero), copied rather than inferred so the two can
      // never disagree about which frame the readout turns over on.
      const sec = Math.max(0, Math.ceil(g.timeLeftMs / 1000));
      if (sec !== this.timeSecShown) {
        this.timeSecShown = sec;
        set("#hud-time", formatMMSS(g.timeLeftMs));
      }
      // TWO PREDICATES, NOT ONE. The COLOUR is a state: the chip has always
      // stayed red at zero and through overtime, because time-expired is the
      // most dangerous the clock ever gets, and a shared "low" predicate that
      // required positive time would snap the danger off at the exact moment it
      // peaks. The SOUND is a count: ticking only makes sense while there is a
      // count left to keep, so it gates on positive time ON TOP of the colour's
      // condition. The literal is now S.LOW_TIME_WARN_MS — same number, but the
      // colour and the cue must key off one threshold or they drift apart.
      const danger = g.timeLeftMs < S.LOW_TIME_WARN_MS;
      const ticking = danger && g.timeLeftMs > 0;
      const chip = this.hudEl("#hud-time-chip");
      chip?.classList.toggle("pl-stat--danger", danger);
      // THE ALARM, ONE RUNG EARLIER (R4). The Deep Run's clock is a headline
      // figure beside the funds now (screens.ts's `.pl-timebig`), and at that
      // size the last minute is a state worth colouring rather than a state
      // worth waiting out: `is-low` turns the figure and its mark danger-red
      // under S.CLOCK_ALARM_MS, and LOW_TIME_WARN_MS's own class keeps the
      // pulse and the tick for the last twenty seconds on top of it. Two rungs,
      // one colour, escalating by MOVEMENT — the same shape the launch price's
      // amber/red blink beside it uses.
      //
      // Free on a Contract, where `.pl-time` is a stacked column and app.css
      // scopes the `is-low` sizing rules to `.pl-timebig`: the class lands and
      // paints nothing, which is cheaper than a second predicate here that
      // would have to know which readout shape this bay rendered.
      chip?.classList.toggle("is-low", g.timeLeftMs < S.CLOCK_ALARM_MS);
      // THE TICK — the red pulse offered to the ear, on the BEAT rather than
      // per frame. syncHud runs every drawn frame, so the beat NUMBER changing
      // is the cue. It halves under FINAL_TIME_WARN_MS, which together with
      // playTimeTick's rate climb is the whole of the acceleration: one file,
      // no second "fast ticks" asset, exactly as one lineClear covers four.
      const final = g.timeLeftMs < S.FINAL_TIME_WARN_MS;
      const beat = ticking ? Math.ceil(g.timeLeftMs / (final ? 500 : 1000)) : -1;
      if (beat !== this.timeBeat) {
        if (ticking) playTimeTick(1 - g.timeLeftMs / S.LOW_TIME_WARN_MS, final);
        this.timeBeat = beat;
      }
    }

    // The transport's two-deep queue (canvas A5): the piece the cannon is
    // HOLDING at the muzzle end (a bomb tile while one is armed — that is
    // what the next trigger pull fires) and the piece coming AFTER it behind
    // (game.ts's beltPreview). The identity key gates the ~180ms load
    // animation separately from the render key: a rotate tap re-renders the
    // held tile at its new orientation but must not replay the arrival slide.
    const bp = g.beltPreview;
    const idKey = [
      g.cannon.currentType, g.bombArmed ? 1 : 0, g.cannon.currentMaterial,
      bp.type, bp.bomb ? 1 : 0, bp.empty ? 1 : 0, bp.hidden ? 1 : 0, bp.material,
      g.level.pieceSize,
    ].join(":");
    const nextKey = `${idKey}|${g.cannon.quarterTurns}:${bp.quarterTurns}`;
    if (this.lastNext !== nextKey) {
      const arrived = this.lastNextId !== idKey;
      // The transport, out loud — on `arrived`, which is the identity change
      // and NOT the render key, so a rotate tap that redraws the held tile does
      // not also clunk. Quiet and dull on purpose: it lands immediately behind
      // `shoot` on every launch, and anything brighter reads as a double-fire.
      // Guarded on the first frame of a bay, where lastNextId is empty and
      // every piece is technically "new".
      if (arrived && this.lastNextId !== "") playFx("crate", { gain: 0.3 });
      const next = this.hudEl<HTMLElement>("#hud-next");
      if (next) {
        next.innerHTML = bp.bomb
          ? beltBombHTML()
          : bp.empty
            ? ""
            : bp.hidden
              ? beltSealedHTML()
              : beltPieceHTML(bp.type, bp.quarterTurns, g.level.pieceSize, bp.material);
        next.classList.toggle("belt-piece--still", !arrived);
      }
      const held = this.hudEl<HTMLElement>("#hud-loaded");
      if (held) {
        held.innerHTML = g.bombArmed
          ? beltBombHTML()
          : beltPieceHTML(g.cannon.currentType, g.cannon.quarterTurns, g.level.pieceSize, g.cannon.currentMaterial);
        held.classList.toggle("belt-piece--still", !arrived);
      }
      // The transport LIGHTS UP in the colour of what it is bringing (see
      // app.css's --belt-c): chevrons, outfeed and the bed's inner wash all
      // read it. Set here rather than on its own timer so the colour changes
      // on exactly the frame the tile above it does — a belt glowing for a
      // shipment that already fired would be worse than no colour at all.
      // Same source as the tile's own cubes (theme.ts's shipmentColor), so
      // cryo reads cold and slag reads dead on the machine as well as the
      // cargo.
      //
      // A SEALED shipment lights the transport in the neutral wash, not its
      // cargo's colour. Every piece type has its own colour, so a belt glowing
      // orange for a sealed crate would name the L inside it and the Blackout
      // variant would be over — the crate would be a lid on a box with the
      // answer painted down the side of it.
      this.hudEl<HTMLElement>("#hud-belt")?.style.setProperty(
        "--belt-c",
        bp.bomb
          ? "var(--danger)"
          : bp.empty || bp.hidden
            ? "var(--text-faint)"
            : shipmentColor(bp.type, bp.material),
      );
      this.lastNext = nextKey;
      this.lastNextId = idKey;
    }
    // Each ABILITY has TWO triggers on screen at once when drafted — the plant
    // chip and the touch-rail button (see screens.ts's hudHTML) — kept in sync
    // together via shared classes instead of hardcoded ids per trigger.
    this.syncAbility("bond", g.bondCharges, false);
    this.syncAbility("demo", g.bombCharges, g.bombArmed);
    // Never armed: the lance fires on the tap rather than riding the next
    // launch, so it has no armed state for a trigger to reflect.
    this.syncAbility("thaw", g.thawCharges, false);

    if (this.tutorialStep !== null) this.syncCoach(g);
  }

  /** Sync one ability's pair of triggers: disable both at zero charges, write
   *  the live count into both badges, and mark both `armed` when the ability is
   *  currently armed (only Demolition Charges use that — the armed state is what
   *  tells the player their next launch will fire a bomb, and it has to be
   *  unmistakable since it changes what the trigger pull does).
   *
   *  GUARDED ON THE WHOLE STATE, before the selectors run. hudEl's cache does
   *  not reach here — an ability has TWO triggers on screen at once (the plant
   *  chip and the rail button) and either can be absent — so this ran six live
   *  querySelectorAll calls per frame across the three abilities, plus a text
   *  write per badge, to re-state a count that changes when a charge is spent.
   *  One string compare answers all of it, and a charge count with an armed
   *  flag is small enough to be that string. Dropped in forgetHudCache with
   *  everything else, so a remounted rail is repainted on its first frame. */
  private syncAbility(name: string, charges: number, armed: boolean): void {
    const state = `${charges}:${armed ? 1 : 0}`;
    if (this.abilityShown.get(name) === state) return;
    this.abilityShown.set(name, state);
    this.overlay.querySelectorAll<HTMLButtonElement>(`.${name}-trigger`).forEach((b) => {
      b.disabled = charges <= 0 && !armed;
      b.classList.toggle("armed", armed);
    });
    this.overlay.querySelectorAll(`.${name}-trigger__count`).forEach((c) => {
      c.textContent = String(charges);
    });
  }

  // ---------------- events ----------------
  // The error notice is outside the inert app; let its Retry button receive
  // native keyboard input while keeping global gameplay/menu shortcuts idle.
  private onGlobalKey = (e: KeyboardEvent): void => {
    if (this.saveQuiesced) return;
    // A live keyboard rebind capture eats the next keypress whole (Escape
    // cancels rather than binding — a pause key you can't type would strand
    // the player).
    if (this.state === "controls" && this.controlsTab === "keyboard" && this.rebinding) {
      // ⌘S IS NOT A BINDING (bindings.ts's isShortcutChord). Capture read
      // `e.key` alone, so holding a modifier bound the letter under it — and
      // the modifier's OWN keydown ("Meta", "Control") bound the modifier, a
      // key nothing can ever press on its own afterwards. Left for the shell
      // with the row still capturing: the player's next unmodified press is
      // the one they meant, and Escape still cancels.
      if (isShortcutChord(e)) return;
      e.preventDefault();
      if (e.key !== "Escape") setKeyBinding(this.rebinding, e.key);
      this.rebinding = null;
      this.renderOverlay();
      return;
    }
    // The profile follows the HARDWARE, so a chord still says "this player is
    // on a keyboard" — but nothing below may act on it (isShortcutChord). The
    // pause keys are P and Escape and the sandbox key is ~; none is ever typed
    // with a modifier, and without this ⌥Escape and ⌘~ (macOS window cycling)
    // paused the bay from behind whatever window the player switched to. The
    // shell's OWN combos are untouched by construction: ⌃⌘F reaches this
    // handler only after the shell has already acted on it, and there is
    // nothing here that wanted it (bindings.ts's fullscreenKeys are labels,
    // not a route).
    this.setProfile("keyboard");
    // …AND THIS PLAYER IS NOW DRIVING WITH IT, which is what earns their
    // screens a landed focus (landsFocus). Set before the chord bail below:
    // ⌘S is not a binding and must not pause anything, but it is still a
    // human at a keyboard, and the ring they get on the next screen is the
    // one thing they will want after it.
    this.keyDriven = true;
    // THE AUTOREPEAT GUARD (keyLandedFocus). A held Enter repeats at the OS
    // rate, activation is the browser's, and a render now hands the next
    // screen's primary a focus ring under the same finger — so one long press
    // on Play could walk the front door, the hub and whatever the hub's
    // primary opens. A REPEAT that arrives on focus this app placed is
    // swallowed whole, preventDefault included (that is what cancels the
    // browser's own click on a focused button); any genuine second press
    // clears the latch on its way through, because a non-repeat keydown is by
    // definition a finger that lifted.
    if (e.repeat && this.keyLandedFocus) { e.preventDefault(); return; }
    if (!e.repeat) this.keyLandedFocus = false;
    if (isShortcutChord(e)) return;
    // The pause binding from the rebindable table (P by default), OR the
    // Escape alias — bindings.ts's isPauseKey, which is what the pause card
    // and the Controls screen render from, so the keys that pause and the
    // keys that say they pause cannot drift apart. In fullscreen Escape does
    // not arrive here at all (the browser or the desktop shell keeps it); that
    // path pauses through onFullscreenChange instead.
    if (isPauseKey(e.key)) {
      if (this.state === "playing") this.pause();
      else if (this.state === "paused") this.resume();
    }
    // D12: OUTSIDE A RUN, ESCAPE IS THE KEYBOARD'S B — it clicks whatever
    // padBackTarget names for this screen (clickBackTarget), so the pad and
    // the keyboard leave a screen by the same door.
    //
    // BARRED FROM `playing` AND `paused`, which is where Escape already has a
    // job: it is the pause alias (bindings.ts's isPauseKey), handled directly
    // above, and on the pause card B's own answer is Resume anyway. The bar is
    // on the two states a run occupies rather than on a key compare, because a
    // player who rebound some other action onto Escape has made it that
    // action's key and the branch above is what decides whether it still
    // pauses at all.
    if (e.key === "Escape" && this.state !== "playing" && this.state !== "paused"
      && this.clickBackTarget()) {
      e.preventDefault();
    }
    // Keyboard shortcut into the sandbox from anywhere, for iterating on it
    // under `vite dev` without walking back to the menu each time.
    if (this.sandboxOpen() && e.key === "~") this.setState("sandbox");
  };

  private onKeydown = (e: KeyboardEvent): void => {
    const t = e.target as HTMLElement;
    if ((e.key === "Enter" || e.key === " ") && t.getAttribute("role") === "switch") {
      e.preventDefault();
      t.click();
    }
    // ENTER SUBMITS THE ONE TEXT FIELD IN THE GAME. A single-field form where
    // the return key does nothing reads as broken, and this one reads that way
    // at the worst moment — the player has just typed their name onto a board.
    // Routed through the button's own click rather than through onSubmitScore
    // directly, which is padnav's rule for every activation in the app
    // ("activation is el.click()"): the feedback sound, the disabled state and
    // the one-shot guard all live on that path and none of them have to be
    // remembered here.
    if (e.key === "Enter" && t.id === "name-input") {
      e.preventDefault();
      this.overlay.querySelector<HTMLElement>('[data-action="submit-score"]')?.click();
    }
  };

  /** Where B (PAD_BACK) lands per screen — each entry is the screen's OWN
   *  back/close control, clicked rather than re-implemented, so backing out
   *  by pad runs the exact handler (and cleanup — "menu" clears the contract
   *  and the drill) the on-screen button runs. Screens with no entry have no
   *  back by design: the drafts and the refit are the run's mandatory
   *  commitment screens, and the end modals are an explicit choice between
   *  exits — a B that picked one for the player would be a decision, not a
   *  dismissal. */
  private padBackTarget(): string | null {
    switch (this.state) {
      case "paused": return '[data-action="resume"]';
      // The seal notice DOES have a back, unlike the end modals above: it is
      // not a choice between exits, it is one action being priced, and the
      // reversible answer is the one B should give.
      case "seal-break": return '[data-action="seal-break-back"]';
      // Controls goes back through whichever door opened it (controlsBack).
      case "controls": return `[data-action="${this.controlsBack}"]`;
      case "account": return '[data-action="settings"]';
      // The preview sheet HAS a back, and it is the reversible half of a pair
      // rather than a choice between exits: "Not now" changes nothing and the
      // primary spends money, so B and Escape give the one that spends nothing.
      case "preview": return '[data-action="preview-back"]';
      // Like the seal notice, and for the identical reason: the deletion panel
      // is one action being priced, not a choice between exits, so B gives the
      // reversible answer rather than dismissing the question.
      case "account-delete": return '[data-action="account-delete-back"]';
      // The front door's own sub-screens go back to it.
      case "settings": case "howto":
        return '[data-action="menu"]';
      // The tutorial offer's reversible answer is Skip — it changes nothing the
      // player has to undo and drops them where Play was taking them anyway.
      case "tutorial-offer":
        return '[data-action="offer-skip"]';
      // The hub's sub-screens go back to the hub, and the hub goes back to the
      // front door.
      case "tiers":
        return '[data-action="menu"]';
      case "workshop": case "contracts":
      case "leaderboard": case "sandbox":
        return '[data-action="tiers"]';
      case "ws-short":
        return '[data-action="ws-short-close"]';
      default: return null;
    }
  }

  /** D12: BACK OUT, THROUGH THE SCREEN'S OWN CONTROL.
   *
   *  The pad has had this since padBackTarget existed and the keyboard had
   *  nothing: Escape paused a run and did nothing anywhere else, so on
   *  Settings, Controls, the Workshop, Contracts, the guide, the leaderboard,
   *  the account screen and both notices, the one key every player reaches for
   *  to leave a screen left them hunting for the ✕ with a mouse.
   *
   *  ONE HELPER RATHER THAN A SECOND TABLE, which is the whole point: B and
   *  Escape now come through the same door, so they cannot drift into backing
   *  out of different things — and both run the on-screen button's own handler
   *  (and its cleanup: "menu" clears the contract and the drill) rather than a
   *  re-implementation of it. Returns whether there was anything to press. */
  private clickBackTarget(): boolean {
    const sel = this.padBackTarget();
    const el = sel ? this.overlay.querySelector<HTMLElement>(sel) : null;
    if (el) el.click();
    return el !== null;
  }

  /** The pad's UI layer (ui/padnav.ts): D-pad or stick flicks move focus, A
   *  activates, B backs out, and Select/Back/View opens Controls from any
   *  menu with a door back to it. Runs for every press edge the poller sees
   *  (before its playing gate), so the playing arm has to be explicit about
   *  the one press it owns — B dismissing the coach card — and refuse the
   *  rest back to the game.
   *
   *  Activation is el.click(), deliberately: it is the keyboard-activation
   *  path onClick already handles (detail 0, no pointerType), feedback sound
   *  included, so a pad press and an Enter press are indistinguishable to
   *  every screen — including the draft's focus-restoring re-render, which is
   *  what lets pad selection survive a card toggle. */
  private onPadUiButton(button: number): boolean {
    if (this.saveQuiesced) return true;
    // A PAD PRESS EDGE IS A RELEASE, for the arm machine's purposes. The pad
    // emits no release event of its own (the Gamepad API is a state snapshot),
    // so an armed Quit would sit waiting for a keyup or a pointerup that a pad
    // player is never going to produce. What it does emit is EDGES, and only
    // edges: game/gamepad.ts arms autorepeat for directions and nothing else,
    // precisely so a held confirm cannot fire its screen twice. So every press
    // that reaches here is already a distinct one, which is the fact the
    // machine is trying to establish — see ui/padnav.ts's armRelease.
    this.quitArm = armRelease(this.quitArm);
    // The press that flipped the profile to gamepad already did its job —
    // landing focus (see setProfile, which stamped padWokeAt in this same
    // poll tick). Consuming it here is what keeps "wake the pad" and "press
    // the focused button" two presses on every screen where a button is an
    // irreversible act. Gameplay is exempt: waking the pad by firing is a
    // fire. The window is a couple of frames — long enough to cover the tick
    // that stamped it, far too short to reach a human's second press.
    if (performance.now() - this.padWokeAt < PAD_WAKE_MS && this.state !== "playing") {
      return true;
    }
    // THE DIAL-COLLAPSE HOLD IS DEAD AIR for a pad, deliberately. The bay is
    // over and the buttons that should answer a press are still a string
    // (mountEndScrim) — while padNavRoot, finding no `.modal-scrim`, falls
    // back to the whole overlay, which right now is the dead bay's HUD. That
    // is precisely the covered-control hazard padNavRoot's own note describes,
    // arriving from the other side: not a live scrim with the rail hidden
    // beneath it, but a rail with its scrim not yet arrived. Without this an A
    // press in the hold toggles fullscreen (pointer-events: none stops
    // fingers, not synthesised clicks), and a D-pad nudge walks the ring onto
    // a bay that no longer exists.
    //
    // CONSUMED rather than passed through: the states that can hold are all
    // out-of-play, so there is no gameplay meaning to fall back to, and
    // swallowing the press keeps this beat inert rather than half-live. Nor is
    // it queued for replay when the modal lands — a press aimed at a screen
    // that was not on yet would arrive as a press on the run-end modal's
    // primary action, which is how a loss screen dismisses itself before the
    // player has read a word of it. The same argument the pad-wake window
    // above makes about the press that woke the pad.
    if (this.endScrimTimer !== null) return true;
    if (this.state === "playing") {
      // The card is the one UI control alive during play, and every face
      // button is spoken for except B — so B is the card's button, and the
      // card labels it (coachHTML / lessonCardHTML's pad chip). Without this a
      // pad-only player reaches a card they cannot dismiss and the bay is
      // unplayable from that point on.
      //
      // BOTH DECKS, one selector. The old coach's card and a Flight School
      // lesson's render the same `.coach__btn`, and each renders exactly ONE of
      // them — which is the invariant that lets this stay a single route. A
      // card with two buttons would make this press ambiguous, which is why
      // leaving the ladder is the pause modal's job and not a second button
      // here (see screens.ts's lessonCardHTML).
      const carded = this.tutorialStep !== null
        || (this.lesson !== null && this.lessonCard !== null);
      if (button === PAD_BACK && carded) {
        this.overlay.querySelector<HTMLElement>(".coach__btn")?.click();
        return true;
      }
      return false;
    }
    // The bay-clear celebration's whole surface is one tap-through div —
    // nothing focusable, so confirm skips it directly, as a tap would.
    if (this.state === "bayclear" && button === PAD_CONFIRM) {
      this.overlay.querySelector<HTMLElement>('[data-action="skip-bayclear"]')?.click();
      return true;
    }
    // A CONFIRM ENDS THE UNLOCK CEREMONY, exactly as a tap on the celebrated
    // floor does — and this is the pad's ONLY route to it. The tier-unlock ride
    // is drawn OVER a live menu whose primary action is Play, so focusInitial
    // parks the pad on Play and the general confirm route below (el.click) would
    // launch a run rather than clear the banner. A pointer dismisses the ride by
    // touching the floor (pickTier's dismissal-only branch); without this a
    // pad-only player — a Steam Deck, where controller parity is a Verified
    // requirement — was stranded on the banner, unable to continue the tutorial.
    //
    // Reuses pickTier against the parked floor rather than a hand-rolled
    // teardown, so pointer and pad end the ceremony through ONE path and cannot
    // drift. The car is parked at the celebrated floor (towerState().selected)
    // with towerTravel null for the whole ride (armUnlockCelebration never sets
    // it, and setState clears it on the way into the menu), so pickTier takes its
    // dismissal-only branch: it ends the ride, plays the click, runs no travel.
    // `celebrating` is only ever true on the menu (armUnlockCelebration /
    // endUnlockCelebration bracket it), so no state guard is needed — mirroring
    // the bayclear tap-through case above.
    if (this.celebrating && button === PAD_CONFIRM) {
      this.pickTier(this.towerState().selected);
      return true;
    }
    // THE CONTROLS SHORTCUT (button 8 — Select/Back/View, "…" on a Deck).
    // Consulted before focus movement so it cannot be shadowed by a screen's
    // own controls, and after the wake window so the press that woke the pad
    // still spends itself landing focus rather than teleporting the player to
    // a settings screen they never asked for. A rebind capture upstream still
    // wins outright (the poller consults onCapture first), so rebinding an
    // action ONTO button 8 is still possible — it just cannot be reached from
    // a menu afterwards, which is the trade the fixed nav buttons exist to
    // make.
    if (button === PAD_CONTROLS) {
      const door = PAD_CONTROLS_DOORS[this.state];
      if (!door) return false;
      this.controlsBack = door;
      this.setState("controls");
      return true;
    }
    const root = this.padNavRoot();
    const dir = PAD_NAV[button];
    if (dir) return moveFocus(root, dir);
    if (button === PAD_CONFIRM) {
      const el = document.activeElement as HTMLElement | null;
      if (el && root.contains(el)) {
        el.click();
        return true;
      }
      // Nothing focused yet: the first A lands focus (on the primary), so
      // the player sees what the next A will do rather than firing blind.
      return focusInitial(root);
    }
    // D12: shared with the keyboard's Escape — see clickBackTarget.
    if (button === PAD_BACK) return this.clickBackTarget();
    return false;
  }

  private onClick = (e: MouseEvent): void => {
    if (this.saveQuiesced) return;
    const el = (e.target as HTMLElement).closest<HTMLElement>("[data-action],[data-game],[data-toggle]");
    if (!el) return;
    // THE DEAD BAY ANSWERS NOTHING, for the pointer as it already does for the
    // pad (onPadUiButton's identical guard). setState drops the overlay's
    // pointer-events for the length of the run-end hold and says so in a
    // comment — but `.side-rail .icon-btn` opts back IN (app.css), which is
    // what makes the rail's buttons clickable through a `none` overlay in the
    // first place, so the inline style never reached them. The ability
    // triggers and ⏸ were dead anyway (onGameAction and pause both test
    // state), which left exactly one live control on a bay that had already
    // ended: the rail's fullscreen toggle, re-solving the whole layout
    // underneath the dial collapse the hold exists to let finish.
    //
    // CONSUMED, NOT DEFERRED, for the pad guard's own reason: the buttons that
    // should answer a press here have not mounted yet, and queueing one for
    // replay would land it on the run-end modal's primary action — a loss
    // screen dismissing itself before the player has read a word of it.
    if (this.endScrimTimer !== null) return;

    const toggle = el.getAttribute("data-toggle");
    if (toggle) { this.onToggle(toggle, el); return; }

    const gameAct = el.getAttribute("data-game");
    if (gameAct) {
      // Pointer taps already acted on pointerdown (see onGamePointerDown); only
      // keyboard activation may act again here.
      //
      // `detail === 0` alone was NOT that test. The click a browser synthesizes
      // after a TOUCH tap also carries detail 0 (verified in Chromium: the tap
      // produces `pointerdown pointerType=touch` then `click pointerType=touch,
      // detail 0`), so every rail press on a phone ran its action twice — one
      // tap on ⟲ turned the piece 180°, not 90°. What separates the two is
      // `pointerType`: a real keyboard activation has none. Mouse clicks carry
      // "mouse" and detail 1, and are excluded either way.
      if (e.detail === 0 && !(e as PointerEvent).pointerType) this.onGameAction(gameAct);
      return;
    }

    const action = el.getAttribute("data-action");
    if (!action) return;
    // A completed hold on ⏸ already restarted the bay; the click that follows
    // its release must not also pause. Usually there is no such click — the
    // restart re-rendered the overlay and the pressed button is gone, so the
    // browser has nothing to dispatch to — which is exactly why this is a
    // window and not a flag (see holdFiredAt).
    if (action === "pause" && performance.now() - this.holdFiredAt < HOLD_CLICK_MS) {
      this.holdFiredAt = 0;
      return;
    }
    // Pointer presses already got their haptic and sound at pointerdown
    // (pressFeedback); only a keyboard activation — a click with no pointer
    // behind it, the same test as the data-game branch above — sounds here.
    // Primary buttons blip, everything else ticks: the committing action
    // (play, buy, undock, confirm) says so to the ear as well as the eye, and
    // the variant class is the rule, so a new screen gets the right sound by
    // styling its buttons honestly.
    //
    // ONE pointer press is deferred to here: a touch press inside a scroller,
    // whose pointerdown may be the start of a scroll rather than a press, so
    // pressFeedback holds its tongue and the genuine tap's click pays instead
    // (a touch tap's click carries pointerType "touch", detail 0 — see the
    // data-game comment above). `deferred` must be the SAME predicate
    // pressFeedback skips on, or a tap in a scroller goes silent or blips
    // twice.
    const deferred = (e as PointerEvent).pointerType === "touch" && inScroller(el);
    if ((e.detail === 0 && !(e as PointerEvent).pointerType) || deferred) {
      this.actionFeedback(el);
    }
    // PRESSING A BADGED CONTROL ACKNOWLEDGES THE BADGE (meta.ts's ackNextStep),
    // in ONE place, ahead of every handler, so no control that grows a mino
    // later can forget to put it out. Asked of the DOM rather than of a list
    // of actions for the same reason: the screens decide what carries the
    // badge (the mino inside the button, or the `btn--next` face the front
    // door's "Start here" Play and the older badges wear), and this reads that
    // decision back instead of keeping a second copy of it. The write is
    // idempotent, so a press on an already-acknowledged badge costs a save and
    // nothing else — and it lands BEFORE the handler because several of them
    // re-render the hub, which is exactly where the badge would otherwise be
    // drawn lit one more time. The third test is for a mino pinned to a hub
    // CARD rather than to the button inside it (the run card's Play): pressing
    // the card's control is pressing through the badge either way.
    const badged = el.classList.contains("btn--next")
      || el.querySelector(".alert-mino, .next-badge") !== null
      || el.closest(".tierhub__card")?.querySelector(".alert-mino") != null;
    if (badged) {
      this.meta = ackNextStep(this.meta);
      this.meta = saveMeta(this.meta);
    }
    switch (action) {
      // The primary button flies the parked floor — and on the roof, "flying
      // it" is opening the level select, because Tier S is the one floor that
      // has to be configured before it can deal a bay. Routed here rather than
      // by giving the button a second data-action, so there is exactly one
      // place that decides what the primary action means and it reads the same
      // tower state the button was rendered from. sandboxOpen is re-checked
      // because a floor selected before Settings closed the mode must not still
      // open it (screens.ts's tierOpen is the other half of the same gate).
      case "play": {
        // THE BOARD BEING READ IS THE FLOOR TO FLY (F10f). The leaderboard's
        // Play carries the tab's own tier; every other caller of this action
        // carries none and flies the parked floor, exactly as before.
        //
        // It PARKS the car rather than launching around it, so the tower agrees
        // with what just happened the next time the player sees it — and it
        // asks the same two questions pickTier asks: tierOpen first, and then,
        // for a floor the ladder has earned but the entitlement has not, the
        // offer instead of the refusal (gated on the store being configured, or
        // presentPaywall answers the tap with silence). A floor that is neither
        // open nor purchasable falls through to the parked one, which is what
        // this button did for every board before it carried a tier at all.
        const asked = Number(el.getAttribute("data-tier"));
        if (Number.isFinite(asked)) {
          const state = this.towerState();
          if (S.tierOpen(state, asked)) {
            this.pickedTier = asked;
            this.pickedAtMark = this.meta.mark;
          } else if (asked > FREE_TIER_LIMIT && asked <= MARK_COUNT && !this.fullGame()
            && S.tierOpen({ ...state, fullGame: true }, asked) && purchasesReady()) {
            // The same offer the tower floor makes (offerFullGame): the sheet
            // says what the entitlement opens before the store says a price.
            this.offerFullGame();
            break;
          }
        }
        const floor = this.towerState().selected;
        if (floor === S.SANDBOX_TIER) {
          if (this.sandboxOpen()) this.setState("sandbox");
        } else if (floor === S.LICENCE_TIER) {
          // THE LOBBY FLIES THE NEXT FLIGHT THE LADDER OWES, not lesson 1 —
          // the ladder is a sequence, and a button that restarted it every time
          // would make the ground floor the one floor you cannot make progress
          // on. Two of the twelve rungs are not bays, and on those this button
          // is rendered disabled (screens.ts's menuScreen); the null guard is
          // what makes that a property of the code rather than of the markup.
          const flight = this.nextFlightIndex();
          if (flight === GRADUATION_FLIGHT) this.startGraduation();
          else if (flight !== null) this.startLesson(flight);
        } else this.startGame();
        break;
      }
      // A floor of the tier tower. Never re-renders the menu: the overlay's
      // innerHTML is rewritten wholesale by renderOverlay, which would tear
      // down the attract demo's canvas (see syncAttract) and restart the car's
      // CSS transition from wherever it had got to. So the shaft, the floors
      // and the Deep Run button are edited in place.
      case "pick-tier": {
        const tier = Number(el.getAttribute("data-tier"));
        if (Number.isFinite(tier)) this.pickTier(tier);
        break;
      }
      // ONE RUNG OF THE LICENCE TRACK (screens.ts's licencePanelHTML). The
      // panel's pips have always looked like a picker; they are one now, which
      // is what makes "re-fly any lesson" — printed on two surfaces — true. The
      // markup only emits a button for a rung the player has reached, and this
      // clamps again on the way through: a hand-edited DOM cannot skip the
      // ladder.
      case "pick-lesson":
      case "pick-exam": {
        const idx = Number(el.getAttribute("data-lesson"));
        if (!Number.isFinite(idx)) break;
        // THE GATE IS THE LADDER'S OWN, asked again on the way through: the
        // markup only emits a button for a rung the player has reached, and a
        // hand-edited DOM must not be able to skip one. It is the RUNG that is
        // consulted rather than `licence` alone, because the two shop steps sit
        // between lesson 4 and lesson 5 — a bare count would let a player who
        // has cleared the basics fly lesson 5 without ever opening the shop the
        // ladder puts in front of it.
        const rung = schoolLadder(this.meta).find((s) => s.flight === idx);
        if (!rung?.open) break;
        if (idx === GRADUATION_FLIGHT) this.startGraduation();
        else this.startLesson(idx);
        break;
      }
      // The Tier S gesture. Never re-renders on a partial streak — see
      // onBeaconTap.
      case "tower-beacon": this.onBeaconTap(el); break;
      case "howto": this.setState("howto"); break;
      // THE GUIDE. Both selections live on the app (see guideChapter), so
      // switching chapters keeps the pane and the highlighted row in step and
      // a drill can return to the row it was launched from.
      case "guide-chapter": {
        const id = el.getAttribute("data-chapter") as ChapterId | null;
        const topics = id ? topicsIn(id, markUnlocked(this.meta)) : [];
        if (topics.length) {
          this.guideChapter = id!;
          // Land on the chapter's first topic rather than on nothing: an empty
          // pane beside a full index reads as a broken screen, and the first
          // row of a chapter is written to be its introduction.
          this.guideTopic = topics[0].id;
          this.renderOverlay();
        }
        break;
      }
      case "guide-topic": {
        const id = el.getAttribute("data-topic");
        if (id && topicById(id, markUnlocked(this.meta))) {
          this.guideTopic = id;
          // The Workshop's purchase bug in its other clothes: the INDEX
          // (#guide-list) is the same list of the same chapter's topics before
          // and after this tap, so rebuilding it must not throw the reader
          // back to its first row — the topic they just chose is the one
          // furthest from the top. The chapter switch above keeps the plain
          // render for the opposite reason: that list is a DIFFERENT chapter's
          // topics, and a new list is read from its beginning.
          this.renderKeepingScroll();
        }
        break;
      }
      // Launch a drill. Gated here as well as rendered gated, so the state is
      // unreachable even if some other path ever emits the action — the same
      // belt-and-braces the sandbox entry uses, and for the same reason: a
      // material bay two tiers before the ship can answer it teaches the
      // wrong lesson.
      case "drill": {
        const t = topicById(el.getAttribute("data-topic") ?? "", markUnlocked(this.meta));
        if (t && drillUnlocked(t, this.meta)) this.startDrill(t);
        break;
      }
      case "drill-retry":
        if (this.drill) this.startDrill(this.drill);
        break;
      case "drill-exit":
        this.drill = null;
        // BACK TO WHERE THE DRILL WAS OFFERED FROM. Every drill but one is
        // launched from the guide and goes back to it. The exception is the
        // one the WORKSHOP offers the moment a system is installed
        // (onBuyInstall's sys-drill-offer), and mid-school that is a rung of
        // Flight School — returning a player to How to Play from there drops
        // them two screens away from the lesson the ladder is asking for, on
        // the one journey this branch exists to keep unbroken. The Workshop
        // now carries the way on (screens.ts's "Continue Flight School →"), so
        // going back to it IS the way on.
        this.setState(this.drillFromShop ? "workshop" : "howto");
        this.drillFromShop = false;
        break;
      // ONE DOOR INTO THE TEACHING, and it is Flight School (game/school.ts).
      // This used to clear seenTutorial and start a coached Deep Run, which is
      // the system the ladder replaces — leaving both reachable would be two
      // tutorials for one player to choose between, and the coached bay is the
      // weaker of them: a randomly dealt bay 1 with four cards over it.
      //
      // FROM LESSON 1, unlike the primary's own route (which resumes where the
      // licence left off). Reaching for the tutorial by name is a request to be
      // taught from the beginning, and a licensed player pressing it wants the
      // first lesson rather than the last one they happened to fly.
      case "tutorial":
        this.startLesson(0);
        break;
      case "coach-done":
      case "coach-skip":
        // ONE BUTTON, TWO DECKS. The lesson's card and the old coach's card
        // render the same `.coach__btn` — which is what lets the pad's B reach
        // either without a second route (see onPadUiButton) — so the action
        // asks which deck is actually up rather than which button was pressed.
        if (this.lesson && this.lessonCard !== null) this.lessonAdvance();
        else this.finishTutorial();
        break;
      case "sys-drill-go": {
        const track = this.drillOffer;
        this.drillOffer = null;
        // Remembered so the drill's own exit can hand the player back to the
        // shop rather than to the guide — see `drill-exit`.
        this.drillFromShop = true;
        // Through the guide's own topic, so the practice bay is the same bay
        // How to Play flies and its result card can point back at the paragraph
        // that describes the system.
        const topic = track ? topicById(`sys-${track}`, markUnlocked(this.meta)) : undefined;
        if (topic?.drill) this.startDrill(topic);
        else this.setState("workshop");
        break;
      }
      case "draft-intro-done":
        if (!this.meta.seenDraft) {
          this.meta = { ...this.meta, seenDraft: true };
          this.meta = saveMeta(this.meta);
        }
        this.renderOverlay();
        break;
      case "refit-intro-done":
        if (!this.meta.seenRefit) {
          this.meta = { ...this.meta, seenRefit: true };
          this.meta = saveMeta(this.meta);
        }
        this.renderOverlay();
        break;
      case "contracts-intro-done":
        if (!this.meta.seenContractBoard) {
          this.meta = { ...this.meta, seenContractBoard: true };
          this.meta = saveMeta(this.meta);
        }
        // Re-render rather than removing the scrim by hand: the board behind it
        // is already correct, and re-rendering is what drops the modal AND
        // hands pad focus back to the board (padNavRoot scopes to the scrim
        // while one exists).
        this.setState("contracts");
        this.renderOverlay();
        break;
      case "sys-drill-skip":
        this.drillOffer = null;
        this.drillFromShop = false;
        // The shelf they were still shopping on — and, mid-school, the screen
        // that now carries the way back onto the ladder.
        this.setState("workshop");
        break;
      case "lesson-next": {
        // THROUGH THE LADDER, not through `index + 1`. Rungs 5 and 6 sit
        // between lesson 4 and lesson 5, so the bay after a lesson is not
        // always a bay — the card only offers this button when it is (its
        // primary becomes the shop's own door otherwise), and asking the ladder
        // here is what makes that a property of the code rather than of the
        // markup. Clamped to the last flight, so the top rung cannot walk off
        // the end.
        // THE BAY JUST FLOWN IS PASSED IN, which is what makes this button
        // work on a graduated save — see nextFlightIndex. Mid-school an undone
        // rung still wins, so the two gates keep their place in front of
        // lesson 5.
        const flight = this.nextFlightIndex(this.lessonIndex);
        if (flight === GRADUATION_FLIGHT) this.startGraduation();
        else if (flight !== null) this.startLesson(flight);
        break;
      }
      case "lesson-retry":
        this.startLesson(this.lessonIndex);
        break;
      case "lesson-exit": this.leaveSchool(); break;
      case "settings": this.setState("settings"); break;
      case "account": this.setState("account"); break;
      case "account-google": void this.onAccountSignIn("google"); break;
      case "account-apple": void this.onAccountSignIn("apple"); break;
      case "account-signout": void this.onAccountSignOut(); break;
      // F6: the retry the "Sign-in couldn't start" face offers.
      case "account-retry": void this.onAccountRetry(); break;
      // Three doors now, not one: the account screen's button opens the
      // notice, and the notice's own two buttons answer it (screens.ts's
      // accountDeleteModal). The same split seal-break-go/seal-break-back use.
      case "account-delete": this.requestAccountDelete(); break;
      case "account-delete-go": this.onAccountDeleteAnswer(true); break;
      case "account-delete-back": this.onAccountDeleteAnswer(false); break;
      // Two CLICKABLE doors into Controls — Settings and the guide's Controls
      // row — and the screen goes back through whichever one was used.
      // Remembered here rather than inferred from history: the screen
      // re-renders on every tab and every rebind, and a back target that
      // changed under the player mid rebind would be worse than no memory at
      // all. The pad's fixed Controls button writes the same field from a
      // wider set of doors (PAD_CONTROLS_DOORS, onPadUiButton).
      case "controls":
        this.controlsBack = this.state === "howto" ? "howto" : "settings";
        this.setState("controls");
        break;
      case "controls-tab": {
        const tab = el.getAttribute("data-tab");
        if (tab === "touch" || tab === "keyboard" || tab === "gamepad") {
          this.controlsTab = tab;
          this.rebinding = null;
          this.renderOverlay();
        }
        break;
      }
      // Toggle a rebind capture on/off for one action row. The capture itself
      // lands in onGlobalKey (keyboard) or the gamepad poller's onCapture.
      case "rebind": {
        const bind = el.getAttribute("data-bind") as BindableAction | null;
        this.rebinding = bind && this.rebinding !== bind ? bind : null;
        this.renderOverlay();
        break;
      }
      case "controls-reset":
        if (this.controlsTab === "keyboard") resetKeyBindings();
        else if (this.controlsTab === "gamepad") resetPadBindings();
        this.rebinding = null;
        this.renderOverlay();
        break;
      case "leaderboard":
        this.openBoard(this.runBoard());
        this.setState("leaderboard");
        break;
      // A leaderboard tab. Re-renders from the cache immediately and refreshes
      // behind it, so switching boards is instant on a board already fetched
      // and never shows the OTHER board's rows while the fetch is in flight.
      case "lb-board": {
        const board = Number(el.getAttribute("data-board"));
        if (board === BOARD_SANDBOX || board === BOARD_SKYDECK || isLadderBoard(board)) {
          this.openBoard(board);
          this.renderOverlay();
        }
        break;
      }
      case "workshop": this.setState("workshop"); break;
      // THE BOARD SCREEN IS THE SKYDECK'S AND THE SCHOOL'S. A tier's Contracts
      // are on the hub's rail, and the standalone board they used to open is
      // retired for tiers — so a tier asking for it lands on the hub, whatever
      // markup asked. The guard is here rather than at each door because a
      // door nobody has thought of yet must still not open the old room.
      case "contracts":
        if (this.contractsTier() === SKYDECK_CONTRACT_TIER || !licenceDone(this.meta)) {
          this.setState("contracts");
        } else {
          this.toHub();
        }
        break;
      // "Not now" on the shortfall card: back to the shelf, same plate.
      case "ws-short-close":
        this.shortfall = null;
        this.setState("workshop");
        break;
      case "contract": {
        const slot = Number(el.getAttribute("data-slot") ?? "0");
        const c = this.todaysContracts()[slot];
        if (c && canStartContract(c, this.meta.claimedContracts, this.fullGame())) {
          this.startContract(c);
        }
        break;
      }
      case "contract-retry":
        // Retrying keeps whichever mode the attempt was launched in: a Tier S
        // Contract retried out of the sandbox is still a Tier S Contract.
        if (this.contract) this.startContract(this.contract, this.sandboxContract);
        break;
      case "contract-next":
        if (this.nextContract) this.startContract(this.nextContract);
        // No next card: hand back to where this tier's Contracts live. The
        // Skydeck keeps its own board screen; a tier's Contracts are inline on
        // the hub now, so a tier clear returns there.
        else if (this.contract && isSkydeckBoard(this.contract.tier)) this.setState("contracts");
        else this.toHub();
        break;
      // LEAVING A RUN LANDS ON THE HUB, NOT THE FRONT DOOR. The ungated pause
      // card's Quit (screens.ts's pauseModal, on a run with nothing to lose)
      // and the coach-fail card's Menu both carry the plain "menu" action, and
      // both are the player abandoning a bay — the thing they want next is the
      // tower and the day's board, not the splash they walked in through. The
      // gated Quit already lands there (requestQuitRun); this keeps the
      // ungated one from landing somewhere else for pressing one button fewer.
      // Every other "menu" — Settings, How to Play, the hub's own back — is a
      // door OUT of the hub's family and goes to the front door as it always
      // did.
      case "menu":
        if (this.state === "paused" || this.state === "coach-fail") this.toHub();
        else this.toMenu();
        break;
      // The front door's Play, and the way back from Contracts/Workshop/the
      // Leaderboard/a lesson: the tier hub (tierHubScreen). The tutorial offer
      // (tutorialOfferModal) stands behind ONE of those doors — Play on the
      // front door, while the tutorial is still unseen — and behind none of
      // the others. The state check is what makes that true: the offer is
      // dismissed by finishing or skipping the tutorial (finishTutorial sets
      // seenTutorial), but a player who declined to answer it at all — quit
      // the tutorial half-way, say, then came back to the hub through the
      // Workshop's back button — still has seenTutorial false, and re-offering
      // the tutorial on every back-to-hub would turn a one-time welcome into a
      // toll gate. So the flag alone does not decide; the door does.
      //
      // …AND NEITHER DOES THE FLAG ONCE THE LADDER HAS BEEN STARTED. The flag
      // lands on the fourth lesson, so a player who flew one or two and left
      // still had it false and met the offer again on their next Play — the
      // wrong question twice over: they have already answered it (they started),
      // and its two answers are a restart of a ladder they are part-way up and a
      // decline that is the app's one licence grant, sitting on the control the
      // pad and Escape reach for (padBackTarget maps the offer's back to
      // "offer-skip", because dismissing a question the player has not answered
      // should cost them nothing). A dismiss must not be able to delete six
      // rungs. So the offer is asked only of a save with nothing on the ladder,
      // which is also what makes the grant behind Skip unconditionally safe
      // (meta.ts's schoolStarted, and see "offer-skip" below).
      //
      // WHAT THIS COSTS, stated rather than hoped: a player who flew two lessons
      // and wants out of the school no longer has a button that says so — front
      // door Play lands them on the hub with the lobby parked and the ladder
      // owed. That is the ladder's own rule for everyone who is on it — Tier 1
      // opens at the top of it — and the rungs between are the shortest bays in
      // the game, none of which costs anything to fail. Optional onboarding is
      // an offer made ONCE, at the door, not a standing exit from a course in
      // progress.
      case "tiers":
        // THE FIRST PLAY PRESS IS THE FULLSCREEN GESTURE on a phone's browser.
        // The request has to come from inside a user activation, and the front
        // door's Play is the first press a web player makes — so the chrome
        // goes away here rather than a screen and a half later when a run
        // starts (startGame still asks, for the player who has since backed
        // out). The helper already declines a fine pointer, a standalone or
        // native shell and a page already fullscreen, and a refused request is
        // swallowed, so this line costs nothing where it cannot act.
        if (this.state === "menu") void autoEnterFullscreenForRun();
        if (this.state === "menu" && !this.settings.seenTutorial && !schoolStarted(this.meta)) {
          this.setState("tutorial-offer");
        } else this.toHub();
        break;
      // CLAIM THE TIER (screens.ts's unlock card, meta.ts's claimTierUnlock).
      // Deferred-claim: both halves of the tier are done and the player presses
      // Unlock to advance the Mark — which arms the tierlevator's ride the same
      // way an automatic advance used to (re-entering "tiers" runs
      // armUnlockCelebration, and the freshly-advanced Mark is what it rides to).
      // Gated here as well as rendered gated, so a stale card cannot advance a
      // tier whose halves are not both done.
      //
      // A PRESS ON THE LOCKED BUTTON ANSWERS IN THE RAIL. The Unlock control is
      // pressable while locked (screens.ts renders it `data-ready="false"`
      // rather than disabled) so the player who reaches for it gets told WHAT
      // is owed rather than nothing: the two halves are cards on the same rail
      // — the run (`.tierhub__run`) and each Contract still owed — and the
      // screen marks the unpaid ones `is-owed`. This flares exactly those with
      // `is-blink` for a beat and puts nothing else on screen: no toast, no
      // re-render (which would rebuild the rail under the player's finger and
      // kill the animation it is starting), no sound of its own — the refusal
      // IS the blink, the same way a locked floor's refusal is the shake
      // (pickTier). Forcing a reflow between remove and add is what lets a
      // second press replay the animation instead of being swallowed by the
      // first one's class still being there.
      case "claim-tier":
        if (tierUnlockReady(this.meta)) {
          this.meta = claimTierUnlock(this.meta).meta;
          this.meta = saveMeta(this.meta);
          // Through toHub rather than setState, so the Mark just advanced meets
          // the same onboarding guarantee every other arrival does; the
          // ceremony arms the same way either way (re-entering "tiers").
          this.toHub();
          break;
        }
        {
          const owed = Array.from(
            this.overlay.querySelectorAll<HTMLElement>(".tierhub__actions .is-owed"),
          );
          window.clearTimeout(this.blinkTimer);
          for (const o of owed) o.classList.remove("is-blink");
          if (owed.length) void owed[0].offsetWidth;
          for (const o of owed) o.classList.add("is-blink");
          this.blinkTimer = window.setTimeout(() => {
            for (const o of owed) o.classList.remove("is-blink");
          }, 900);
        }
        break;
      // The offer's two answers. "Skip" marks the tutorial seen (so the offer
      // never returns) and drops into the hub. "Play" runs the ladder — the
      // lesson flow sets seenTutorial when the fourth lesson lands, so
      // seenTutorial is deliberately NOT pre-set here (the coach reveal on
      // lesson 1 reads it).
      //
      // THE DECLINE IS THE ONE PRESS IN THE APP THAT GRANTS THE LICENCE, and it
      // says so here rather than leaning on the hub to infer it. "Skip — just
      // play" is a player choosing the game over the school in as many words,
      // and the button has to be able to keep that promise — the hub's own rule
      // is deliberately narrower (meta.ts's arriveAtHub grants nothing to a save
      // that is part-way up the ladder), and a decline routed through it alone
      // would be a Skip that landed on a locked Tier 1 the day the offer's gate
      // moved. The gate above is what keeps the two in agreement: nobody with a
      // rung behind them is ever asked this question, so the grant here can be
      // unconditional and still cannot delete a rung. Nothing else in the app
      // reaches for completeOnboarding on the player's behalf.
      case "offer-skip":
        this.finishTutorial();
        this.meta = completeOnboarding(this.meta);
        this.meta = saveMeta(this.meta);
        this.toHub();
        break;
      // …AND "START" ASKS THE LADDER WHICH BAY THAT IS, rather than naming one.
      // It resolves to lesson 1 for every save that can see this offer, which is
      // the gate above doing its job — so this is the same question answered the
      // same way rather than a second answer to it, and the two doors into the
      // school (this one and the lobby's Play, meta.ts's nextFlightAfter) cannot
      // point at different rungs on any save, including one a gate change or a
      // hand-edited licence puts somewhere the offer was not expecting. The
      // `?? 0` is the two rungs that carry no flight, where lesson 1 is the
      // harmless answer: a re-flown bay banks nothing either way.
      case "offer-tutorial": {
        const flight = this.nextFlightIndex() ?? 0;
        if (flight === GRADUATION_FLIGHT) this.startGraduation();
        else this.startLesson(flight);
        break;
      }
      // The pause card's Quit on a run with bays behind it — its own action
      // rather than a branch on "menu", so the eight other back buttons that
      // carry that action cannot accidentally inherit (or route around) the
      // gate. See screens.ts's pauseModal.
      case "quit-run": this.requestQuitRun(); break;
      case "pause": this.pause(); break;
      case "resume": this.resume(); break;
      case "fullscreen": void toggleFullscreen().then(() => this.syncFullscreenControls()); break;
      // "Play again" / "Fly it again". A Tier S run re-flies the SAME
      // configuration rather than dropping into a ladder run — the whole
      // reason to be in the mode is that the bay you just lost is one tap
      // away, and startGame() would silently hand back a different one.
      //
      // THE PAUSE CARD IS THE THIRD DOOR now, on bay 1 only (screens.ts's
      // pauseModal, run.ts's retryIsWholeRun): there the bay and the run are
      // the same thing and only the run is free, so the card offers this
      // action instead of restart-bay. It arrives from "paused" rather than
      // from a settled run, which needs nothing extra — startGame builds a
      // fresh run and startLevel ends on setState("playing"), which is the
      // same exit resetBay takes out of that state. The abandoned bay 1 banks
      // nothing either way, which is the whole reason Quit is ungated there
      // too (run.ts's quitLosesProgress).
      case "restart":
        if (this.run?.sandbox) this.launchSandbox();
        else this.startGame();
        break;
      case "restart-bay": this.restartBay(); break;
      // The loss card's Retry Bay — the same bay the pause modal would hand
      // back, from the far side of a run end. It is the only action on that
      // card that spends something permanent, which is why it is not the
      // card's primary (screens.ts's endModal argues the placement).
      case "retry-bay": this.retryBay(); break;
      case "seal-break-go": this.onSealBreak(true); break;
      case "seal-break-back": this.onSealBreak(false); break;
      // Retry from the tutorial's failure card. startLevel rebuilds this bay
      // from the run (which never advanced, so its seed, funds and Bond
      // Breaker stock are untouched) and re-arms the coach at step 0 — the
      // honest reset, since the steps that were never performed were never
      // learned.
      case "coach-retry": this.coachRetry(); break;
      // "Skip tutorial" from the failure card: drop the coach for good, then
      // hand the bay back anyway. A player who is done being taught still
      // wants the bay they just lost, not the main menu.
      case "coach-skip-run":
        this.finishTutorial();
        this.coachRetry();
        break;
      case "submit-score": void this.onSubmitScore(); break;
      // THE NAME STAYS, THE DESTINATION MOVES. Three surfaces render this action
      // (the menu chip, the Settings row, the Contracts cap's door) and they all
      // mean "make me the offer" rather than "open the store" — so the action
      // now opens the preview, and the store is what the preview's own primary
      // opens.
      case "paywall": this.offerFullGame(); break;
      case "preview-buy": this.onPreviewBuy(); break;
      case "preview-back": this.setState(this.previewReturn); break;
      case "restore": void this.onRestore(); break;
      case "pick-hazard":
        this.onPickHazard(el.getAttribute("data-hazard") ?? "");
        break;
      case "pick-final":
        this.onPickFinal(el.getAttribute("data-final") ?? "");
        break;
      case "confirm-hazards": this.onConfirmHazards(); break;
      // Tap-through for the bay-clear celebration — a player who has seen it
      // before shouldn't have to wait out the animation.
      case "skip-bayclear":
        // ONE TAP TARGET, TWO CARDS. The graduation flight draws the Deep Run's
        // own BAY CLEARED card (screens.ts's bayClearScreen), which is one big
        // `data-action="skip-bayclear"` surface — so this is where its dismissal
        // lands, and it goes back to the tower rather than into a run's refit
        // and draft. There is no timer behind it either: a run's clear
        // auto-advances after BAY_CLEAR_MS because the player has seen it fifty
        // times, and this one is on screen once and carries the line that says
        // Tier 1 opened.
        if (this.state === "exam-clear") this.leaveSchool();
        else this.afterBayClear();
        break;
      // The exam, handed straight back. Free, and it can never touch a seal —
      // there is no run to seal (see the `graduation` field).
      case "exam-retry": this.startGraduation(); break;
      case "stage-upgrade": this.onStageUpgrade(el.getAttribute("data-upgrade") ?? ""); break;
      case "unstage-upgrade": this.onUnstageUpgrade(el.getAttribute("data-upgrade") ?? ""); break;
      case "refit-done": this.onRefitDone(); break;
      case "select-system": this.onSelectSystem(el.getAttribute("data-select") ?? ""); break;
      case "buy-unlock": this.onBuyUnlock(el.getAttribute("data-unlock") ?? ""); break;
      case "buy-install": this.onBuyInstall(el.getAttribute("data-install") ?? ""); break;
      case "buy-slot": this.onBuySlot(); break;
      case "mount": this.onMount(el.getAttribute("data-mount") ?? ""); break;
      // Tier S, from the tower's basement door, the run-end modal, the
      // leaderboard's own tab, or the sandbox build's menu chip. Gated on the
      // door being open rather than on the build, and re-checked here because
      // four callers is four chances for one of them to be wrong.
      case "sandbox":
        if (this.sandboxOpen()) {
          // A save can hold a Tier the account no longer reaches — set while
          // the game was owned on this device's web build, or before the gate
          // shipped. Clamp on the way in so the screen never opens pointed at
          // a locked chip; the launch gate below would catch it anyway, but a
          // panel briefing a flight it will refuse is a lie with extra steps.
          if (!tierIncluded(this.sandbox.tier, this.fullGame())) {
            this.sandbox.tier = FREE_TIER_LIMIT;
          }
          this.setState("sandbox");
        }
        break;
      default:
        // Every Tier S action funnels through one guarded call rather than a
        // case each, so there is exactly ONE place the door is checked — and
        // the save-editing half is checked AGAIN inside, against the build
        // flag, because those never ship however the door was opened.
        if (action.startsWith("sbx-") && this.sandboxOpen()) {
          this.onSandboxAction(action, el);
        }
        break;
    }
  };

  /**
   * Tier S's whole control surface. Only reached with the door open.
   *
   * TWO HALVES, and the split is the point. Everything above `sbx-grant-mark`
   * configures the MODE — what to fly and how hard — and ships. Everything
   * from there down rewrites the SAVE, and is checked a second time against
   * the build flag, because a player who found a nine-tap gesture has been
   * given a practice mode and not a cheat menu. The save-editing ones stay
   * deliberately blunt: a developer who taps "Mark := tier" has said what they
   * want to happen to their own save.
   */
  private onSandboxAction(action: string, el: HTMLElement): void {
    switch (action) {
      // The mode selector. Keeps the tier and the seed — changing what you are
      // flying should not lose where you were flying it.
      case "sbx-mode": {
        const mode = el.getAttribute("data-mode") ?? "bay";
        this.sandbox.target = mode === "bay"
          ? { kind: "bay", bay: 1 }
          : mode === "lines"
            ? { kind: "lines" }
            : mode === "setpiece"
              ? { kind: "setpiece" }
              : { kind: "pattern", variant: "plain" };
        break;
      }
      case "sbx-tier": {
        const asked = Number(el.getAttribute("data-tier") ?? "1");
        // The gated chips render disabled, so this branch is the re-check for
        // routes the DOM cannot police (a stale card, a synthetic event) —
        // and it answers like the tower does: with the OFFER (the Full Game
        // preview), not silence.
        if (!tierIncluded(asked, this.fullGame())) { this.offerFullGame(); break; }
        this.sandbox.tier = asked;
        // Selecting a tier below the current variant's rung would leave the
        // panel pointing at something it cannot generate. Fall back to the
        // variant every tier has rather than silently generating a different
        // one than the highlighted button claims.
        const t = this.sandbox.target;
        if (t.kind === "pattern" && variantSpec(t.variant).tier > this.sandbox.tier) {
          this.sandbox.target = { kind: "pattern", variant: "plain" };
        }
        // Same rule one level up: an axis only this Mark's ladder deals has to
        // go when the Mark does, or the bay would be flown with a notch the
        // screen has stopped offering and can no longer show.
        const open = new Set(sandboxAxes(this.sandbox.tier).map((h) => h.id));
        for (const id of Object.keys(this.sandbox.ratchets) as HazardId[]) {
          if (!open.has(id)) delete this.sandbox.ratchets[id];
        }
        // And the same rule again for the Final Inspection, which needs it
        // most: the clause pair IS the Mark's exam, so every rung offers a
        // different two and a selection never survives the move. Left in place
        // it would be a clause in force on bay 10 with no chip lit to say so —
        // the one failure this screen's derived briefing cannot catch, because
        // the briefing would faithfully report the wrong bay.
        if (!finalFitsTier(this.sandbox.final, this.sandbox.tier)) this.sandbox.final = null;
        break;
      }
      // One notch on one axis, wrapping at SANDBOX_RATCHET_MAX. Deep Run only:
      // a Contract never reads run.ratchets (contracts.ts builds its bay from
      // its own config), so offering them there would be a control that
      // silently does nothing.
      case "sbx-axis": {
        if (this.sandbox.target.kind !== "bay") break;
        const id = (el.getAttribute("data-axis") ?? "") as HazardId;
        if (sandboxAxes(this.sandbox.tier).some((h) => h.id === id)) {
          this.sandbox.ratchets = bumpSandboxRatchet(this.sandbox.ratchets, id);
        }
        break;
      }
      case "sbx-axis-clear": this.sandbox.ratchets = {}; break;
      // A Final Inspection clause on the last bay (finals.ts). Deep Run only,
      // for the same reason the axes are: a Contract's bay is built by
      // contracts.ts and never reads run.final.
      //
      // Picking one MOVES the target to the final bay, and that is the whole
      // usability of the row rather than a convenience. levelForRun applies the
      // clause on bay 10 and nowhere else, so a clause selected over bay 3 is
      // inert — and a control that silently does nothing is the one thing this
      // screen is not allowed to have. "None" does not move anything: it is the
      // ladder's own bay 10, and it has to stay pickable from wherever you are.
      case "sbx-final": {
        if (this.sandbox.target.kind !== "bay") break;
        const raw = el.getAttribute("data-final") ?? "none";
        if (raw === "none") { this.sandbox.final = null; break; }
        const id = raw as FinalId;
        if (!finalFitsTier(id, this.sandbox.tier)) break;
        this.sandbox.final = id;
        this.sandbox.target = { kind: "bay", bay: SANDBOX_FINAL_BAY };
        break;
      }
      case "sbx-variant":
        this.sandbox.target = {
          kind: "pattern",
          variant: (el.getAttribute("data-variant") ?? "plain") as ContractVariant,
        };
        break;
      case "sbx-material":
        this.sandbox.material =
          (el.getAttribute("data-material") ?? "mix") as SandboxMaterial;
        break;
      case "sbx-target": {
        const v = el.getAttribute("data-target") ?? "lines";
        this.sandbox.target = v.startsWith("bay")
          ? { kind: "bay", bay: Number(v.slice(3)) }
          : { kind: "lines" };
        break;
      }
      case "sbx-rig": {
        // Cycles 0 -> 1 -> ... -> MAX_TIER -> 0. One button per track beats a
        // stepper pair on a phone, and wrapping means no track can get stuck at
        // a tier the thumb can't walk back from.
        const id = (el.getAttribute("data-track") ?? "") as UpgradeId;
        if (id in this.sandbox.tiers) {
          this.sandbox.tiers[id] = ((this.sandbox.tiers[id] ?? 0) + 1) % (MAX_TIER + 1);
        }
        break;
      }
      case "sbx-rig-max": this.sandbox.tiers = maxedTiers(); break;
      case "sbx-rig-none": this.sandbox.tiers = newTiers(); break;
      case "sbx-reseed":
        // Walks the space of what one variant produces at one tier, which is
        // the thing a device session is actually for. Wrapped well inside 2^31
        // so the seeded generators keep their uint32 arithmetic.
        this.sandbox.seed = (this.sandbox.seed + 1) % 1_000_000_007;
        break;
      case "sbx-launch":
        // The launch re-asks the gate the chips and the tier handler already
        // asked — same reasoning as the tower's tierOpen before newRun: a
        // state reachable by a route nobody has thought of yet must still
        // refuse to fly a Tier the account does not hold.
        if (!tierIncluded(this.sandbox.tier, this.fullGame())) { this.offerFullGame(); break; }
        this.launchSandbox();
        return; // startContract/startLevel render for us
      default: {
        // ---- Save editing. Not in any shippable bundle. -------------------
        //
        // Reached ONLY through `SANDBOX &&`, which is what lets Rollup drop
        // the branch, the call, the import and every cheat string with it —
        // a runtime guard inside this switch would have left them all in
        // dist/. See lib/sandbox-cheats.ts for the whole argument.
        const cheated = SANDBOX ? applyCheat(action, this.meta, this.sandbox.tier) : null;
        if (!cheated) return;
        this.meta = cheated;
        this.meta = saveMeta(this.meta);
        break;
      }
    }
    this.renderSandboxInPlace();
  }

  /**
   * Re-render the level select without throwing away where the player was.
   *
   * Every chip on this screen changes the STATE the whole screen is derived
   * from — the briefing in column 3 has to re-derive or it would advertise a
   * bay the launch will not deliver, which is the one thing this screen may not
   * do. So a tap genuinely does rebuild the markup, and renderOverlay rewrites
   * `overlay.innerHTML` wholesale.
   *
   * All three columns are `overflow-y: auto` (app.css's .sbx-col), and a fresh
   * element scrolls to 0. So on a phone — where the columns are tall enough to
   * scroll and the Axes and Inspection rows are at the BOTTOM of column 2 —
   * every tap threw the player back to the top of the column they were working
   * in. Setting three axis notches meant scrolling back down three times.
   *
   * Carried by INDEX rather than by matching elements: the columns are three
   * fixed sections in a fixed order, and index survives the rows inside them
   * changing shape (switching mode swaps column 1's Bay row for its Variant
   * row). An offset past the new scrollHeight simply clamps, which is the right
   * answer when the content genuinely got shorter.
   *
   * FOCUS is the same bug wearing different clothes: the chip that was just
   * activated no longer exists, so focus falls to <body> and a keyboard or
   * gamepad user loses their place in the screen entirely rather than just
   * their scroll offset. Restored by the tapped element's own data-attribute
   * signature, which is what makes each chip unique here.
   */
  private renderSandboxInPlace(): void {
    const cols = this.overlay.querySelectorAll<HTMLElement>(".sbx-col");
    const offsets = Array.from(cols, (c) => c.scrollTop);
    const sig = this.dataSignature(document.activeElement);
    this.renderOverlay();
    // Synchronous: the new elements are already in the document, and writing
    // scrollTop forces the layout it needs to clamp against. No frame to wait
    // for — nothing on this screen loads asynchronously.
    this.overlay.querySelectorAll<HTMLElement>(".sbx-col")
      .forEach((c, i) => { c.scrollTop = offsets[i] ?? 0; });
    if (sig) this.overlay.querySelector<HTMLElement>(sig)?.focus({ preventScroll: true });
  }

  /**
   * Launch whatever the sandbox is set to.
   *
   * Both paths go through the SHIPPING entry points — startContract and the run
   * machinery — with the inputs changed and nothing else. A sandbox that built
   * its own Game would be testing a bay the real game never constructs, which is
   * the one thing a device-testing tool must not do.
   */
  private launchSandbox(): void {
    const t = this.sandbox.target;
    if (t.kind === "bay") {
      // A real run, started at the chosen bay, on the chosen rig, with the
      // chosen axes already notched on. Built by game/sandbox.ts's
      // sandboxRunFor — the SAME call the briefing panel previews through, so
      // what the screen quoted and what launches cannot be two different bays.
      //
      // carry stays 0 because no earlier bay was played: "bay 7, cold" is the
      // honest state, and a fabricated bankroll would make it a different bay.
      this.game?.destroy();
      this.contract = null;
      this.drill = null;
      this.lesson = null;
      this.lessonCard = null;
      this.submitted = false;
      this.lastTier = null;
      this.run = sandboxRunFor(this.sandbox, this.meta.unlocks);
      telemetry.startRun(this.run.mark, this.run.tiers, this.run.unlocks);
      this.startLevel();
      return;
    }
    // THROUGH THE BRIEFING'S OWN CALL (sandbox-screen.ts's sandboxContract).
    // The panel and this button used to hold one ternary each, and a fourth
    // mode is exactly how that becomes a panel describing one bay and a button
    // launching another.
    this.startContract(sandboxContract(this.sandbox), true);
  }

  /** In-game [data-game] buttons act on pointerdown, not click: browsers
   *  only synthesize click for the PRIMARY pointer, so while a finger
   *  holds the slingshot drag a second finger's tap on rotate/✕ never
   *  produces a click at all. Firing on press also feels snappier for
   *  game controls. onClick keeps keyboard activation working (a
   *  keyboard "click" has detail 0 and no preceding pointerdown). */
  /** Haptic + tick (or the confirm blip on a primary button) for one screen
   *  button, shared by the press path and the keyboard path below. */
  private actionFeedback(el: HTMLElement): void {
    void tapHaptic();
    // A SPEND SAYS ONE THING, NOT TWO. These four actions answer with the till
    // (transactionConfirm) from their own handlers, and this used to blip
    // underneath it — press feedback on pointerdown, purchase on the click a
    // few milliseconds later, heard as a stutter rather than as a confirmation.
    //
    // Deferred rather than moved up here on purpose. The handler is the only
    // place that knows the spend HAPPENED: buying is guarded (a stale DOM
    // attribute, an order the run cannot pay for), and "refit-done" on an EMPTY
    // order buys nothing at all and is simply the door out. Choosing the sound
    // at press time would have to guess all three, and would announce a
    // purchase that did not occur.
    if (SPEND_ACTIONS.has(el.getAttribute("data-action") ?? "")) return;
    if (el.classList.contains("btn--primary")) playUiConfirm();
    else playUiClick();
  }

  /** Press-time feedback for screen buttons. The ACTION still runs on click —
   *  browsers dispatch click on RELEASE, and feedback played there trails the
   *  finger by the whole duration of the press, which is exactly what read as
   *  "the sound lags the button". The sound belongs to the press; the
   *  semantics stay on the click, so a press that slides off a button costs a
   *  tick and nothing else. Toggles are deliberately not here: onToggle
   *  orders its sound after the settings sync so that switching Sound off
   *  clicks into silence, and that property needs the flipped state. */
  private pressFeedback(e: PointerEvent): void {
    if (e.button !== 0) return; // a right/middle press produces no click
    const el = (e.target as HTMLElement).closest<HTMLElement>("[data-action]");
    if (!el || (el as HTMLButtonElement).disabled) return;
    // A touch that starts inside a scroller may be the first millimetre of a
    // SCROLL, not a press — a drag through the refit shelf must not blip like
    // a purchase. Its feedback waits for the click, which only a real tap
    // produces: a drag is taken over by the browser and clicks nothing.
    // onClick's [data-action] branch pays the deferred feedback with the SAME
    // predicate — change one and you must change the other, or a tap in a
    // scroller goes silent (or sounds twice).
    if (e.pointerType === "touch" && inScroller(el)) return;
    this.actionFeedback(el);
  }

  /** ⏸ does double duty: a TAP pauses, a HOLD restarts the bay. Returns whether
   *  it took this press, so the caller knows not to hand it to pressFeedback as
   *  an ordinary button.
   *
   *  The tap path is untouched: [data-action] buttons act on CLICK (onClick's
   *  switch), so a hold released early simply lets the click through and pauses
   *  as always, and a hold that COMPLETES only has to suppress the one click
   *  that follows (holdFiredAt). Deliberately no preventDefault here — that
   *  click is the tap, unlike the [data-game] branch below which has to kill it.
   *
   *  Only while playing. The HUD — and with it this button — is rendered behind
   *  the pause, refit, draft, bay-clear and end modals too (see renderOverlay),
   *  and a hold on one of those screens would restart a bay the player is not
   *  in. Same guard pause() itself makes. */
  private startPauseHold(e: PointerEvent): boolean {
    // The same test pressFeedback makes, for the same reason: a right/middle
    // press produces no click, so it can start no gesture either — and this
    // gesture throws the bay away.
    if (e.button !== 0 || this.state !== "playing") return false;
    // …and never on a run that may not hand a bay back (run.ts's bayRetryable —
    // the Skydeck). requestBayRetry would refuse the hold anyway, but a meter
    // that fills and then does nothing is a worse answer than a tap: the whole
    // affordance of this gesture is the countdown promising something.
    if (!this.bayRetryOffered()) return false;
    const btn = (e.target as HTMLElement).closest<HTMLElement>('[data-action="pause"]');
    if (!btn) return false;
    // A new press means any earlier hold's pending click is water under the
    // bridge; only THIS press's click may be swallowed.
    this.holdFiredAt = 0;
    this.startHold(btn, e.pointerId, BOND_HOLD_MS, () => {
      this.holdFiredAt = performance.now();
      // A three-beat notification, not the tap the press already got: the bay
      // is being thrown away, which is worth a different answer than "counted".
      void successHaptic();
      // Through the shared door, so the gesture cannot be the one route into a
      // bay retry that never quotes the seal. On every hold after the first it
      // is the same immediate rebuild it always was.
      this.requestBayRetry();
    });
    return true;
  }

  private onGamePointerDown = (e: PointerEvent): void => {
    // The same refusal onClick makes, at the other door. The rail moved its
    // presses to pointerdown, so this handler — not onClick — owns the
    // Autoloader's burst, Bond Breaker's hold and ⏸'s hold-to-restart, and
    // during the run-end hold every one of them is a gesture on a bay that has
    // already ended: a 400ms hold on ⏸ would restart the bay out from under
    // the modal that is about to say it was lost. Both doors, one condition.
    if (this.endScrimTimer !== null) return;
    const el = (e.target as HTMLElement).closest<HTMLElement>("[data-game]");
    if (!el) {
      // ⏸ is the one [data-action] press that starts a GESTURE, so it takes its
      // press feedback from the hold instead: startHold buzzes to say the count
      // has started, and pressFeedback's own tapHaptic on the same press would
      // be a second buzz inside one frame. The SOUND is still the one every
      // screen button makes on press (see pressFeedback's comment).
      if (this.startPauseHold(e)) playUiClick();
      else this.pressFeedback(e);
      return;
    }
    if ((el as HTMLButtonElement).disabled) return;
    // No focus steal / compatibility mouse events for game controls; the
    // primary pointer's synthesized click is skipped via onClick's
    // detail check, so pressing can't double-fire.
    e.preventDefault();
    const act = el.getAttribute("data-game")!;
    // The one HELD control on the rail: press starts the burst, and release
    // (anywhere — see onGlobalPointerUp) ends it.
    if (act === "auto") {
      this.autoPointerId = e.pointerId;
      this.game?.setAutoHeld(true);
      void tapHaptic();
      return;
    }
    // The one HELD-TO-CONFIRM control: a press starts a charge meter and the
    // charge is only spent if it fills (see BOND_HOLD_MS / startHold).
    // Every pointer type, mouse included — the meter filling under the cursor
    // is the affordance, and a mouse that fired instantly would flash it for
    // nothing. Desktop's fast path is the B key, which stays a single press.
    if (act === "bond") {
      this.startHold(el, e.pointerId, BOND_HOLD_MS, () => this.onGameAction("bond"));
      return;
    }
    this.onGameAction(act);
  };

  /** Ends an Autoloader burst — and cancels an unfinished hold — on release,
   *  on the window rather than the button so a thumb that drifts
   *  off mid-hold cannot leave either trigger stuck down. Bound to
   *  pointercancel too: a gesture the browser takes over (a system edge swipe)
   *  must not leave a charge counting down behind a UI the player left. */
  private onGlobalPointerUp = (e: PointerEvent): void => {
    if (this.hold && e.pointerId === this.hold.pointerId) this.clearHold();
    if (this.autoPointerId === null || e.pointerId !== this.autoPointerId) return;
    this.autoPointerId = null;
    this.game?.setAutoHeld(false);
  };

  /** Starts a hold-to-confirm press on a button. Bond Breaker's two triggers
   *  are one caller and the pause button is the other.
   *
   *  The action runs WHEN THE METER FILLS, not on the release after it:
   *  the fill reaching the top is the moment the player is watching for, so
   *  the field-wide shatter (and onBondBreak's thump + sound) lands with it
   *  rather than waiting for a lift they have no reason to make. Releasing
   *  early — or sliding the thumb off, see onHoldMove — drains the meter
   *  and spends nothing.
   *
   *  Keyboard and gamepad deliberately do NOT hold: `B` and the pad button
   *  fire on press, as does a keyboard activation of the button itself
   *  (onClick's detail-0 branch). The accident this guards against is a thumb
   *  grazing glass, which those devices cannot have — the same line input.ts
   *  draws when it exempts the mouse from the misfire gate — and a hold
   *  requirement on the keyboard path would only take the instant, one-key
   *  route away from the players relying on it. */
  private startHold(
    el: HTMLElement,
    pointerId: number,
    ms: number,
    onComplete: () => void,
  ): void {
    this.clearHold();
    // One number for the meter and the timer (see BOND_HOLD_MS).
    el.style.setProperty("--bond-hold", `${ms}ms`);
    el.classList.add("bond-trigger--holding");
    this.hold = {
      pointerId,
      el,
      rect: el.getBoundingClientRect(),
      onComplete,
      // THE METER, out loud — but only once the press has outlived a tap. The
      // cue runs to its own climax from here, so nothing has to stop it: a hold
      // abandoned AFTER the delay lets a rise play out over a gesture that went
      // nowhere, which is honest, while a tap never starts one at all.
      cueTimer: window.setTimeout(() => startHoldCharge(), HOLD_CUE_DELAY_MS),
      timer: window.setTimeout(() => {
        // Tear down FIRST: the completion may re-render the overlay (the pause
        // button's restarts the bay), and clearHold has to drop the class off
        // the element that is still on screen, not off a detached one.
        const done = this.hold?.onComplete;
        // `true`: the charge has just PEAKED — its window is pinned to end on
        // the climax at exactly this instant — so tearing the hold down here
        // must not also cut the one moment the cue exists to deliver.
        this.clearHold(true);
        done?.();
      }, ms),
    };
    window.addEventListener("pointermove", this.onHoldMove);
    // The press is worth confirming on its own, before anything has happened
    // yet: it is what tells a thumb that the hold has STARTED and is being
    // counted. What completion is worth follows a second later if it fills —
    // onGameAction's tap for Bond Breaker, successHaptic for the reset.
    void tapHaptic();
  }

  /** Cancels the hold when the finger leaves the trigger it started on. A hold
   *  the player can back out of by sliding away is the same escape hatch
   *  input.ts gives a misfired drag — "nothing happened" has to be reachable
   *  once the finger is already down. */
  private onHoldMove = (e: PointerEvent): void => {
    const h = this.hold;
    if (!h || e.pointerId !== h.pointerId) return;
    const r = h.rect;
    if (
      e.clientX < r.left - BOND_HOLD_SLOP ||
      e.clientX > r.right + BOND_HOLD_SLOP ||
      e.clientY < r.top - BOND_HOLD_SLOP ||
      e.clientY > r.bottom + BOND_HOLD_SLOP
    ) {
      this.clearHold();
    }
  };

  /** Tears a hold down — the timer, the button's meter and the move listener.
   *  Called on release, on drift, the instant the hold completes, and whenever
   *  play stops (setState), since a modal replacing the rail means the
   *  pointerup that would have ended it is never coming. Idempotent. */
  private clearHold(completed = false): void {
    const h = this.hold;
    if (!h) return;
    // RELEASED EARLY, so the rise stops with the meter. The fill drains rather
    // than blinking away (app.css), and a charge that kept climbing over a
    // trigger the player had let go of would describe a gesture that was no
    // longer happening — which is the whole job of this cue.
    //
    // Only on the abandoned path. A COMPLETED hold is the case the sample was
    // cut for: it ends on its climax at the instant the hold fires, so silencing
    // it here would remove the peak and leave only the approach.
    if (!completed) stopHoldCharge();
    window.clearTimeout(h.timer);
    // ...and the charge cue with it. This is the whole tap fix: a press
    // released inside HOLD_CUE_DELAY_MS tears down here before the cue's timer
    // ever fires, so pausing with a tap makes no charging sound.
    window.clearTimeout(h.cueTimer);
    // Dropping the class ends the fill animation, and the base rule's
    // transition drains the meter back down instead of blinking it away — an
    // abandoned hold should visibly UNWIND, not just stop existing.
    h.el.classList.remove("bond-trigger--holding");
    this.hold = null;
    window.removeEventListener("pointermove", this.onHoldMove);
  }

  /** Drops the Autoloader trigger unconditionally — used whenever the game
   *  leaves "playing" (pause, win, loss, menu), since no pointerup is coming
   *  for a button that just stopped existing. */
  private releaseAutoTrigger(): void {
    this.autoPointerId = null;
    this.game?.setAutoHeld(false);
  }

  private onGameAction(a: string): void {
    const g = this.game;
    if (!g || this.state !== "playing") return;
    // Every rail press buzzes, here rather than at either call site. The rail
    // moved to pointerdown (see onGamePointerDown) and onClick returns early
    // for [data-game], so the tap that used to come from onClick's dispatcher
    // stopped arriving: on a touch device the entire in-game control surface —
    // rotate, Bond Breaker, cancel — went silent, and only the Autoloader hold
    // and a SUCCESSFUL bomb arm still fired one. A press is worth confirming
    // even when its effect is invisible, so this is unconditional for every
    // press that lands (a disabled trigger never reaches here —
    // onGamePointerDown drops it), and the arm's own tap goes. Bond Breaker
    // reaches this only once its hold COMPLETES, so its tap lands on the
    // shatter rather than on the press that started counting (which got its
    // own, in startHold).
    void tapHaptic();
    if (a === "rotl") { g.cannon.rotateLeft(); g.updateTrajectory(); }
    else if (a === "rotr") { g.cannon.rotateRight(); g.updateTrajectory(); }
    else if (a === "bond") g.useBondBreaker(performance.now());
    else if (a === "demo") { if (g.armBomb()) telemetry.ability("bomb-arm", g.elapsedMs); }
    // No telemetry here: the record rides onThawLance (see startLevel), which
    // every input path reaches. Recording at this one call site was the defect
    // codex caught on the first push — it counted the rail and the chip and
    // missed the keyboard and the pad.
    else if (a === "thaw") g.useThawLance(performance.now());
    else if (a === "cancel") this.input.cancelAim();
  }

  /** Music reacts to the toggle immediately rather than at the next screen —
   *  someone switching it off mid-run means "now". */
  private syncAudioSettings(): void {
    setAudioEnabled({ sound: this.settings.sound, music: this.settings.music });
  }

  private onToggle(key: string, el: HTMLElement): void {
    // Fullscreen is a LIVE window control wearing a switch, not a persisted
    // setting: it writes no Settings field and never saves. Flip the window and
    // let the fullscreenchange handler (and this reconcile) write the switch's
    // aria-checked from the REAL state — so this row and the shell's F11 can
    // never disagree, and a rejected request leaves the switch telling the
    // truth. The tone predicts the flip the way the persisted rows sound theirs.
    if (key === "fullscreen") {
      const entering = !isFullscreen();
      void toggleFullscreen().then(() => this.syncFullscreenControls());
      void tapHaptic();
      playUiClick(entering ? 1.08 : 0.92);
      return;
    }
    const cur = el.getAttribute("aria-checked") === "true";
    const next = !cur;
    el.setAttribute("aria-checked", String(next));
    (this.settings as unknown as Record<string, boolean>)[key] = next;
    saveSettings(this.settings);
    this.syncAudioSettings();
    // The rail mirror re-solves the layout on the spot; stickAssist is read
    // live by the gamepad poller and needs nothing here.
    if (key === "leftHandRail") this.applyRailSide();
    // The pointer's own switch. One attribute write, no re-render: the CSS
    // does the rest, and the cursor under the player's hand changes on the
    // same frame they let go of the switch — which is the only feedback this
    // particular toggle can give.
    if (key === "systemCursor") this.applySystemCursor();
    // Same shape and the same reason: one class write, no re-render, and the
    // overlay over the player's own hand changes on the frame they let go of
    // the switch — which is the only feedback this toggle can give.
    if (key === "scanlines") this.applyScanlines();
    // A toggle that changes what a SCREEN SAYS, not only what the game does,
    // has to redraw the screen saying it. TWO of them do: the gamepad pane's
    // aim row and the keyboard pane's Arc height / Mouse rotate pair each
    // describe the mode that is on, so leaving the old rows up would have the
    // pane contradict the switch the player just flipped (see screens.ts).
    // wheelRotates is the newer one and the starker case — it SWAPS the wheel's
    // job with the right button's rather than flavouring one control, so both
    // of its rows are wrong at once. Everything else here is read live by
    // whatever consumes it and the in-place aria-checked write above is the
    // whole update, which is why this is a named pair rather than a blanket
    // re-render — the Settings screen's toggles must not rebuild their pane out
    // from under a pointer that is still on them.
    //
    // KEEPING THE SCROLL, because both switches sit in `#controls-grid`, which
    // is a scroller a player has usually scrolled to reach them: a bare
    // renderOverlay answers a flip by throwing the pane back to the top with
    // the switch off screen, and takes a pad player's selection with it.
    if ((key === "stickSling" || key === "wheelRotates") && this.state === "controls") {
      this.renderKeepingScroll();
    }
    void tapHaptic();
    // After syncAudioSettings on purpose: switching Sound OFF clicks into
    // silence (playFx already gates on the new state) and switching it ON
    // clicks audibly — the click doubles as proof the toggle took effect.
    playUiClick(next ? 1.08 : 0.92);
    // Last, so the toggle has fully done its ordinary job before the knock is
    // even counted: a tester who trips this still gets the setting they asked
    // for, and a knock that opens the panel has already played its click.
    if (key === "sound") this.audioKnock();
  }

  /** Flip timestamps of the Sound toggle, newest last. See AUDIO_KNOCK_FLIPS. */
  private audioKnocks: number[] = [];

  /** One flip of Sound. Opens the diagnostics panel when AUDIO_KNOCK_FLIPS of
   *  them land inside AUDIO_KNOCK_MS.
   *
   *  performance.now() rather than Date.now(): this is a duration between two
   *  touches on one device, which is exactly what a monotonic clock is for, and
   *  a wall clock that steps (a timezone change, an NTP correction) would
   *  either arm or disarm the knock for reasons no tester could see. */
  private audioKnock(): void {
    const now = performance.now();
    this.audioKnocks.push(now);
    // Prune to the window rather than counting a fixed-length buffer. Flips are
    // rare and the array is small, and this way a slow tester's earlier attempt
    // cannot half-fill the count for a later one.
    while (this.audioKnocks.length && now - this.audioKnocks[0] > AUDIO_KNOCK_MS) {
      this.audioKnocks.shift();
    }
    if (this.audioKnocks.length < AUDIO_KNOCK_FLIPS) return;
    this.audioKnocks.length = 0;
    this.showAudioDiagnostics();
  }

  /**
   * The viewport as this frame actually sees it, one label per line.
   *
   * Exists because the HUD clip on the iPhone X has now survived two fixes
   * that were each correct against every measurable engine (the #201 watchdog
   * against stale solves, the #208 .plant floor against WebKit's metrics) —
   * which means the remaining disagreement is between the numbers this app
   * lays out FROM and the pixels the device actually shows, and only the
   * device can say where. So: every height the layout could be keyed to
   * (inner, visual, client, and all four CSS viewport units via a probe
   * element), the solver's published field band, the safe-area insets as CSS
   * resolved them, and where the bottom-anchored chrome actually ended up
   * relative to the viewport's edge. The line to look at first is `plant` —
   * a bottom beyond `inner`'s height is the clip, and whichever unit line
   * disagrees with `inner` above it is the culprit.
   */
  /** The last in-run reading sampleHudGeometry took, or null before the first
   *  run. A string, built at sample time: the panel prints it verbatim, so a
   *  crash between the run and the knock cannot lose the numbers to a live
   *  re-measure of DOM that no longer exists. */
  private hudSample: string | null = null;
  private hudSampleAt = 0;
  private hudGeometryEnabled = false;

  /**
   * While the diagnostics ruler is enabled, sample the live panel once a
   * second. Ordinary play avoids the descendant geometry scan entirely: the
   * 101-node phone HUD otherwise cost 107 rect reads and ~1ms per sample.
   *
   * Build 12 proved the resting numbers are innocent: on the Settings screen
   * every viewport height agreed (812x375, all four CSS units, insets
   * 44/44/0/21) and the .plant clamp solves to a bottom 31.5px above the
   * glass — yet the run still clips everything after the reload bar. So the
   * lie is only tellable while the run is live, and this takes the deposition:
   * the panel's rect against the live innerHeight, its computed bottom (on a
   * bleeding solve the #208 clamp's floor is the visible viewport now, so a
   * bottom of 0px is the clamp binding as designed, not a fault), the solver's
   * published band at that instant, and the panel's own inner overflow
   * (scrollHeight past clientHeight + the last child's real bottom), which
   * separates "the panel is misplaced" from "the panel clips its own tail".
   *
   * Strings and reads only, ~1Hz, wrapped: a sampler that costs a frame or
   * throws mid-run would be a worse bug than the one it is hunting.
   */
  private sampleHudGeometry(): void {
    if (!this.hudGeometryEnabled) return;
    const now = performance.now();
    if (now - this.hudSampleAt < 1000) return;
    this.hudSampleAt = now;
    try {
      const plant = this.overlay.querySelector(".plant");
      if (!plant) return;
      const r = plant.getBoundingClientRect();
      const cs = getComputedStyle(plant);
      const root = getComputedStyle(document.documentElement);
      const v = (name: string): string => root.getPropertyValue(name).trim() || "unset";
      const app = document.getElementById("app")?.getBoundingClientRect();
      // Build 14 established that direct-child rects look healthy while
      // scrollHeight balloons to 2.5x the client box — so whatever overflows
      // is DEEPER than the direct children, and this scan names it: every
      // element inside the panel, deepest rendered bottom wins. Its class and
      // computed position are the forensics; a row of the readout appearing
      // here at a bottom past the viewport IS the missing HUD.
      const name = (e: Element): string => {
        const cls = typeof e.className === "string" ? e.className.split(" ")[0] : "";
        return cls || e.tagName.toLowerCase();
      };
      let deepEl: Element = plant;
      let deep = r.bottom;
      for (const d of plant.querySelectorAll("*")) {
        const b = d.getBoundingClientRect().bottom;
        if (b > deep) { deep = b; deepEl = d; }
      }
      const dcs = deepEl === plant ? null : getComputedStyle(deepEl);
      // The panel's REAL rows — .plant__body's children, one level deeper
      // than build 14's scan looked (which is exactly why that scan missed
      // .pl-mods sitting at y 528). Falls back to the panel's own children
      // if the body ever goes away; crest decoration filtered out either way.
      const rowHost = plant.querySelector(".plant__body") ?? plant;
      const rows = [...rowHost.children]
        .filter((c) => !name(c).startsWith("plant__crest"))
        .map((c) => {
          const kr = c.getBoundingClientRect();
          return `${name(c)} ${kr.top.toFixed(0)}..${kr.bottom.toFixed(0)}`;
        })
        .join("  ");
      this.hudSample = [
        `sampled  in-run, ${(now / 1000).toFixed(0)}s after boot`,
        `inner    ${window.innerWidth}x${window.innerHeight}`,
        `app      ${app ? `top ${app.top.toFixed(1)} bottom ${app.bottom.toFixed(1)}` : "absent"}`,
        `plant    top ${r.top.toFixed(1)} bottom ${r.bottom.toFixed(1)} h ${r.height.toFixed(1)} w ${r.width.toFixed(1)}  css-bottom ${cs.bottom}`,
        `inside   scroll ${plant.scrollHeight}/${plant.clientHeight}`,
        `deepest  ${deepEl === plant ? "(none past the panel)" : `${name(deepEl)}  bottom ${deep.toFixed(1)}  pos ${dcs?.position} top ${dcs?.top} h ${dcs?.height}`}`,
        `rows     ${rows || "none"}`,
        `field    x ${v("--field-x")} y ${v("--field-y")}  w ${v("--field-w")} h ${v("--field-h")}  inset-b ${v("--inset-b")}`,
      ].join("\n");
    } catch {
      // Swallowed by design: see the doc block.
    }
  }

  private layoutDiagnostics(): string {
    try {
      const de = document.documentElement;
      const root = getComputedStyle(de);
      const cssVar = (name: string): string => root.getPropertyValue(name).trim() || "unset";
      // One probe, re-measured per unit: cheaper than four elements and the
      // probe is fixed/invisible, so nothing it does can disturb the layout
      // it is measuring.
      const probe = document.createElement("div");
      probe.style.cssText =
        "position:fixed;left:0;top:0;width:0;visibility:hidden;pointer-events:none";
      document.body.appendChild(probe);
      const unit = (h: string): number => {
        probe.style.height = h;
        return probe.getBoundingClientRect().height;
      };
      const vh = unit("100vh"), dvh = unit("100dvh"), svh = unit("100svh"), lvh = unit("100lvh");
      // Text-autosizing probe (the build-13 culprit): iOS WebKit inflates
      // small text on landscape pages unless html opts out with
      // -webkit-text-size-adjust — geometry stays truthful, so only a
      // RENDERED line's height can testify. A shaped block with real text,
      // because the autosizer skips degenerate boxes; visibility:hidden
      // still lays out. Healthy readings are ~1.2x the declared size; a
      // 10px line measuring 20px+ is the autosizer at work.
      const text = (px: number): number => {
        probe.style.width = "300px";
        probe.style.height = "auto";
        probe.style.font = `${px}px/1.2 sans-serif`;
        probe.textContent = "Xg";
        const h = probe.getBoundingClientRect().height;
        probe.textContent = "";
        return h;
      };
      const t10 = text(10), t16 = text(16);
      probe.remove();
      const rect = (sel: string): string => {
        const el = document.querySelector(sel);
        if (!el) return "absent";
        const r = el.getBoundingClientRect();
        return `top ${r.top.toFixed(1)} bottom ${r.bottom.toFixed(1)} h ${r.height.toFixed(1)}`;
      };
      const plant = document.querySelector(".plant");
      const vv = window.visualViewport;
      return [
        `inner    ${window.innerWidth}x${window.innerHeight}  dpr ${window.devicePixelRatio}`,
        `visual   ${vv
          ? `${vv.width.toFixed(1)}x${vv.height.toFixed(1)}  off ${vv.offsetLeft.toFixed(1)},${vv.offsetTop.toFixed(1)}  scale ${vv.scale}`
          : "absent"}`,
        `client   ${de.clientWidth}x${de.clientHeight}  screen ${screen.width}x${screen.height}`,
        `units    vh ${vh.toFixed(1)}  dvh ${dvh.toFixed(1)}  svh ${svh.toFixed(1)}  lvh ${lvh.toFixed(1)}`,
        `text     10px line ${t10.toFixed(1)}  16px line ${t16.toFixed(1)}  (healthy ~12/19.2)`,
        `insets   t ${cssVar("--inset-t")}  r ${cssVar("--inset-r")}  b ${cssVar("--inset-b")}  l ${cssVar("--inset-l")}`,
        `field    y ${cssVar("--field-y")}  h ${cssVar("--field-h")}  gutter-b ${cssVar("--gutter-b")}  zoom ${cssVar("--chrome-zoom")}`,
        `plant    ${rect(".plant")}${plant ? `  css-bottom ${getComputedStyle(plant).bottom}` : ""}`,
        `screen   ${rect(".screen")}`,
        `scroll   y ${window.scrollY}  bodyH ${document.body.scrollHeight}`,
      ].join("\n");
    } catch (err) {
      return `layout diagnostics failed: ${String(err)}`;
    }
  }

  /**
   * A screen ruler for one photograph, toggled by the same knock that opens
   * the diagnostics panel (on with one knock, off with the next).
   *
   * WHAT IT SETTLES. Three builds of viewport metrics on the iPhone X read
   * innocent while the HUD stayed broken, which leaves a class of fault no
   * web API can testify about: the native layer presenting the page displaced
   * or scaled relative to the glass. Every line here is position:fixed at a
   * known LAYOUT-viewport coordinate — so one photo of the glass answers it:
   * if the magenta line sits exactly on the screen's bottom edge, all 375 CSS
   * rows are visible and the fault is inside the page; if it is missing or
   * floating, the presentation itself is off and by how much (count the
   * 50px ticks). The dashed outline is .plant's border box (via a stylesheet
   * rule so it survives every overlay remount): rows drawn outside the dashes
   * convict the panel's interior, dashes cut by the glass convict the glass.
   *
   * Survives screen changes on purpose (appended to body, nothing removes it
   * but the next knock): the tester knocks in Settings, plays a bay with the
   * ruler up, and photographs the game itself.
   */
  private toggleGeoRuler(): boolean {
    const old = document.getElementById("geo-ruler");
    if (old) { old.remove(); return false; }
    const ruler = document.createElement("div");
    ruler.id = "geo-ruler";
    ruler.style.cssText =
      "position:fixed;inset:0;z-index:2147483646;pointer-events:none;" +
      "font:9px/1 ui-monospace,Menlo,monospace;color:#0ff";
    const line = (css: string, label?: string): void => {
      const el = document.createElement("div");
      el.style.cssText = `position:fixed;pointer-events:none;${css}`;
      if (label) el.textContent = label;
      ruler.appendChild(el);
    };
    const h = window.innerHeight;
    for (let y = 0; y <= h; y += 50) {
      line(`left:0;right:0;top:${y}px;height:1px;background:rgba(0,255,255,0.55)`);
      line(`left:90px;top:${Math.min(y + 2, h - 12)}px;color:#0ff`, `y=${y}`);
    }
    // The two verdict lines: the layout viewport's bottom edge, and the
    // inset floor above it.
    line("left:0;right:0;bottom:0;height:3px;background:#f0f", "");
    line(`left:150px;top:${h - 14}px;color:#f0f`, `bottom edge (y=${h})`);
    line("left:0;right:0;bottom:var(--inset-b,0px);height:1px;background:rgba(0,255,0,0.8)");
    // Side-inset verticals (the notch bands in landscape).
    line("top:0;bottom:0;left:44px;width:1px;background:rgba(255,255,0,0.4)");
    line("top:0;bottom:0;right:44px;width:1px;background:rgba(255,255,0,0.4)");
    const style = document.createElement("style");
    style.textContent = ".plant{outline:2px dashed #f0f !important;outline-offset:0}";
    ruler.appendChild(style);
    document.body.appendChild(ruler);
    return true;
  }

  /**
   * The panel itself: built here, styled here, removed here.
   *
   * SELF-CONTAINED ON PURPOSE, and that is a boundary rather than a shortcut.
   * screens.ts renders the game's screens and app.css styles them; a tester
   * affordance that only ever appears when someone knocks four times on a
   * toggle has no business adding a template to one or a rule to the other,
   * where it would sit in everyone's way forever to be read once a release.
   * Inline styles, one element, no class names to collide with, and the whole
   * thing gone from the DOM on the next tap.
   *
   * Monospace and pre-wrapped because the snapshot is a column of aligned
   * labels (audioDiagnostics builds it that way) and a proportional font turns
   * it into a paragraph. Highest z-index in the app and pinned to the layout
   * viewport so it clears the HUD, the rail and the notch inset alike — this
   * is meant to be legible from a phone held at arm's length and photographed.
   */
  private showAudioDiagnostics(): void {
    // A second knock while the panel is up replaces it rather than stacking a
    // second copy underneath — the tester is asking for a FRESH reading.
    document.getElementById("audio-diag")?.remove();
    const box = document.createElement("div");
    box.id = "audio-diag";
    box.setAttribute("role", "status");
    box.style.cssText = [
      "position:fixed", "inset:0", "z-index:2147483647",
      // TOP-ALIGNED AND SCROLLABLE, not centred. The snapshot grew a trace and
      // a per-asset failure list, and centred content taller than the viewport
      // overflows in BOTH directions — the first lines, which are the ones that
      // matter, end up above the top of a box that cannot be scrolled back to.
      "padding:20px", "box-sizing:border-box",
      "overflow:auto", "-webkit-overflow-scrolling:touch",
      "background:rgba(4,8,12,0.94)",
      "font:11px/1.4 ui-monospace,SFMono-Regular,Menlo,Consolas,monospace",
      "color:#cfe9ff", "white-space:pre-wrap", "word-break:break-word",
      // The panel is the dismiss target, so it must take the tap that a
      // pointer-events:none decoration would let through to the toggle
      // underneath — which would count as a fifth flip.
      "pointer-events:auto",
      // Selectable on purpose: a tester who can reach a share sheet can send
      // the text instead of a photograph of it.
      "-webkit-user-select:text", "user-select:text",
    ].join(";");
    // textContent, not innerHTML. Every line of this comes from a failure
    // message that may quote a URL or an engine's own error text, and none of
    // it is markup this app wrote.
    //
    // The layout section rides along because this panel is the only debug
    // surface a tester without a Mac can reach: iOS's remote Web Inspector
    // needs desktop Safari, so "read getComputedStyle(...) off the console"
    // is not an instruction the one test device's owner can follow. Same
    // knock, both snapshots, one photograph.
    const rulerOn = this.toggleGeoRuler();
    this.hudGeometryEnabled = rulerOn;
    // The build id rides along so a photograph of this panel names the build
    // it came from — same guarded read as screens.ts's .build-tag, same
    // reasons for both fallbacks.
    const build = typeof import.meta.env !== "undefined"
      ? ((import.meta.env.VITE_BUILD_ID as string | undefined) ?? "dev") : "dev";
    box.textContent = `[build] ${build}\n\n[audio] diagnostics\n\n${audioDiagnostics()}`
      + `\n\n[layout]\n${this.layoutDiagnostics()}`
      + `\n\n[hud, last in-run sample]\n${this.hudSample
        ?? "none yet — enable the ruler, play a bay, then knock again"}`
      + `\n\n[ruler] ${rulerOn
        ? "ON — close this panel, play, and photograph the game with the grid up"
        : "off (knock again to draw it)"}`
      + "\n\ntap to close — drag to scroll";
    // A TAP CLOSES, A DRAG SCROLLS. Closing on pointerdown was the first shape
    // of this and it made the panel unreadable the moment the snapshot grew a
    // trace: every attempt to scroll the list dismissed it on the first touch.
    // So the decision waits for the release and asks whether the finger stayed
    // put — the same distinction main.ts already draws for a press inside a
    // scroller (see pressFeedback).
    const SLOP = 10;
    let down: { x: number; y: number; top: number } | null = null;
    box.addEventListener("pointerdown", (e: PointerEvent) => {
      // Stopped here: the app's own press handlers sit on the overlay and the
      // window, and a touch meant for this panel must not blip a button the
      // player cannot see behind it.
      e.stopPropagation();
      down = { x: e.clientX, y: e.clientY, top: box.scrollTop };
    }, { capture: true });
    box.addEventListener("pointerup", (e: PointerEvent) => {
      e.stopPropagation();
      const from = down;
      down = null;
      if (!from) return;
      if (Math.abs(e.clientX - from.x) > SLOP || Math.abs(e.clientY - from.y) > SLOP) return;
      if (box.scrollTop !== from.top) return; // momentum scrolling counts as a drag
      box.remove();
    }, { capture: true });
    document.body.appendChild(box);
  }

  /**
   * THE OFFER, WHICH IS NOT THE STORE.
   *
   * Every "Buy Full Game" in the game comes through here now — the menu
   * chip, the Settings row, a tap on a paywalled tower floor, the Contracts
   * cap's door — and what it opens is screens.ts's previewScreen, not
   * RevenueCat's sheet. That sheet is configured in a dashboard and can say
   * nothing about this game; the four words on the button that opened it were
   * the whole pitch for seven Tiers, six materials and an unmetered board. The
   * preview says what the entitlement opens and then offers the store.
   *
   * A NO-OP FOR AN OWNER, which is what it was before: the entitled surfaces
   * render a ★ badge rather than a button, so reaching this at all means a
   * route the DOM could not police (a stale screen, a pad press landing on a
   * re-rendered button) — and the honest answer to "sell me a thing I own" is
   * still nothing. `isDesktop` counts as owning it, same as everywhere else
   * this asks (fullGame).
   *
   * The RETURN is captured here rather than inside the sheet because this is
   * the only place that knows what was interrupted.
   */
  private offerFullGame(): void {
    if (this.fullGame()) return;
    this.previewReturn = this.state;
    this.previewNote = null;
    this.setState("preview");
  }

  /**
   * The preview's primary: the store, gated the way the tower already gates it.
   *
   * NO STORE, NO SHEET — presentPaywall returns silently while the SDK is
   * unconfigured (no key in this build, configure failed, first launch
   * offline), so calling it blind answers a deliberate press with nothing at
   * all. pickTier refuses that case in words (noteStoreUnavailable); this is
   * the same refusal on the button the player actually pressed, which is the
   * argument that method's own note makes about the tower.
   *
   * The web branch is NOT a store failure and must not be caught here: on web
   * purchasesReady() is true once the SDK configures, and onPaywall's own
   * accounts-before-purchase detour handles a signed-out player from there.
   */
  private onPreviewBuy(): void {
    if (!purchasesReady()) {
      this.previewNote = S.STORE_UNAVAILABLE_TEXT;
      this.renderOverlay();
      return;
    }
    void this.onPaywall();
  }

  /** The paywall itself is native UI configured in the RevenueCat dashboard —
   *  the re-render comes from the entitlement listener, so there's nothing to
   *  do here but celebrate. */
  private async onPaywall(): Promise<void> {
    if (!isNative && !this.auth.user) {
      // The gate remembers what it interrupted; onAccountSignIn resumes it.
      // Written BEFORE setState, which leaves it alone for "account" and
      // clears it for every other destination.
      this.paywallReturn = this.state;
      this.setState("account");
      return;
    }
    if (await presentPaywall()) void successHaptic();
  }

  /** Sign-in, and — when this visit to the account screen was the tier gate
   *  interrupting a purchase — the purchase it interrupted.
   *
   *  A sign-in started from Settings → Player Account has no pending
   *  destination and so lands nowhere, which is the honest answer: nothing was
   *  interrupted, and taking that player to a paywall would be the screen
   *  selling to somebody who came to read their own account. A cancelled or
   *  failed sign-in drops the destination for the same reason — the player did
   *  not sign in, so there is nothing to resume onto. */
  private async onAccountSignIn(provider: "google" | "apple"): Promise<void> {
    if (this.accountBusy) return;
    const btn = this.overlay.querySelector<HTMLButtonElement>(`[data-action="account-${provider}"]`);
    this.accountBusy = true;
    // F4: every attempt starts from a clean line. Without this a sign-in that
    // failed and then succeeded would be re-rendered by onAuthChange with the
    // previous failure still printed under the new state.
    this.accountError = null;
    if (btn) btn.disabled = true;
    try {
      await signIn(provider);
    } catch (err) {
      console.warn("[auth] sign-in failed", err);
      // F4: SAY SO. This used to be the warn and nothing else, which on screen
      // is a button that did nothing — and the player is usually here on an
      // errand (the web tier gate sends them to sign in before a purchase), so
      // the silence strands the purchase as well as the sign-in. The one
      // failure that stays silent is the player closing the provider's own
      // sheet: they already know they did that.
      this.accountError = isUserCancelled(err) ? null : S.ACCOUNT_SIGN_IN_FAILED_TEXT;
      // The line is STATE the screen renders from, and nothing else on this
      // path re-renders after a failure — a SUCCESS is re-rendered by
      // onAuthChange, which never runs when signIn threw.
      if (this.state === "account") this.renderOverlay();
      this.paywallReturn = null;
      return;
    } finally {
      // Unconditional: on success onAuthChange has replaced the screen and
      // this node is detached, so the write is a no-op there.
      this.accountBusy = false;
      if (btn) btn.disabled = false;
    }
    const back = this.paywallReturn;
    this.paywallReturn = null;
    if (back === null) return;
    // The identify onAuthChange just started, before the paywall can take a
    // payment against the customer it is moving off (see `identifying`).
    await this.identifying;
    // …and the player may have walked out during it. Re-asked rather than
    // assumed, the same guard onSealBreak opens with: a resume is only a resume
    // while the screen it is resuming FROM is still up.
    if (this.state !== "account") return;
    this.setState(back);
    void this.onPaywall();
  }

  /** F4: sign-out, with the same failure line the other two presses on this
   *  panel carry — and the same one-at-a-time guard, which it was the only
   *  account action without. A sign-out that threw used to be a console.warn
   *  and a screen that did not change, which reads as the button being dead.
   *
   *  NO CANCEL BRANCH, and that is not an omission: auth.ts's signOut opens no
   *  provider sheet (its logout call is best-effort and swallowed in there),
   *  so there is nothing for the player to close and isUserCancelled can never
   *  be true here. A branch for it would be a comment about a path that cannot
   *  happen. Success needs no render of its own — onAuthChange replaces the
   *  screen. */
  private async onAccountSignOut(): Promise<void> {
    // F4: one account action at a time, and the button held shut while it
    // runs — the rule the other two presses on this panel already followed.
    if (this.accountBusy) return;
    const btn = this.overlay.querySelector<HTMLButtonElement>('[data-action="account-signout"]');
    this.accountBusy = true;
    this.accountError = null;
    if (btn) btn.disabled = true;
    try {
      await signOut();
    } catch (err) {
      console.warn("[auth] sign-out failed", err);
      if (this.state !== "account") return;
      this.accountError = S.ACCOUNT_SIGN_OUT_FAILED_TEXT;
      this.renderOverlay();
    } finally {
      this.accountBusy = false;
      if (btn) btn.disabled = false;
    }
  }

  /** Opens the deletion notice (screens.ts's accountDeleteModal) — a state of
   *  its own, on the seal notice's pattern, rather than a `window.confirm`.
   *
   *  Guarded on actually being signed in: the panel is only reachable from the
   *  signed-in face of the account screen, and deleteAccount throws without a
   *  user, so a stale card must not be able to open a question whose only
   *  honest answer is already "nothing to delete". */
  private requestAccountDelete(): void {
    if (this.state !== "account" || !this.auth.user) return;
    this.setState("account-delete");
  }

  /** The notice's two answers. "Keep Account" hands the account screen back;
   *  "Delete Account" does what the button that opened the panel meant. */
  private onAccountDeleteAnswer(go: boolean): void {
    if (this.state !== "account-delete") return;
    if (!go) {
      this.setState("account");
      return;
    }
    void this.onAccountDelete();
  }

  /** The deletion itself. Success lands on Settings — the account screen's own
   *  door, and the screen the player is now signed out on; a failure hands the
   *  account screen back rather than leaving the confirmation up, so the panel
   *  can never be the thing standing between a player and a retry — WITH A
   *  LINE SAYING SO. It used to hand the screen back mute, which read as the
   *  button having done nothing; the one failure that stays mute is the
   *  player closing the provider's sheet, which the notice now warns is
   *  coming and which they already know they did.
   *
   *  BOTH LANDINGS RE-ASK THE STATE, the guard onAccountSignIn opens its resume
   *  with: deleteAccount waits on a provider sheet and a network round trip,
   *  and a player who walked out of the notice during either was being dropped
   *  onto Settings — or back onto the account screen — from wherever they had
   *  got to. */
  private async onAccountDelete(): Promise<void> {
    if (this.accountBusy) return;
    const btn = this.overlay.querySelector<HTMLButtonElement>('[data-action="account-delete-go"]');
    this.accountBusy = true;
    if (btn) btn.disabled = true;
    try {
      await deleteAccount();
      if (this.state !== "account-delete") return;
      this.setState("settings");
    } catch (err) {
      console.warn("[auth] account deletion failed", err);
      if (this.state !== "account-delete") return;
      this.accountError = isUserCancelled(err) ? null : S.ACCOUNT_DELETE_FAILED_TEXT;
      this.setState("account");
    } finally {
      this.accountBusy = false;
      if (btn) btn.disabled = false;
    }
  }

  /** F6: run a failed sign-in initialise again (auth.ts's retryAuthInit).
   *
   *  No re-render of its own: retryAuthInit publishes through onAuthChange
   *  either way, and this app's listener already re-renders the account
   *  screen — so a retry that succeeds redraws with the provider buttons on
   *  it, and one that fails redraws the same retryable face. The button is
   *  held shut for the attempt on the same one-at-a-time rule the rest of this
   *  panel's controls take, since initialize is a network round trip. */
  private async onAccountRetry(): Promise<void> {
    if (this.accountBusy) return;
    const btn = this.overlay.querySelector<HTMLButtonElement>('[data-action="account-retry"]');
    this.accountBusy = true;
    if (btn) btn.disabled = true;
    // initAuth swallows its own failures and republishes either way, so this
    // catch is for the paths it cannot own — a listener throwing during the
    // publish — rather than for the initialise itself. `void` at the call site
    // means an escaped rejection would be an unhandled one.
    try { this.auth = await retryAuthInit(); }
    catch (err) { console.warn("[auth] sign-in retry failed", err); }
    finally {
      this.accountBusy = false;
      if (btn) btn.disabled = false;
    }
  }

  /** Restore is the one store action with no UI of its own, so it has to say
   *  something itself — a silent no-op reads as a broken button. */
  private async onRestore(): Promise<void> {
    const btn = this.overlay.querySelector<HTMLButtonElement>("#restore-btn");
    if (btn) { btn.disabled = true; btn.textContent = "Restoring…"; }
    const restored = await restorePurchases();
    if (restored) void successHaptic();
    // Reset the button unconditionally.
    //
    // This used to return early on success and let the entitlement listener
    // re-render the panel. That only works when the entitlement actually
    // CHANGES: setUnlimited() short-circuits when the value is unchanged, so
    // restoring while already entitled — a player tapping Restore to check,
    // which is the common case — fired no listener, re-rendered nothing, and
    // left the button disabled on "Restoring…" permanently. Verified on device
    // against RevenueCat's Test Store: restorePurchases() resolved in 10ms with
    // the entitlement active while the button hung for as long as it was
    // watched.
    //
    // When the listener DOES fire it replaces the panel, so this node is
    // detached by then and the write below is a harmless no-op.
    if (btn) {
      btn.disabled = false;
      // F5: three outcomes, three faces — `null` is the store failing to
      // answer at all, which used to be reported as "Nothing to restore" to
      // players who had paid. `if (restored)` above is already the right test
      // for it: null does not celebrate.
      btn.textContent = S.restoreResultText(restored);
    }
  }

  /** Post the score, and mark the row done ONLY once the Worker has said so.
   *  It used to mark itself done before the request: a post that failed —
   *  no signal, a Worker down — left a greyed Submit nobody could press again
   *  over a board that then read "be the first!", and the score was gone. */
  private async onSubmitScore(): Promise<void> {
    const g = this.game;
    if (!g || this.submitted || this.submitting) return;
    const input = this.overlay.querySelector<HTMLInputElement>("#name-input");
    const name = (input?.value || loadName() || "ACE").toUpperCase().slice(0, 12);
    saveName(name);
    const row = this.overlay.querySelector("#submit-row");
    const btn = row?.querySelector<HTMLButtonElement>("button") ?? null;
    const note = this.overlay.querySelector<HTMLElement>("#submit-note");
    // Held shut for the request's duration rather than marked done: a second
    // tap mid-flight is the same score twice, and a failure has to hand the
    // button back.
    this.submitting = true;
    if (btn) btn.disabled = true;
    const lines = (this.run?.linesTotal ?? 0) + g.linesTotal;
    // The board the RUN was flown on. A Tier S score never touches the Deep
    // Run board, and a Skydeck score never touches Tier 10's — see lib/api.ts's
    // board note for why that is the one thing this call must not get wrong.
    const board = this.runBoard();
    // …and the day, which only the roof has. Off the RUN (its dealt day), so a
    // run that crossed UTC midnight is still filed against the seed it flew.
    const day = this.boardDay();
    // `level` is the bay the run actually reached. Every client sent a literal 1
    // until tier boards landed, which is what made the column look like a free
    // partition key to three separate branches at once.
    const bay = (this.run?.levelIndex ?? 0) + 1;
    const score = this.finalScore(g, this.state === "won");
    const res = await submitScore(name, score, board, bay, lines, day);
    this.submitting = false;
    if (btn) btn.disabled = false;
    if (res === null) {
      // The row stays live and says why. The cache is left alone: whatever the
      // board showed before the tap is still the truest thing known about it.
      if (note) { note.textContent = S.SUBMIT_FAILED_TEXT; note.hidden = false; }
      return;
    }
    this.submitted = true;
    row?.classList.add("done");
    if (note) note.hidden = true;
    // The Worker's reply is the board's top ten, and a run that ranked 23rd
    // is not in it — renderBoardRows draws this row when that slice has none
    // by the player's name. The rank is the Worker's: a place on the board it
    // just wrote, and the one number the client cannot derive for itself.
    this.lastSubmit = {
      board, day, rank: res.rank,
      entry: { name, score, mark: board, level: bay, lines, created_at: Date.now() },
    };
    // Committed, not set: this moves the board's epoch, so the fetch
    // finishRun started before the card was up cannot land over these rows.
    this.boards.commit(board, day, res.scores);
    this.renderBoardRows(name);
    void successHaptic();
  }
}

void initializeDesktopSave().then(() => new App(document.getElementById("app")!)).catch(error => {
  console.error("Desktop progress initialization failed", error);
});
