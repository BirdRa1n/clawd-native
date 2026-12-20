# Temas embutidos

> Gerado por `tools/extract-catalog.cjs` a partir do clawd-on-desk 1.7.0 (commit `e911c8b0c147fa92ca093ed2f65662915cd2d77a`). Não edite à mão.

Os `theme.json` originais estão em `reference/themes/`.

## Calico (`calico`)

Campos: `schemaVersion`, `name`, `author`, `version`, `description`, `customization`, `viewBox`, `layout`, `eyeTracking`, `roamFlipAssets`, `states`, `workingTiers`, `jugglingTiers`, `idleAnimations`, `displayHintMap`, `timings`, `hitBoxes`, `wideHitboxFiles`, `sleepingHitboxFiles`, `reactions`, `miniMode`, `transitions`, `sounds`, `objectScale`

| Grupo | Nome | Valor |
|---|---|---|
| estado | idle | ["calico-idle-follow.svg"] |
| estado | roam | ["calico-roam-crabwalk.apng"] |
| estado | yawning | ["calico-yawning.apng"] |
| estado | dozing | ["calico-dozing.apng"] |
| estado | collapsing | ["calico-collapsing.apng"] |
| estado | thinking | ["calico-thinking.apng"] |
| estado | working | ["calico-working-typing.apng"] |
| estado | juggling | ["calico-working-juggling.apng"] |
| estado | sweeping | ["calico-working-sweeping.apng"] |
| estado | error | ["calico-error.apng"] |
| estado | attention | ["calico-happy.apng"] |
| estado | notification | ["calico-notification.apng"] |
| estado | carrying | ["calico-working-carrying.apng"] |
| estado | sleeping | ["calico-sleeping.apng"] |
| estado | waking | ["calico-waking.apng"] |
| mini | mini-idle | ["calico-mini-idle.apng"] |
| mini | mini-alert | ["calico-mini-alert.apng"] |
| mini | mini-happy | ["calico-mini-happy.apng"] |
| mini | mini-enter | ["calico-mini-enter.apng"] |
| mini | mini-peek | ["calico-mini-peek.apng"] |
| mini | mini-crabwalk | ["calico-mini-crabwalk.apng"] |
| mini | mini-enter-sleep | ["calico-mini-sleep.apng"] |
| mini | mini-sleep | ["calico-mini-sleep.apng"] |
| workingTiers | 3 | {"minSessions":3,"file":"calico-working-building.apng"} |
| workingTiers | 2 | {"minSessions":2,"file":"calico-working-juggling.apng"} |
| workingTiers | 1 | {"minSessions":1,"file":"calico-working-typing.apng"} |
| jugglingTiers | 2 | {"minSessions":2,"file":"calico-working-conducting.apng"} |
| jugglingTiers | 1 | {"minSessions":1,"file":"calico-working-juggling.apng"} |
| idleAnimations |  | {"file":"calico-idle.apng","duration":5200} |
| reactions | drag | {"file":"calico-react-drag.apng"} |
| reactions | clickLeft | {"file":"calico-react-poke.apng","duration":2500} |
| reactions | clickRight | {"file":"calico-react-poke.apng","duration":2500} |
| displayHintMap | clawd-working-building.svg | "calico-working-building.apng" |
| displayHintMap | clawd-working-typing.svg | "calico-working-typing.apng" |
| displayHintMap | clawd-headphones-groove.svg | "calico-working-juggling.apng" |
| displayHintMap | clawd-working-juggling.svg | "calico-working-juggling.apng" |
| displayHintMap | clawd-working-conducting.svg | "calico-working-conducting.apng" |
| displayHintMap | clawd-working-thinking.svg | "calico-thinking.apng" |
| timings | minDisplay | {"attention":5000,"error":5000,"sweeping":5500,"notification":5200,"carrying":3000,"working":1000,"thinking":1000} |
| timings | autoReturn | {"attention":5000,"error":5000,"sweeping":300000,"notification":5200,"carrying":3000} |
| timings | dndSkipYawn | true |
| timings | collapseDuration | 5200 |
| timings | yawnDuration | 8000 |
| timings | wakeDuration | 5800 |
| timings | deepSleepTimeout | 600000 |
| timings | mouseIdleTimeout | 20000 |
| timings | mouseSleepTimeout | 60000 |
| sounds | complete | "complete.mp3" |
| sounds | confirm | "confirm.mp3" |

