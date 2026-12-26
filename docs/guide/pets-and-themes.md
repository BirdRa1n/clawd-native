# Pets and themes

<p align="center"><img src="../media/pet/walking.png" width="170" alt="Clawd walking"></p>

## Choosing a pet

*Settings › Theme* shows every pet you have, moving, in a row that scrolls sideways. Click one and the pet changes at once. A theme never used before shows "…" until its drawings are ready.

<picture><source media="(prefers-color-scheme: dark)" srcset="../media/screens/settings-theme-dark.png"><img src="../media/screens/settings-theme-light.png" width="100%" alt="The Theme tab, with the theme, its colour and the ways to add one"></picture>

| Pet | |
|---|---|
| **Clawd Alive** | The default. It comes with the app, and is renewed from the catalogue when the guide ends. [Every animation](../gallery.md) |
| **Pebble** | Made for this project and always there, without a connection |
| **Pebble Dots** | A smaller set, also included |

Where the theme allows it, *Color* gives it a tint: Default, Matcha, Midnight, Monochrome, Gold or Vaporwave.

### Adding more

- **From the catalogue**, in the same tab. Each theme shows its author and licence before you download it.
- **From a `.zip`**, with *Import…*: a package with `theme.json` at its root or in one folder.
- **Codex Pets**: those in `~/.codex/pets` become themes when the app starts.
- **Your own**: see [Creating a theme](../creating-themes.md).

Themes never run code. A drawing that carries a script becomes a still picture, with a warning.

## Animations and sounds

*Settings › Animation & Sound* swaps the drawing of any state, sets its fades and its sound, or turns it off.

<picture><source media="(prefers-color-scheme: dark)" srcset="../media/screens/settings-animOverrides-dark.png"><img src="../media/screens/settings-animOverrides-light.png" width="100%" alt="The Animation and Sound tab, with the drawing used while thinking"></picture>

## Size, place and movement

<picture><source media="(prefers-color-scheme: dark)" srcset="../media/screens/settings-pet-dark.png"><img src="../media/screens/settings-pet-light.png" width="100%" alt="The Pet tab, with size, movement and screen edges"></picture>

### Moving around

| Option | What it does |
|---|---|
| **Free roam** | The pet walks by itself when idle. *Choose Roam Area…* limits where |
| **Gravity** | Dropped in mid-air, it falls to the floor of the display. Let go of while moving fast, it is thrown |
| **Throw across displays** | Inside *Gravity*, which must be on: click its row to open it. Off at first. A thrown pet goes on into the next display, as your system arranges them, instead of hitting the side. Aimed down, it also goes to the display below |
| **Idle activities** | Now and then it plays another animation while nothing is running |
| **Keep size across displays** | It does not change size when it moves to another display |

Free roam and idle activities do not go together: turning on one turns off the other.

### Tantrums

Tease **Clawd Alive** too much, with quick clicks or by throwing it against the sides of the screen, and it loses its temper, each time worse:

| | What it does |
|---|---|
| **Half way there** | A warning: grumpy, with steam coming out. You can stop here |
| **First time** | Stamps its feet, raises dust and swears |
| **Second** | Snatches your mouse, conjures a car with a wand, shuts the mouse in the boot and drives into the side of the screen. The car goes to pieces, your mouse is free again (after under 6 seconds) and it flies out dizzy |
| **Third** | Swears and runs off with your mouse for 4 seconds |
| **Fourth** | Trembles, explodes, bounces around with your mouse for 3 seconds and ends up dizzy. Then it sulks under a rain cloud for 10 seconds, and clicks do nothing |

Then, or after 2 minutes in peace, it starts over. With *Reduce Motion* on in your system, it stays where it is and leaves your mouse alone. *Settings › Pet › Patience* says how much each takes:

| Patience | Clicks | Within |
|---|---|---|
| **Short** | 6 | 15 seconds |
| **Usual** | 12 | 15 seconds |
| **Long** | 24 | 30 seconds |
| **Never loses it** | | |

A hit against the side counts as three clicks. The hits need *Gravity*: without it a throw does not fly. It never does so while an agent waits for your answer, in mini mode, asleep, or while you hold a mouse button.

### Mini mode

Drag the pet to the side of the screen and it hides there, with a part of it in sight. Put the cursor over it and it peeks out. It still shows work, alerts and finished turns. Drag it away to bring it back.

## Several pets

With *Settings › Multiple Pets* you give a tool a pet of its own. The main pet shows all the others.

<picture><source media="(prefers-color-scheme: dark)" srcset="../media/screens/settings-companions-dark.png"><img src="../media/screens/settings-companions-light.png" width="100%" alt="The Multiple Pets tab"></picture>

---

<div align="center">

← [Meet the pet](../gallery.md) · [**Documentation**](../README.md) · [Permissions](permissions.md) →

</div>
