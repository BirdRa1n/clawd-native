# Resource use: Clawd on Desk and clawd-native

Measured on 2026-12-22, with both apps running side by side on the same Mac.

**Result:** clawd-native used about a quarter of the original's memory as the owner ran it (46 MB against 193 to 197 MB), and 14 to 19 MB with settings close to the original's. Its own process used less CPU. **Total CPU cannot be compared yet:** clawd-native is drawn by macOS's WindowServer, and the original's share of WindowServer was not measured.

## Machine

| | |
|---|---|
| Model | MacBook Air (`MacBookAir10,1`) |
| Chip | Apple M1: 8 CPU cores (4 performance, 4 efficiency), 7 GPU cores |
| Memory | 8 GB, with 1.3 GB of swap in use |
| System | macOS 27.2.1 (26B131) |
| Display | Built-in Retina, 2560 × 1600 |
| Power | Battery at 97%, Low Power Mode off |
| Load | Other apps open, Claude and Discord among them; load average 2.1 to 2.7 |

## What was compared

| | Original | clawd-native, as in use | clawd-native, matched |
|---|---|---|---|
| Version | 1.8.0, arm64 | 0.0.1, release package, commit `74d2547` | The same package |
| Technology | Electron | Rust and AppKit | Rust and AppKit |
| Theme | Clawd | Clawd Alive | Clawd Alive |
| Size setting | `P:9` | `P:12.9` | `P:9` |
| Free roam, gravity | Off | On | Off |
| Home folder | The owner's | The owner's | Temporary, just started |
| Processes | 7 | 1 | 1 |
| App on disk | 317 MB | 15 MB | 15 MB |

The matched copy was added because roaming moves the window and costs CPU. The themes still differ: the original's Clawd art is not in this project ([licensing](06-licensing-and-art.md)).

## Results

Median, with the range in brackets. CPU is in % of **one core**; all eight cores would be 800%. Memory is the physical footprint, summed over all of an app's processes.

### Working

One Claude Code session running a tool. 12 windows of 20 s.

| | Original | As in use | Matched |
|---|---|---|---|
| Memory | 193 MB (193 to 194) | 46 MB (46 to 47) | 19 MB (19 to 19) |
| CPU, own processes | 9.2% (8.8 to 11.2) | 0.0% (0.0 to 0.2) | 0.0% (0.0 to 0.2) |

### At rest

No turn running. 5 windows of 12 s, from 29 to 79 s after the last mouse or keyboard input.

| | Original | As in use | Matched |
|---|---|---|---|
| Memory | 197 MB (195 to 206) | 46 MB (46 to 46) | 14 MB (14 to 14) |
| CPU, own processes | 9.0% (6.9 to 10.9) | 3.2% (0.0 to 4.4) | 0.0% (0.0 to 0.2) |

The 3.2% is probably free roam, which is on in that copy and off in the matched one.

### WindowServer

| | Increase in WindowServer |
|---|---|
| clawd-native, matched, working | 11.7% (6.7 to 15.0) |
| Original | Not measured |

Four rounds of 6 s with and without the matched copy, starting 3 s after it opened, so part of the start may be included. The other two pets stayed on screen. This is above the project's 5% target.

While all three pets were on screen, WindowServer used 46% working and 37% at rest. That total includes every other app and cannot be divided between the pets.

## Reading the numbers

- **Memory is a clear gain:** about 4 times less as in use, and 10 to 14 times less matched.
- **CPU is not settled.** The original draws in a GPU process of its own, already in its 9.2%, and also costs WindowServer something. Ours shows 0% but costs WindowServer about 11.7%. Comparing 0% with 9.2% alone would be misleading.
- The copy in use had been open longer and had been used to change themes; the matched one had just started. Earlier [measurements](measurements.md) show that memory stays in use after a settings window closes, which may explain part of 46 MB against 14 to 19 MB.

## Limits

- One machine and one session of measuring, on a computer in use.
- The state each pet was showing was not checked on screen. It follows from the Claude Code session, whose hooks reach both apps; the matched copy was sent the same kind of event while working, and none at rest.
- Not measured: sleep, several sessions, open windows, GPU load, energy, hours of use.

## Repeat it

```bash
node tools/compare-apps.cjs 12 20 result.json original=<pid> native=<pid>
```

It sums each app's process and all its descendants, reads CPU time from `ps` and memory from `footprint`, and measures every app in the same windows of time. WindowServer was measured with `tools/measure.sh compare 4 6 <command>`.

To settle the CPU question, quit the original and measure WindowServer with and without it, then do the same with clawd-native.