## Clawd (`clawd`)

Campos: `schemaVersion`, `name`, `author`, `version`, `description`, `repo`, `rendering`, `customization`, `viewBox`, `layout`, `eyeTracking`, `states`, `workingTiers`, `jugglingTiers`, `idleAnimations`, `idleEasterEggs`, `displayHintMap`, `completionVisualMap`, `updateVisuals`, `timings`, `hitBoxes`, `fileViewBoxes`, `fileHitBoxes`, `wideHitboxFiles`, `sleepingHitboxFiles`, `reactions`, `miniMode`, `sounds`, `objectScale`

| Grupo | Nome | Valor |
|---|---|---|
| estado | idle | ["clawd-idle-follow.svg"] |
| estado | roam | ["clawd-mini-crabwalk.svg"] |
| estado | yawning | ["clawd-idle-yawn.svg"] |
| estado | dozing | ["clawd-idle-doze.svg"] |
| estado | collapsing | ["clawd-collapse-sleep.svg"] |
| estado | thinking | ["clawd-working-thinking.svg"] |
| estado | working | ["clawd-working-typing.svg"] |
| estado | juggling | ["clawd-headphones-groove.svg"] |
| estado | sweeping | ["clawd-working-sweeping.svg"] |
| estado | error | ["clawd-error.svg"] |
| estado | attention | ["clawd-happy.svg"] |
| estado | notification | ["clawd-notification.svg"] |
| estado | carrying | ["clawd-working-carrying.svg"] |
| estado | sleeping | ["clawd-sleeping.svg"] |
| estado | waking | ["clawd-wake.svg"] |
| estado | dizzy | ["clawd-dizzy.svg"] |
| mini | mini-idle | ["clawd-mini-idle.svg"] |
| mini | mini-alert | ["clawd-mini-alert.svg"] |
| mini | mini-happy | ["clawd-mini-happy.svg"] |
| mini | mini-enter | ["clawd-mini-enter.svg"] |
| mini | mini-peek | ["clawd-mini-peek.svg"] |
| mini | mini-working | ["clawd-mini-typing.svg"] |
| mini | mini-crabwalk | ["clawd-mini-crabwalk.svg"] |
| mini | mini-enter-sleep | ["clawd-mini-enter-sleep.svg"] |
| mini | mini-sleep | ["clawd-mini-sleep.svg"] |
| workingTiers | 3 | {"minSessions":3,"file":"clawd-working-building.svg"} |
| workingTiers | 2 | {"minSessions":2,"file":"clawd-headphones-groove.svg"} |
| workingTiers | 1 | {"minSessions":1,"file":"clawd-working-typing.svg"} |
| jugglingTiers | 2 | {"minSessions":2,"file":"clawd-working-juggling.svg"} |
| jugglingTiers | 1 | {"minSessions":1,"file":"clawd-headphones-groove.svg"} |
| idleAnimations |  | {"file":"clawd-idle-look.svg","duration":6500} |
| idleAnimations |  | {"file":"clawd-idle-bubble.svg","duration":13500,"mirrorOnRightSide":true} |
| idleAnimations |  | {"file":"clawd-idle-reading.svg","duration":14000} |
| idleEasterEggs |  | {"file":"clawd-outlaw-bender.svg","duration":15000,"chance":0.5,"cooldownMs":1800000,"requiresAccessories":{"head":"western-cowboy-hat","mouth":"cigarette"}} |
| reactions | drag | {"file":"clawd-react-drag.svg"} |
| reactions | clickLeft | {"file":"clawd-react-left.svg","duration":2500} |
| reactions | clickRight | {"file":"clawd-react-right.svg","duration":2500} |
| reactions | annoyed | {"file":"clawd-react-annoyed.svg","duration":3500} |
| reactions | double | {"files":["clawd-react-double.svg","clawd-react-double-jump.svg"],"duration":3500} |
| displayHintMap | claude-design | "clawd-designing.svg" |
| displayHintMap | clawd-working-building.svg | "clawd-working-building.svg" |
| displayHintMap | clawd-working-typing.svg | "clawd-working-typing.svg" |
| displayHintMap | clawd-headphones-groove.svg | "clawd-headphones-groove.svg" |
| displayHintMap | clawd-working-juggling.svg | "clawd-working-juggling.svg" |
| displayHintMap | clawd-working-conducting.svg | "clawd-working-juggling.svg" |
| displayHintMap | clawd-idle-reading.svg | "clawd-idle-reading.svg" |
| displayHintMap | clawd-idle-bubble.svg | "clawd-idle-bubble.svg" |
| displayHintMap | clawd-working-debugger.svg | "clawd-working-debugger.svg" |
| displayHintMap | clawd-working-thinking.svg | "clawd-working-thinking.svg" |
| timings | minDisplay | {"attention":4000,"error":5000,"sweeping":5500,"notification":5000,"carrying":3000,"working":1000,"thinking":1000} |
| timings | autoReturn | {"attention":4000,"error":5000,"sweeping":300000,"notification":5000,"carrying":3000,"dizzy":6000} |
| timings | yawnDuration | 3000 |
| timings | wakeDuration | 1500 |
| timings | deepSleepTimeout | 600000 |
| timings | mouseIdleTimeout | 20000 |
| timings | mouseSleepTimeout | 60000 |
| sounds | complete | "complete.mp3" |
| sounds | confirm | "confirm.mp3" |
| updateVisuals | checking | "clawd-working-debugger.svg" |

