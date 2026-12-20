# Continue here

**Last updated:** 2026-12-19

## Status

- [x] Stage 0: survey, plan and repository
- [ ] **Stage 1: native test pet (in progress, branch `stage-01`)**
- [ ] Stages 2 to 12

**Next action:** first open task in [docs/stages/stage-01.md](docs/stages/stage-01.md).

## Set up the computer

Requirements: Git, Node.js, Rust and, on a Mac, Xcode.

```bash
git clone https://github.com/BirdRa1n/clawd-native.git
git clone https://github.com/rullerzhou-afk/clawd-on-desk.git
git -C clawd-on-desk checkout e911c8b0c147fa92ca093ed2f65662915cd2d77a
cd clawd-native
node tools/extract-catalog.cjs ../clawd-on-desk
node tools/coverage.cjs ../clawd-on-desk
```

The last two commands must leave no Git differences.

## Message for a new agent

> Read `AGENTS.md` and `CONTINUE-HERE.md`. Continue from the next open task in the current stage plan. Work one task at a time, test before marking it done, make one commit per task and update `CONTINUE-HERE.md` when you stop.

## When you stop

1. Tick the finished tasks in the stage plan.
2. Update **Status**, **Next action** and **Log**.
3. Write down what failed or was not tested.
4. Commit and push.

## Pending owner decisions

- Final project name.
- Art: ask for permission, create our own character, or both.

## Not verified so far

- The original app was never run; the survey comes from code, tests and docs.
- There are no screenshots.
- The resource use of the full original app was not measured.

## Log

| Date | What was done |
|---|---|
| 2026-12-19 | Survey of clawd-on-desk 1.7.0, architecture, plan and tools |
| 2026-12-19 | Documentation moved to English; stage 1 started |
