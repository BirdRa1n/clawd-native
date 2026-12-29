# Creating a theme

<p align="center"><img src="media/pet/dizzy.png" width="170" alt="Clawd dizzy"></p>

A theme is a folder with a `theme.json` and drawings. The format is version 1 of Clawd on Desk's, so its themes work here too.

```text
my-pet/
  theme.json
  assets/
    idle.svg
    thinking.svg
    working.svg
    sleeping.svg
```

## The smallest one

Three states are required: `idle`, `thinking` and `working`. With a drawing for `sleeping`, this is a whole theme:

```json
{
  "schemaVersion": 1,
  "name": "My Pet",
  "version": "1.0.0",
  "author": "You",
  "license": "CC-BY-4.0",
  "viewBox": { "x": 0, "y": 0, "width": 64, "height": 64 },
  "states": {
    "idle": ["idle.svg"],
    "thinking": ["thinking.svg"],
    "working": ["working.svg"],
    "sleeping": ["sleeping.svg"]
  },
  "sleepSequence": { "mode": "direct" }
}
```

Put the folder in `~/.clawd-native/themes/`, then choose *Refresh themes* and your pet in *Settings › Theme*. [**Pebble Dots**](../assets/themes/pebble-dots) is a theme this small; [**Pebble**](../assets/themes/pebble) uses almost everything.

## All the states

| Group | States |
|---|---|
| Required | `idle` `thinking` `working` |
| Work | `juggling` `error` `attention` `notification` `sweeping` `carrying` |
| Sleep, `"mode": "full"` | `yawning` `dozing` `collapsing` `sleeping` `waking` |
| Sleep, `"mode": "direct"` | `sleeping` |
| Fun | `roam` `dizzy` |

What is missing uses another drawing of yours, so start small.

## Bringing it to life

| Key | What it does |
|---|---|
| `workingTiers`, `jugglingTiers` | Other drawings with more sessions or subagents: `{ "minSessions": 2, "file": "working-2.svg" }`, highest first |
| `idleAnimations` | What it does now and then: `{ "file": "look-around.svg", "duration": 5000 }` |
| `reactions` | `clickLeft`, `clickRight`, `annoyed`, `double`, `drag` |
| `eyeTracking` | The eyes follow the cursor |
| `miniMode` | The drawings for the side of the screen |
| `timings` | How long each state lasts |
| `hitBoxes` | Where a click counts |
| `layout` | Where the body is in the drawing, and how much of the height it takes |
| `customization.petTint` | Lets the user change the colour |
| `customization.accessories`, `mouthAccessories` | Where each drawing holds a hat, or something in the mouth ([below](#hats)) |
| `sounds` | A sound for a state |

## The drawings

**SVG** is the best: small, sharp and with separate parts. GIF, APNG, WebP, PNG and JPG work as well.

In an SVG, animate **`transform`, `opacity` and `visibility`**, with CSS. The converter understands those three. Anything else, scripts included, turns the drawing into a still picture, with a warning.

For the pet to follow the cursor, give these ids to the groups:

| Id | |
|---|---|
| `eyes-js` | The eyes |
| `body-js` | The body, which leans a little |
| `shadow-js` | The shadow |

**Three tips.** Make the first and last frames the same, so that the loop has no jump. Draw with a transparent background. Keep the feet at the same height in every drawing, or the pet hops when it changes state.

### Hats

```json
"customization": {
  "accessories": {
    "default": { "staticFrame": { "cx": 32, "baseY": 20, "width": 30 } },
    "files": {
      "jump.svg": {
        "staticFrame": { "cx": 32, "baseY": 20, "width": 30 },
        "followTarget": { "id": "head", "frame": { "cx": 32, "baseY": 20, "width": 30 } }
      },
      "sleep.svg": { "visibility": "hidden" }
    }
  }
}
```

The hat stands on `baseY`, with `cx` in its middle. With `followTarget` it moves with the element of that id, and `frame` is in that element's own units. `mini` is the `default` of mini mode, and `mouthAccessories` works the same. One mistake takes them all away.

## Test it

```bash
# Converts everything and says what does not work
cargo run --release -p desktop -- convert-theme ~/.clawd-native/themes/my-pet /tmp/my-pet

# In the app: choose the theme, then look at each drawing with "Preview once"
cargo run --release -p desktop -- settings 600 animOverrides
```

If the theme cannot be used, it has a ⚠ in the list. Choose it to read why.

## Share it

Put the folder in a `.zip`, with `theme.json` at the root or inside one folder. Others add it with *Import…*.

**Use only art that you may share**, and say so in `author` and `license`. [What this project may and may not use](06-licensing-and-art.md).

---

<div align="center">

← [Security](security.md) · [**Documentation**](README.md) · [Building and testing](development.md) →

</div>