## Cloudling (`cloudling`)

Campos: `schemaVersion`, `name`, `author`, `version`, `description`, `customization`, `viewBox`, `fileViewBoxes`, `layout`, `trustedRuntime`, `eyeTracking`, `states`, `sleepSequence`, `rendering`, `workingTiers`, `jugglingTiers`, `idleAnimations`, `displayHintMap`, `updateVisuals`, `timings`, `hitBoxes`, `wideHitboxFiles`, `sleepingHitboxFiles`, `reactions`, `miniMode`, `objectScale`

| Grupo | Nome | Valor |
|---|---|---|
| estado | idle | ["cloudling-idle.svg"] |
| estado | roam | ["cloudling-mini-crabwalk.svg"] |
| estado | yawning | ["cloudling-idle-to-dozing.svg"] |
| estado | dozing | ["cloudling-dozing.svg"] |
| estado | collapsing | ["cloudling-dozing-to-sleeping.svg"] |
| estado | thinking | ["cloudling-thinking.svg"] |
| estado | working | ["cloudling-typing.svg"] |
| estado | juggling | ["cloudling-juggling.svg"] |
| estado | attention | ["cloudling-attention.svg"] |
| estado | notification | ["cloudling-notification.svg"] |
| estado | error | ["cloudling-error.svg"] |
| estado | sweeping | ["cloudling-sweeping.svg"] |
| estado | carrying | ["cloudling-carrying.svg"] |
| estado | sleeping | ["cloudling-sleeping.svg"] |
| estado | waking | ["cloudling-sleeping-to-idle.svg"] |
| mini | mini-idle | ["cloudling-mini-idle.svg"] |
| mini | mini-alert | ["cloudling-mini-alert.svg"] |
| mini | mini-happy | ["cloudling-mini-happy.svg"] |
| mini | mini-enter | ["cloudling-mini-enter-roll-in.svg"] |
| mini | mini-peek | ["cloudling-mini-peek.svg"] |
| mini | mini-working | ["cloudling-mini-typing.svg"] |
| mini | mini-crabwalk | ["cloudling-mini-crabwalk.svg"] |
| mini | mini-enter-sleep | ["cloudling-mini-enter-sleep.svg"] |
| mini | mini-sleep | ["cloudling-mini-sleep.svg"] |
| workingTiers | 3 | {"minSessions":3,"file":"cloudling-building.svg"} |
| workingTiers | 2 | {"minSessions":2,"file":"cloudling-juggling.svg"} |
| workingTiers | 1 | {"minSessions":1,"file":"cloudling-typing.svg"} |
| jugglingTiers | 2 | {"minSessions":2,"file":"cloudling-conducting.svg"} |
| jugglingTiers | 1 | {"minSessions":1,"file":"cloudling-juggling.svg"} |
| idleAnimations |  | {"file":"cloudling-idle-reading.svg","duration":14000} |
| reactions | drag | {"file":"cloudling-react-drag.svg"} |
| displayHintMap | clawd-working-building.svg | "cloudling-building.svg" |
| displayHintMap | clawd-working-typing.svg | "cloudling-typing.svg" |
| displayHintMap | clawd-headphones-groove.svg | "cloudling-juggling.svg" |
| displayHintMap | clawd-working-juggling.svg | "cloudling-juggling.svg" |
| displayHintMap | clawd-working-conducting.svg | "cloudling-conducting.svg" |
| displayHintMap | clawd-working-thinking.svg | "cloudling-thinking.svg" |
| timings | minDisplay | {"attention":3660,"error":5000,"sweeping":5500,"notification":2600,"carrying":4500,"working":1000,"thinking":1000} |
| timings | autoReturn | {"attention":3660,"error":5000,"sweeping":300000,"notification":2600,"carrying":4500} |
| timings | yawnDuration | 9030 |
| timings | collapseDuration | 4700 |
| timings | wakeDuration | 3650 |
| timings | dndSleepTransitionSvg | "cloudling-idle-to-sleeping.svg" |
| timings | dndSleepTransitionDuration | 4850 |
| timings | deepSleepTimeout | 600000 |
| timings | mouseIdleTimeout | 20000 |
| timings | mouseSleepTimeout | 60000 |
| updateVisuals | checking | "cloudling-thinking.svg" |

## My Theme (`template`)

Campos: `_comment`, `_scaffoldOnly`, `schemaVersion`, `name`, `author`, `version`, `description`, `_comment_license`, `_comment_customization`, `customization`, `viewBox`, `layout`, `eyeTracking`, `states`, `_comment_optional_states`, `sleepSequence`, `workingTiers`, `jugglingTiers`, `idleAnimations`, `timings`, `hitBoxes`, `sleepingHitboxFiles`, `reactions`, `sounds`, `miniMode`, `objectScale`

| Grupo | Nome | Valor |
|---|---|---|
| estado | _comment | "Each state can be an array of filenames or an object like { files: [...], fallbackTo: \"attention\" }. SVG, GIF, APNG, WebP, PNG, JPG, JPEG all work. Only eyeTracking.states entries MUST be SVG." |
| estado | idle | ["idle-follow.svg"] |
| estado | thinking | ["thinking.gif"] |
| estado | working | ["typing.gif"] |
| estado | juggling | ["juggling.gif"] |
| estado | error | {"fallbackTo":"attention"} |
| estado | attention | ["happy.gif"] |
| estado | notification | ["notification.gif"] |
| estado | sleeping | ["sleeping.gif"] |
| estado | waking | ["waking.gif"] |
| workingTiers | 3 | {"_comment":"Show different animations based on concurrent session count","minSessions":3,"file":"building.gif"} |
| workingTiers | 2 | {"minSessions":2,"file":"juggling.gif"} |
| workingTiers | 1 | {"minSessions":1,"file":"typing.gif"} |
| jugglingTiers | 2 | {"_comment":"Optional subagent-specific overrides. minSessions counts live subagents here, despite the legacy field name. Omit this whole block to use states.juggling[0] if you provide that state.","minSessions":2,"file":"conducting.gif"} |
| jugglingTiers | 1 | {"minSessions":1,"file":"juggling.gif"} |
| idleAnimations |  | {"_comment":"Random animations played during idle. Omit this whole array (or leave it empty) to keep idle on states.idle[0]. duration in ms.","file":"idle-look.gif","duration":6500} |
| reactions | _comment | "Click/drag reaction animations. Optional drag fileLeft/fileRight play on horizontal drag; omitted directions fall back to file. Omit the whole block to disable click and drag reactions." |
| reactions | drag | {"file":"react-drag.gif","fileLeft":"react-drag-left.gif","fileRight":"react-drag-right.gif"} |
| reactions | clickLeft | {"file":"react-left.gif","duration":2500} |
| reactions | clickRight | {"file":"react-right.gif","duration":2500} |
| reactions | double | {"files":["react-double.gif"],"duration":3500} |
| timings | _comment | "All values in milliseconds. Omit to use defaults." |
| timings | mouseIdleTimeout | 20000 |
| timings | mouseSleepTimeout | 60000 |
| sounds | _comment | "Map logical sound names to audio files in sounds/ subdirectory. Omit this block to use built-in defaults. Set a value to null to disable that sound." |
| sounds | complete | "complete.mp3" |
| sounds | confirm | "confirm.mp3" |

