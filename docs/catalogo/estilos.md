# Estilos e tokens visuais

> Gerado por `tools/extract-catalog.cjs` a partir do clawd-on-desk 1.7.0 (commit `e911c8b0c147fa92ca093ed2f65662915cd2d77a`). Não edite à mão.

## `pwa/style.css`

- Fontes: `-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", Roboto, Helvetica, Arial, sans-serif`; `ui-monospace, Menlo, Consolas, monospace`
- Tamanhos: 13px, 11px, 18px, 10px, 14px, 12px, 16px, 15px
- Raios: 50%, var(--radius), var(--radius-sm), 8px, 4px, 0 0 var(--radius) var(--radius), 2px
- Transições: `background 0.3s`; `color 0.3s`; `transform 0.2s`; `grid-template-rows 0.28s cubic-bezier(0.2, 0.9, 0.4, 1.1)`; `color 0.2s`; `transform 0.1s, opacity 0.2s`
- Animações: pulse, permission-glow, breathe, toast-in
- Media queries: `@media (prefers-reduced-motion: reduce)`
- Classes: 93
- Cores literais: `#111318` `#1a1d26` `rgba(255, 255, 255, 0.07)` `#2e2e35` `#f2f2f2` `#a1a1aa` `#52525b` `#71717a` `#d97757` `#22c55e` `rgba(22, 128, 60, 0.18)` `rgba(22, 128, 60, 0.25)` `#3b82f6` `rgba(59, 130, 246, 0.15)` `rgba(59, 130, 246, 0.3)` `rgba(217, 119, 87, 0.15)` `rgba(217, 119, 87, 0.3)` `#ef4444` `#b45309` `rgba(255, 255, 255, 0.06)` `rgba(255, 255, 255, 0.1)` `rgba(255, 255, 255, 0.025)` `rgba(239, 68, 68, 0.12)` `rgba(239, 68, 68, 0.25)` `#f59e0b` `rgba(245, 158, 11, 0.12)` `rgba(245, 158, 11, 0.25)` `#232330` `rgba(26, 29, 38, 0.95)` `#fff` `rgba(0,0,0,0.3)`

| Variável | Valor | Seletor |
|---|---|---|
| `--bg` | `#111318` | `:root` |
| `--card` | `#1a1d26` | `:root` |
| `--card-border` | `rgba(255, 255, 255, 0.07)` | `:root` |
| `--divider` | `#2e2e35` | `:root` |
| `--text` | `#f2f2f2` | `:root` |
| `--muted` | `#a1a1aa` | `:root` |
| `--faint` | `#52525b` | `:root` |
| `--subtle` | `#71717a` | `:root` |
| `--accent` | `#d97757` | `:root` |
| `--green` | `#22c55e` | `:root` |
| `--green-dim` | `rgba(22, 128, 60, 0.18)` | `:root` |
| `--green-border` | `rgba(22, 128, 60, 0.25)` | `:root` |
| `--blue` | `#3b82f6` | `:root` |
| `--blue-dim` | `rgba(59, 130, 246, 0.15)` | `:root` |
| `--blue-border` | `rgba(59, 130, 246, 0.3)` | `:root` |
| `--orange` | `#d97757` | `:root` |
| `--orange-dim` | `rgba(217, 119, 87, 0.15)` | `:root` |
| `--orange-border` | `rgba(217, 119, 87, 0.3)` | `:root` |
| `--red` | `#ef4444` | `:root` |
| `--amber` | `#b45309` | `:root` |
| `--badge-bg` | `rgba(255, 255, 255, 0.06)` | `:root` |
| `--badge-border` | `var(--card-border)` | `:root` |
| `--scroll-thumb` | `rgba(255, 255, 255, 0.1)` | `:root` |
| `--safe-top` | `env(safe-area-inset-top, 0px)` | `:root` |
| `--safe-bottom` | `env(safe-area-inset-bottom, 0px)` | `:root` |
| `--radius` | `14px` | `:root` |
| `--radius-sm` | `5px` | `:root` |

## `src/bubble.css`

- Fontes: `-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif`; `"SF Mono", "ui-monospace", "Cascadia Code", "Fira Code", monospace`; `inherit`
- Tamanhos: 13px, 11px, 12px
- Raios: 16px, 8px, 6px, 10px, 3px
- Transições: `opacity 0.35s var(--ease-spring), transform 0.4s var(--ease-spring)`; `all 0.2s var(--ease-spring)`; `all 0.2s ease`
- Animações: pill-marquee
- Media queries: `@media (prefers-color-scheme: dark)`
- Classes: 51
- Cores literais: `#ffffff` `rgba(0, 0, 0, 0.08)` `rgba(0, 0, 0, 0.12)` `#18181b` `#374151` `#f4f4f5` `rgba(0, 0, 0, 0.06)` `rgba(0, 0, 0, 0.15)` `rgba(0, 0, 0, 0.25)` `#52525b` `#d1d5db` `#f9fafb` `#9ca3af` `#71717a` `#e5e7eb` `#8a5a00` `rgba(255, 176, 32, 0.14)` `rgba(255, 176, 32, 0.45)` `rgba(255, 255, 255, 0.1)` `rgba(0, 0, 0, 0.3)` `rgba(255, 255, 255, 0.05)` `#e4e4e7` `#09090b` `rgba(255, 255, 255, 0.06)` `#a1a1aa` `rgba(0, 0, 0, 0.2)` `rgba(255, 255, 255, 0.2)` `rgba(255, 255, 255, 0.15)` `rgba(255, 255, 255, 0.03)` `rgba(255, 255, 255, 0.08)` `#d4d4d8` `#ffca5f` `rgba(255, 176, 32, 0.16)` `rgba(255, 176, 32, 0.5)` `#fff` `#d97757` `#5b8dd9` `#8b7ec7` `#5a9e6f` `#5a9eab` `#c47a9a` `#2563eb` `#3b82f6` `#1326` `rgba(255, 255, 255, 0.28)` `#c4684a` `#7056c9`

| Variável | Valor | Seletor |
|---|---|---|
| `--ease-spring` | `var(--ease-spring)` | `:root` |
| `--card-bg` | `#ffffff` | `:root` |
| `--card-border` | `rgba(0, 0, 0, 0.08)` | `:root` |
| `--card-shadow` | `0 4px 16px rgba(0, 0, 0, 0.12), 0 1px 3px rgba(0, 0, 0, 0.08)` | `:root` |
| `--card-inset` | `none` | `:root` |
| `--text-primary` | `#18181b` | `:root` |
| `--header-color` | `#374151` | `:root` |
| `--cmd-bg` | `#f4f4f5` | `:root` |
| `--cmd-border` | `rgba(0, 0, 0, 0.06)` | `:root` |
| `--cmd-color` | `#374151` | `:root` |
| `--cmd-shadow` | `inset 0 1px 2px rgba(0, 0, 0, 0.06)` | `:root` |
| `--scroll-thumb` | `rgba(0, 0, 0, 0.15)` | `:root` |
| `--scroll-thumb-hover` | `rgba(0, 0, 0, 0.25)` | `:root` |
| `--deny-bg` | `#ffffff` | `:root` |
| `--deny-color` | `#52525b` | `:root` |
| `--deny-border` | `#d1d5db` | `:root` |
| `--deny-hover-bg` | `#f9fafb` | `:root` |
| `--deny-hover-border` | `#9ca3af` | `:root` |
| `--sug-bg` | `#ffffff` | `:root` |
| `--sug-color` | `#71717a` | `:root` |
| `--sug-border` | `#e5e7eb` | `:root` |
| `--sug-hover-bg` | `#f9fafb` | `:root` |
| `--sug-hover-border` | `#d1d5db` | `:root` |
| `--sug-hover-color` | `#374151` | `:root` |
| `--sug-arrow` | `#9ca3af` | `:root` |
| `--irreversible-color` | `#8a5a00` | `:root` |
| `--irreversible-bg` | `rgba(255, 176, 32, 0.14)` | `:root` |
| `--irreversible-border` | `rgba(255, 176, 32, 0.45)` | `:root` |
| `--card-bg` | `#18181b` | `:root` |
| `--card-border` | `rgba(255, 255, 255, 0.1)` | `:root` |
| `--card-shadow` | `0 4px 16px rgba(0, 0, 0, 0.3)` | `:root` |
| `--card-inset` | `inset 0 1px 0 rgba(255, 255, 255, 0.05)` | `:root` |
| `--text-primary` | `#f4f4f5` | `:root` |
| `--header-color` | `#e4e4e7` | `:root` |
| `--cmd-bg` | `#09090b` | `:root` |
| `--cmd-border` | `rgba(255, 255, 255, 0.06)` | `:root` |
| `--cmd-color` | `#a1a1aa` | `:root` |
| `--cmd-shadow` | `inset 0 2px 4px rgba(0, 0, 0, 0.2)` | `:root` |
| `--scroll-thumb` | `rgba(255, 255, 255, 0.1)` | `:root` |
| `--scroll-thumb-hover` | `rgba(255, 255, 255, 0.2)` | `:root` |
| `--deny-bg` | `rgba(255, 255, 255, 0.05)` | `:root` |
| `--deny-color` | `#e4e4e7` | `:root` |
| `--deny-border` | `rgba(255, 255, 255, 0.1)` | `:root` |
| `--deny-hover-bg` | `rgba(255, 255, 255, 0.1)` | `:root` |
| `--deny-hover-border` | `rgba(255, 255, 255, 0.15)` | `:root` |
| `--sug-bg` | `rgba(255, 255, 255, 0.03)` | `:root` |
| `--sug-color` | `#a1a1aa` | `:root` |
| `--sug-border` | `rgba(255, 255, 255, 0.06)` | `:root` |
| `--sug-hover-bg` | `rgba(255, 255, 255, 0.08)` | `:root` |
| `--sug-hover-border` | `rgba(255, 255, 255, 0.15)` | `:root` |
| `--sug-hover-color` | `#e4e4e7` | `:root` |
| `--sug-arrow` | `#d4d4d8` | `:root` |
| `--irreversible-color` | `#ffca5f` | `:root` |
| `--irreversible-bg` | `rgba(255, 176, 32, 0.16)` | `:root` |
| `--irreversible-border` | `rgba(255, 176, 32, 0.5)` | `:root` |

## `src/companion-pet.css`

- Fontes: -
- Tamanhos: -
- Raios: -
- Transições: -
- Animações: -
- Media queries: -
- Classes: 0
- Cores literais: -

## `src/dashboard.html`

- Fontes: `-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", Roboto, Helvetica, Arial, sans-serif`; `ui-monospace, Menlo, Consolas, monospace`
- Tamanhos: 13px, 20px, 12px, 10px, 11px, 17px, 15px
- Raios: 6px, 3px, 8px, 5px, 7px, 50%
- Transições: `color 0.15s ease, background 0.15s ease, opacity 0.15s ease`; `width 0.2s ease`
- Animações: quota-refresh-spin
- Media queries: `@media (prefers-color-scheme: dark)`, `@media (max-width: 420px)`
- Classes: 108
- Cores literais: `#f5f5f7` `#ffffff` `#ececef` `#18181b` `#6b6b70` `#9b9ba0` `rgba(0, 0, 0, 0.08)` `rgba(0, 0, 0, 0.06)` `#d97757` `#c4684a` `#16803c` `#2563eb` `#b45309` `#71717a` `rgba(0, 0, 0, 0.15)` `rgba(0, 0, 0, 0.25)` `#1c1c1f` `#232327` `#f4f4f5` `#a1a1aa` `rgba(255, 255, 255, 0.08)` `rgba(255, 255, 255, 0.06)` `#22c55e` `#60a5fa` `#f59e0b` `rgba(255, 255, 255, 0.1)` `rgba(255, 255, 255, 0.2)` `#2dd4bf` `#6489f7` `#a78bfa` `#22d3ee` `#38bdf8` `#6366f1` `#3b93f7` `#e27aeb` `#7aa0e8` `#fbbf24` `#f87171` `rgba(222, 136, 109, 0.18)` `#c4684c` `rgba(76, 166, 79, 0.15)` `#4ca64f` `rgba(66, 133, 244, 0.15)` `#4285f4`

| Variável | Valor | Seletor |
|---|---|---|
| `--bg` | `#f5f5f7` | `:root` |
| `--surface` | `#ffffff` | `:root` |
| `--surface-alt` | `#ececef` | `:root` |
| `--text` | `#18181b` | `:root` |
| `--muted` | `#6b6b70` | `:root` |
| `--subtle` | `#9b9ba0` | `:root` |
| `--border` | `rgba(0, 0, 0, 0.08)` | `:root` |
| `--row-border` | `rgba(0, 0, 0, 0.06)` | `:root` |
| `--accent` | `#d97757` | `:root` |
| `--accent-hover` | `#c4684a` | `:root` |
| `--running` | `#16803c` | `:root` |
| `--done` | `#2563eb` | `:root` |
| `--interrupted` | `#b45309` | `:root` |
| `--idle` | `#71717a` | `:root` |
| `--scroll-thumb` | `rgba(0, 0, 0, 0.15)` | `:root` |
| `--scroll-thumb-hover` | `rgba(0, 0, 0, 0.25)` | `:root` |
| `--bg` | `#1c1c1f` | `:root` |
| `--surface` | `#232327` | `:root` |
| `--surface-alt` | `#18181b` | `:root` |
| `--text` | `#f4f4f5` | `:root` |
| `--muted` | `#a1a1aa` | `:root` |
| `--subtle` | `#71717a` | `:root` |
| `--border` | `rgba(255, 255, 255, 0.08)` | `:root` |
| `--row-border` | `rgba(255, 255, 255, 0.06)` | `:root` |
| `--running` | `#22c55e` | `:root` |
| `--done` | `#60a5fa` | `:root` |
| `--interrupted` | `#f59e0b` | `:root` |
| `--idle` | `#a1a1aa` | `:root` |
| `--scroll-thumb` | `rgba(255, 255, 255, 0.1)` | `:root` |
| `--scroll-thumb-hover` | `rgba(255, 255, 255, 0.2)` | `:root` |
| `--id-claude-outer` | `#2dd4bf` | `:root` |
| `--id-claude-inner` | `#6489f7` | `:root` |
| `--id-codex-outer` | `#a78bfa` | `:root` |
| `--id-codex-inner` | `#22d3ee` | `:root` |
| `--id-antigravity-outer` | `#38bdf8` | `:root` |
| `--id-antigravity-inner` | `#6366f1` | `:root` |
| `--id-kimi-outer` | `#3b93f7` | `:root` |
| `--id-kimi-inner` | `#e27aeb` | `:root` |
| `--id-deepseek-outer` | `#7aa0e8` | `:root` |
| `--sev-warn` | `#fbbf24` | `:root` |
| `--sev-hot` | `#f87171` | `:root` |

## `src/hit.html`

- Fontes: -
- Tamanhos: -
- Raios: -
- Transições: -
- Animações: -
- Media queries: -
- Classes: 1
- Cores literais: `rgba(0,0,0,0.004)`

## `src/language-picker.css`

- Fontes: -
- Tamanhos: 13px
- Raios: 9px, 10px, 999px, 7px, 50%
- Transições: `border-color 0.14s ease, box-shadow 0.14s ease, background 0.14s ease`; `transform 0.14s ease, border-color 0.14s ease`; `opacity 0.14s ease, transform 0.14s ease`; `none`
- Animações: -
- Media queries: `@media (prefers-color-scheme: dark)`, `@media (prefers-reduced-motion: reduce)`, `@media (forced-colors: active)`
- Classes: 12
- Cores literais: `rgba(0, 0, 0, 0.04)` `rgba(217, 119, 87, 0.12)` `rgba(0, 0, 0, 0.14)` `rgba(0, 0, 0, 0.08)` `rgba(0, 0, 0, 0.36)` `rgba(0, 0, 0, 0.22)`

## `src/permission-automation-confirmation.css`

- Fontes: `-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif`
- Tamanhos: 14px, 13px, 21px, 12px
- Raios: 0, 50%, 9px, 5px
- Transições: `color 0.12s ease, background 0.12s ease`; `border-color 0.12s ease, background 0.12s ease`; `opacity 0.1s ease, transform 0.12s ease`; `border-color 0.12s ease, background 0.12s ease, box-shadow 0.12s ease, transform 0.08s ease`; `none`
- Animações: dialog-enter
- Media queries: `@media (prefers-color-scheme: dark)`, `@media (prefers-reduced-motion: reduce)`
- Classes: 14
- Cores literais: `#f5f5f7` `#ffffff` `#faf8f6` `#18181b` `#64646c` `#8b8b94` `rgba(24, 24, 27, 0.1)` `rgba(24, 24, 27, 0.16)` `#d97757` `#c4684a` `rgba(217, 119, 87, 0.11)` `#c4473a` `#ad392f` `rgba(117, 54, 36, 0.2)` `#c42b1c` `#d05d14` `rgba(217, 119, 87, 0.18)` `rgba(24, 24, 27, 0.04)` `rgba(24, 24, 27, 0.22)` `#f7f7f8` `rgba(24, 24, 27, 0.08)` `rgba(196, 71, 58, 0.2)` `rgba(196, 71, 58, 0.28)` `rgba(196, 71, 58, 0.16)` `#1c1c1f` `#28282d` `#242327` `#f4f4f5` `#b4b4bd` `#85858f` `rgba(255, 255, 255, 0.09)` `rgba(255, 255, 255, 0.17)` `rgba(217, 119, 87, 0.16)` `rgba(0, 0, 0, 0.32)` `rgba(255, 255, 255, 0.25)` `#323238` `#202024`

| Variável | Valor | Seletor |
|---|---|---|
| `--bg` | `#f5f5f7` | `:root` |
| `--surface` | `#ffffff` | `:root` |
| `--surface-subtle` | `#faf8f6` | `:root` |
| `--text-primary` | `#18181b` | `:root` |
| `--text-secondary` | `#64646c` | `:root` |
| `--text-tertiary` | `#8b8b94` | `:root` |
| `--border` | `rgba(24, 24, 27, 0.1)` | `:root` |
| `--border-strong` | `rgba(24, 24, 27, 0.16)` | `:root` |
| `--accent` | `#d97757` | `:root` |
| `--accent-strong` | `#c4684a` | `:root` |
| `--accent-soft` | `rgba(217, 119, 87, 0.11)` | `:root` |
| `--danger` | `#c4473a` | `:root` |
| `--danger-hover` | `#ad392f` | `:root` |
| `--bg` | `#1c1c1f` | `:root` |
| `--surface` | `#28282d` | `:root` |
| `--surface-subtle` | `#242327` | `:root` |
| `--text-primary` | `#f4f4f5` | `:root` |
| `--text-secondary` | `#b4b4bd` | `:root` |
| `--text-tertiary` | `#85858f` | `:root` |
| `--border` | `rgba(255, 255, 255, 0.09)` | `:root` |
| `--border-strong` | `rgba(255, 255, 255, 0.17)` | `:root` |
| `--accent-soft` | `rgba(217, 119, 87, 0.16)` | `:root` |

## `src/permission-queue.css`

- Fontes: `-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif`
- Tamanhos: 13px, 12px, 14px, 11px
- Raios: 16px, 999px, 10px
- Transições: -
- Animações: -
- Media queries: `@media (prefers-color-scheme: dark)`
- Classes: 18
- Cores literais: `#ffffff` `rgba(0, 0, 0, 0.08)` `rgba(0, 0, 0, 0.12)` `#18181b` `#71717a` `#f4f4f5` `rgba(0, 0, 0, 0.06)` `#ececef` `#e8774f` `rgba(0, 0, 0, 0.15)` `rgba(255, 255, 255, 0.1)` `rgba(0, 0, 0, 0.3)` `rgba(255, 255, 255, 0.05)` `#a1a1aa` `#09090b` `rgba(255, 255, 255, 0.06)` `#242428` `#f18a65` `rgba(255, 255, 255, 0.14)`

| Variável | Valor | Seletor |
|---|---|---|
| `--card-bg` | `#ffffff` | `:root` |
| `--card-border` | `rgba(0, 0, 0, 0.08)` | `:root` |
| `--card-shadow` | `0 4px 16px rgba(0, 0, 0, 0.12), 0 1px 3px rgba(0, 0, 0, 0.08)` | `:root` |
| `--text-primary` | `#18181b` | `:root` |
| `--text-secondary` | `#71717a` | `:root` |
| `--row-bg` | `#f4f4f5` | `:root` |
| `--row-border` | `rgba(0, 0, 0, 0.06)` | `:root` |
| `--row-hover` | `#ececef` | `:root` |
| `--accent` | `#e8774f` | `:root` |
| `--scroll-thumb` | `rgba(0, 0, 0, 0.15)` | `:root` |
| `--card-bg` | `#18181b` | `:root` |
| `--card-border` | `rgba(255, 255, 255, 0.1)` | `:root` |
| `--card-shadow` | `0 4px 16px rgba(0, 0, 0, 0.3), inset 0 1px 0 rgba(255, 255, 255, 0.05)` | `:root` |
| `--text-primary` | `#f4f4f5` | `:root` |
| `--text-secondary` | `#a1a1aa` | `:root` |
| `--row-bg` | `#09090b` | `:root` |
| `--row-border` | `rgba(255, 255, 255, 0.06)` | `:root` |
| `--row-hover` | `#242428` | `:root` |
| `--accent` | `#f18a65` | `:root` |
| `--scroll-thumb` | `rgba(255, 255, 255, 0.14)` | `:root` |

## `src/quota-ring.html`

- Fontes: `-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", Roboto, Helvetica, Arial, sans-serif`
- Tamanhos: 11px, 8.5px, 6.5px
- Raios: -
- Transições: -
- Animações: coin-pulse
- Media queries: `@media (prefers-reduced-motion: reduce)`
- Classes: 30
- Cores literais: `#D97757` `#fbbf24` `#f87171` `#9096a1` `#aeb6c4` `#dcdcd6` `#8c8e98` `rgba(140, 142, 152, 0.16)` `#2dd4bf` `#6489f7` `#a78bfa` `#22d3ee` `#38bdf8` `#4ade80` `#34d399` `#6366f1` `#1783FF` `#3b93f7` `#e27aeb` `#7aa0e8` `#4D6BFE` `#e619a8` `#1278` `#ffffff` `rgba(255, 255, 255, 0.74)` `rgba(255, 255, 255, 0.6)` `rgba(0, 0, 0, 0.85)` `rgba(0, 0, 0, 0.7)` `rgba(0, 0, 0, 0.5)` `rgba(0, 0, 0, 0.4)` `rgba(246, 246, 248, 0.92)`

| Variável | Valor | Seletor |
|---|---|---|
| `--sev-warn` | `#fbbf24` | `:root` |
| `--sev-hot` | `#f87171` | `:root` |
| `--sev-reset` | `#9096a1` | `:root` |
| `--stale-ring` | `#aeb6c4` | `:root` |
| `--track-alpha` | `0.14` | `:root` |
| `--track-alpha-reset` | `0.2` | `:root` |
| `--ring-track` | `rgba(140, 142, 152, 0.16)` | `:root` |
| `--id-outer` | `#2dd4bf` | `:root` |
| `--id-inner` | `#6489f7` | `:root` |
| `--id-claude-outer` | `#2dd4bf` | `:root` |
| `--id-claude-inner` | `#6489f7` | `:root` |
| `--id-codex-outer` | `#a78bfa` | `:root` |
| `--id-codex-inner` | `#22d3ee` | `:root` |
| `--id-antigravity-outer` | `#38bdf8` | `:root` |
| `--id-antigravity-inner` | `#6366f1` | `:root` |
| `--id-kimi-outer` | `#3b93f7` | `:root` |
| `--id-kimi-inner` | `#e27aeb` | `:root` |
| `--id-deepseek-outer` | `#7aa0e8` | `:root` |
| `--ink` | `#ffffff` | `:root` |
| `--ink-soft` | `rgba(255, 255, 255, 0.74)` | `:root` |
| `--ink-faint` | `rgba(255, 255, 255, 0.6)` | `:root` |
| `--halo` | `0 1px 2px rgba(0, 0, 0, 0.85), 0 0 2px rgba(0, 0, 0, 0.7)` | `:root` |
| `--coin-shadow` | `drop-shadow(0 1px 2px rgba(0, 0, 0, 0.5)) drop-shadow(0 0 1px rgba(0, 0, 0, 0.4))` | `:root` |
| `--ring-id` | `var(--id-outer)` | `.coin .rg-outer` |
| `--ring-id` | `var(--id-inner)` | `.coin .rg-inner` |
| `--ring-id` | `var(--id-claude-outer)` | `.coin .pv-claudeQuota.rg-outer` |
| `--ring-id` | `var(--id-claude-inner)` | `.coin .pv-claudeQuota.rg-inner` |
| `--ring-id` | `var(--id-codex-outer)` | `.coin .pv-codexQuota.rg-outer` |
| `--ring-id` | `var(--id-codex-inner)` | `.coin .pv-codexQuota.rg-inner` |
| `--ring-id` | `var(--id-antigravity-outer)` | `.coin .pv-antigravityQuota.rg-outer` |
| `--ring-id` | `var(--id-antigravity-inner)` | `.coin .pv-antigravityQuota.rg-inner` |
| `--ring-id` | `var(--id-kimi-outer)` | `.coin .pv-kimiQuota.rg-outer` |
| `--ring-id` | `var(--id-kimi-inner)` | `.coin .pv-kimiQuota.rg-inner` |
| `--ring-id` | `var(--id-deepseek-outer)` | `.coin .pv-deepseekQuota.rg-outer` |

## `src/roam-fence-picker.html`

- Fontes: `-apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif`
- Tamanhos: 12px, 16px
- Raios: 10px, 7px, 3px, 12px, 8px
- Transições: -
- Animações: -
- Media queries: -
- Classes: 8
- Cores literais: `rgba(8, 10, 14, .64)` `#fff` `#f19a76` `rgba(241, 154, 118, .16)` `rgba(0, 0, 0, .22)` `rgba(241, 154, 118, .34)` `#ff6b6b` `rgba(255, 107, 107, .14)` `rgba(15, 17, 22, .82)` `rgba(0,0,0,.35)` `rgba(18, 20, 26, .88)` `rgba(0,0,0,.25)` `rgba(255,255,255,.76)` `rgba(18, 20, 26, .9)` `rgba(255,255,255,.18)` `rgba(255,255,255,.08)` `#d97757` `#e58b6f`

## `src/session-hud.html`

- Fontes: `-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", Roboto, Helvetica, Arial, sans-serif`
- Tamanhos: 12px, 11px, 10px
- Raios: 8px, 4px, 2px, 50%, 3px
- Transições: `opacity 100ms ease, background 100ms ease, color 100ms ease`; `background 80ms ease`
- Animações: dot-pulse, bell-ring
- Media queries: `@media (prefers-color-scheme: dark)`, `@media (prefers-reduced-motion: reduce)`
- Classes: 47
- Cores literais: `rgba(255, 255, 255, 0.88)` `rgba(0, 0, 0, 0.12)` `#242427` `#6b6b70` `rgba(0, 0, 0, 0.16)` `#16a34a` `#2563eb` `#d97706` `#9ca3af` `rgba(32, 32, 36, 0.88)` `rgba(255, 255, 255, 0.12)` `#f4f4f5` `#a1a1aa` `rgba(0, 0, 0, 0.34)` `#60a5fa` `#71717a` `rgba(0, 0, 0, 0.10)` `rgba(0, 0, 0, 0.06)` `#f59e0b` `rgba(255, 255, 255, 0.10)` `rgba(37, 99, 235, 0.12)` `rgba(255, 255, 255, 0.08)` `rgba(99, 102, 241, 0.13)` `#6366f1` `rgba(22, 163, 74, 0.13)` `rgba(245, 158, 11, 0.15)` `#b45309` `rgba(107, 114, 128, 0.13)` `#52525b` `rgba(59, 130, 246, 0.13)` `rgba(239, 68, 68, 0.10)` `#dc2626` `rgba(222, 136, 109, 0.18)` `#b85a3e` `rgba(222, 136, 109, 0.24)` `#f0a58c` `rgba(99, 102, 241, 0.20)` `#818cf8` `rgba(22, 163, 74, 0.20)` `#4ade80` `rgba(245, 158, 11, 0.20)` `#fbbf24` `rgba(107, 114, 128, 0.20)` `rgba(59, 130, 246, 0.20)` `rgba(239, 68, 68, 0.15)` `#f87171` `rgba(59, 130, 246, 0.14)`

| Variável | Valor | Seletor |
|---|---|---|
| `--hud-bg` | `rgba(255, 255, 255, 0.88)` | `:root` |
| `--hud-border` | `rgba(0, 0, 0, 0.12)` | `:root` |
| `--text` | `#242427` | `:root` |
| `--text-muted` | `#6b6b70` | `:root` |
| `--shadow` | `rgba(0, 0, 0, 0.16)` | `:root` |
| `--running` | `#16a34a` | `:root` |
| `--done` | `#2563eb` | `:root` |
| `--interrupted` | `#d97706` | `:root` |
| `--idle` | `#9ca3af` | `:root` |
| `--hud-bg` | `rgba(32, 32, 36, 0.88)` | `:root` |
| `--hud-border` | `rgba(255, 255, 255, 0.12)` | `:root` |
| `--text` | `#f4f4f5` | `:root` |
| `--text-muted` | `#a1a1aa` | `:root` |
| `--shadow` | `rgba(0, 0, 0, 0.34)` | `:root` |
| `--done` | `#60a5fa` | `:root` |
| `--idle` | `#71717a` | `:root` |

## `src/session-status-badge.html`

- Fontes: -
- Tamanhos: -
- Raios: 50%
- Transições: -
- Animações: -
- Media queries: `@media (prefers-color-scheme: dark)`
- Classes: 4
- Cores literais: `rgba(0, 0, 0, 0.35)` `#b45309` `#1d4ed8` `#18181b` `#fbbf24` `#93c5fd`

## `src/settings-animation-preview.html`

- Fontes: -
- Tamanhos: -
- Raios: -
- Transições: -
- Animações: -
- Media queries: -
- Classes: 0
- Cores literais: -

## `src/settings.css`

- Fontes: `-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", Roboto, Helvetica, Arial, sans-serif`; `monospace`; `ui-monospace, SFMono-Regular, Consolas, "Liberation Mono", monospace`; `inherit`; `ui-monospace, SFMono-Regular, Consolas, monospace`; `ui-monospace, SFMono-Regular, Menlo, Consolas, monospace`; `ui-monospace, Menlo, Consolas, monospace`
- Tamanhos: 13px, 10px, 22px, 12px, 11px, 20px, 10.5px, 9px, 8.5px, .88em, 11.5px, 12.5px, 0, 16px, 28px, 14px, 17px, 18px, 26px, 15px
- Raios: 3px, 7px, 8px, 50%, 9px, 14px, 0, 2px, 6px, 22%, 4px 4px 1px 1px, 10%, 20%, inherit, 10px, 999px, 4px, 5px, 20px, 12px, 16px, 0 0 10px 10px
- Transições: `background 0.12s ease, color 0.12s ease`; `background 0.12s ease, box-shadow 0.12s ease`; `transform 0.12s ease`; `background-color 0.14s ease, opacity 0.14s ease, border-color 0.14s ease`; `height 0.18s ease, background-color 0.14s ease, opacity 0.14s ease`; `none`; `opacity 0.1s ease, transform 0.1s ease`; `background 0.12s ease, padding 0.18s ease`; `transform var(--settings-disclosure-duration) var(--settings-disclosure-easing), color var(--settings-disclosure-fade-duration) ease, opacity var(--settings-disclosure-fade-duration) ease`; `opacity 0.16s ease, transform 0.18s ease`; `grid-template-rows var(--settings-disclosure-duration) var(--settings-disclosure-easing)`; `opacity var(--settings-disclosure-fade-duration) ease, transform var(--settings-disclosure-shift-duration) ease`; `background 0.26s ease, box-shadow 0.26s ease, transform 0.16s ease`; `transform 0.28s cubic-bezier(0.2, 0.8, 0.2, 1), box-shadow 0.2s ease`; `transform 0.12s ease, box-shadow 0.18s ease`; `opacity 0.12s ease, transform 0.12s ease, visibility 0s linear 0.12s`; `background-color 0.15s ease, color 0.15s ease, box-shadow 0.15s ease`; `border-color 0.15s ease, box-shadow 0.15s ease, transform 0.1s ease`; `background 0.12s ease, border-color 0.12s ease, color 0.12s ease`; `border-color 0.12s ease, background 0.12s ease, color 0.12s ease`; `border-color 0.12s ease, box-shadow 0.12s ease, opacity 0.12s ease`; `transform 0.16s cubic-bezier(0.2, 0.8, 0.2, 1), box-shadow 0.16s ease`; `opacity 0.1s ease, transform 0.12s ease`; `background 0.14s ease, border-color 0.14s ease, color 0.14s ease, transform 0.12s ease`; `background 0.14s ease, border-color 0.14s ease`
- Animações: collapsibleContentEnter, animOverridePreviewPendingPulse, doctor-modal-in, doctor-skeleton-sheen, doctor-notice-in, about-update-spin
- Media queries: `@media (prefers-color-scheme: dark)`, `@media (forced-colors: active)`, `@media (max-width: 980px)`, `@media (max-width: 780px)`, `@media (prefers-reduced-motion: reduce)`, `@media (max-width: 720px)`, `@media (max-width: 760px)`, `@media (width > 720px)`, `@media (max-width: 620px)`, `@media (max-width: 640px)`
- Classes: 574
- Cores literais: `#f5f5f7` `#ffffff` `#ececef` `rgba(0, 0, 0, 0.05)` `#0a0a0c` `#18181b` `#6b6b70` `#9b9ba0` `rgba(0, 0, 0, 0.08)` `rgba(0, 0, 0, 0.06)` `#d97757` `#c4684a` `#d05d14` `#c4473a` `#ad392f` `#d4d4d8` `#b91c1c` `rgba(0, 0, 0, 0.15)` `rgba(0, 0, 0, 0.25)` `#1c1c1f` `#232327` `rgba(255, 255, 255, 0.05)` `#2e2e33` `#f4f4f5` `#a1a1aa` `#71717a` `rgba(255, 255, 255, 0.08)` `rgba(255, 255, 255, 0.06)` `#3f3f46` `rgba(255, 255, 255, 0.1)` `rgba(255, 255, 255, 0.2)` `#2f9e44` `#2f7a3d` `#d97706` `#b65f05` `#dc2626` `rgba(0, 0, 0, 0.075)` `#2563eb` `#16803c` `#8b5cf6` `#0891b2` `#c2410c` `#0369a1` `#4d7c0f` `#7e22ce` `#be123c` `#0f766e` `#a16207` `#4338ca` `#15803d` `#0e7490` `#6d28d9` `rgba(255, 255, 255, 0.09)` `#e08a6b` `#60a5fa` `#22c55e` `#a78bfa` `#22d3ee` `#fb923c` `#38bdf8` `#a3e635` `#c084fc` `#fb7185` `#2dd4bf` `#facc15` `#818cf8` `#4ade80` `#f87171` `rgba(0, 0, 0, 0.24)` `rgba(0, 0, 0, 0.10)` `rgba(0, 0, 0, 0.018)` `rgba(255, 255, 255, 0.025)` `#1a1a1d` `rgba(0, 0, 0, 0.025)` `rgba(255, 255, 255, 0.035)` `rgba(0, 0, 0, 0.045)` `rgba(217, 119, 87, 0.12)` `rgba(76, 166, 79, 0.15)` `#4ca64f` `rgba(255, 255, 255, 0.42)`

| Variável | Valor | Seletor |
|---|---|---|
| `--bg` | `#f5f5f7` | `:root` |
| `--panel-bg` | `#ffffff` | `:root` |
| `--sidebar-bg` | `#ececef` | `:root` |
| `--sidebar-hover` | `rgba(0, 0, 0, 0.05)` | `:root` |
| `--sidebar-active` | `#ffffff` | `:root` |
| `--sidebar-active-text` | `#0a0a0c` | `:root` |
| `--text-primary` | `#18181b` | `:root` |
| `--text-secondary` | `#6b6b70` | `:root` |
| `--text-tertiary` | `#9b9ba0` | `:root` |
| `--border` | `rgba(0, 0, 0, 0.08)` | `:root` |
| `--row-border` | `rgba(0, 0, 0, 0.06)` | `:root` |
| `--accent` | `#d97757` | `:root` |
| `--accent-hover` | `#c4684a` | `:root` |
| `--warning-action` | `#d05d14` | `:root` |
| `--danger-action` | `#c4473a` | `:root` |
| `--danger-action-hover` | `#ad392f` | `:root` |
| `--switch-off` | `#d4d4d8` | `:root` |
| `--switch-on` | `#d97757` | `:root` |
| `--switch-knob` | `#ffffff` | `:root` |
| `--toast-bg` | `#18181b` | `:root` |
| `--toast-text` | `#f5f5f7` | `:root` |
| `--toast-error` | `#b91c1c` | `:root` |
| `--scroll-thumb` | `rgba(0, 0, 0, 0.15)` | `:root` |
| `--scroll-thumb-hover` | `rgba(0, 0, 0, 0.25)` | `:root` |
| `--settings-disclosure-duration` | `0.2s` | `:root` |
| `--settings-disclosure-easing` | `cubic-bezier(0.22, 1, 0.36, 1)` | `:root` |
| `--settings-disclosure-fade-duration` | `0.15s` | `:root` |
| `--settings-disclosure-shift-duration` | `0.18s` | `:root` |
| `--settings-disclosure-shift` | `-4px` | `:root` |
| `--bg` | `#1c1c1f` | `:root` |
| `--panel-bg` | `#232327` | `:root` |
| `--sidebar-bg` | `#18181b` | `:root` |
| `--sidebar-hover` | `rgba(255, 255, 255, 0.05)` | `:root` |
| `--sidebar-active` | `#2e2e33` | `:root` |
| `--sidebar-active-text` | `#f5f5f7` | `:root` |
| `--text-primary` | `#f4f4f5` | `:root` |
| `--text-secondary` | `#a1a1aa` | `:root` |
| `--text-tertiary` | `#71717a` | `:root` |
| `--border` | `rgba(255, 255, 255, 0.08)` | `:root` |
| `--row-border` | `rgba(255, 255, 255, 0.06)` | `:root` |
| `--switch-off` | `#3f3f46` | `:root` |
| `--switch-knob` | `#f4f4f5` | `:root` |
| `--scroll-thumb` | `rgba(255, 255, 255, 0.1)` | `:root` |
| `--scroll-thumb-hover` | `rgba(255, 255, 255, 0.2)` | `:root` |
| `--doctor-pass` | `#2f9e44` | `.doctor-modal` |
| `--doctor-pass-strong` | `#2f7a3d` | `.doctor-modal` |
| `--doctor-pass-rgb` | `47, 158, 68` | `.doctor-modal` |
| `--doctor-warning` | `#d97706` | `.doctor-modal` |
| `--doctor-warning-strong` | `#b65f05` | `.doctor-modal` |
| `--doctor-warning-rgb` | `217, 119, 6` | `.doctor-modal` |
| `--doctor-critical` | `#dc2626` | `.doctor-modal` |
| `--doctor-critical-strong` | `#b91c1c` | `.doctor-modal` |
| `--doctor-critical-rgb` | `220, 38, 38` | `.doctor-modal` |
| `--recap-cell-covered` | `rgba(0, 0, 0, 0.075)` | `.recap-state-card` |
| `--recap-agent-claude` | `#d97757` | `.recap-state-card` |
| `--recap-agent-codex` | `#2563eb` | `.recap-state-card` |
| `--recap-agent-opencode` | `#16803c` | `.recap-state-card` |
| `--recap-agent-gemini` | `#8b5cf6` | `.recap-state-card` |
| `--recap-agent-whale` | `#0891b2` | `.recap-state-card` |
| `--recap-agent-fallback-0` | `#c2410c` | `.recap-state-card` |
| `--recap-agent-fallback-1` | `#0369a1` | `.recap-state-card` |
| `--recap-agent-fallback-2` | `#4d7c0f` | `.recap-state-card` |
| `--recap-agent-fallback-3` | `#7e22ce` | `.recap-state-card` |
| `--recap-agent-fallback-4` | `#be123c` | `.recap-state-card` |
| `--recap-agent-fallback-5` | `#0f766e` | `.recap-state-card` |
| `--recap-agent-fallback-6` | `#a16207` | `.recap-state-card` |
| `--recap-agent-fallback-7` | `#4338ca` | `.recap-state-card` |
| `--recap-agent-fallback-8` | `#15803d` | `.recap-state-card` |
| `--recap-agent-fallback-9` | `#b91c1c` | `.recap-state-card` |
| `--recap-agent-fallback-10` | `#0e7490` | `.recap-state-card` |
| `--recap-agent-fallback-11` | `#6d28d9` | `.recap-state-card` |
| `--recap-cell-covered` | `rgba(255, 255, 255, 0.09)` | `.recap-state-card` |
| `--recap-agent-claude` | `#e08a6b` | `.recap-state-card` |
| `--recap-agent-codex` | `#60a5fa` | `.recap-state-card` |
| `--recap-agent-opencode` | `#22c55e` | `.recap-state-card` |
| `--recap-agent-gemini` | `#a78bfa` | `.recap-state-card` |
| `--recap-agent-whale` | `#22d3ee` | `.recap-state-card` |
| `--recap-agent-fallback-0` | `#fb923c` | `.recap-state-card` |
| `--recap-agent-fallback-1` | `#38bdf8` | `.recap-state-card` |
| `--recap-agent-fallback-2` | `#a3e635` | `.recap-state-card` |
| `--recap-agent-fallback-3` | `#c084fc` | `.recap-state-card` |
| `--recap-agent-fallback-4` | `#fb7185` | `.recap-state-card` |
| `--recap-agent-fallback-5` | `#2dd4bf` | `.recap-state-card` |
| `--recap-agent-fallback-6` | `#facc15` | `.recap-state-card` |
| `--recap-agent-fallback-7` | `#818cf8` | `.recap-state-card` |
| `--recap-agent-fallback-8` | `#4ade80` | `.recap-state-card` |
| `--recap-agent-fallback-9` | `#f87171` | `.recap-state-card` |
| `--recap-agent-fallback-10` | `#22d3ee` | `.recap-state-card` |
| `--recap-agent-fallback-11` | `#a78bfa` | `.recap-state-card` |
| `--switch-knob-x` | `0` | `.switch` |
| `--switch-knob-x` | `16px` | `.switch.on` |
| `--volume-track-height` | `6px` | `.volume-control` |
| `--volume-thumb-diameter` | `18px` | `.volume-control` |
| `--volume-fill` | `100%` | `.volume-slider` |
| `--anim-override-fill` | `0%` | `.anim-override-slider-row input[type="range"]` |

## `src/styles.css`

- Fontes: -
- Tamanhos: -
- Raios: 1px
- Transições: -
- Animações: clawd-test-confetti-fall, clawd-test-shake, roam-walk-bob
- Media queries: `@media (prefers-reduced-motion: reduce)`
- Classes: 8
- Cores literais: -

## `src/tutorial.html`

- Fontes: `-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", Roboto, Helvetica, Arial, sans-serif`; `ui-monospace, SFMono-Regular, Menlo, Consolas, monospace`
- Tamanhos: 14px, 12px, 19px, 13.5px, 26px, 22px, 13px, 15px, 10.5px, 11.5px, 12.5px, 21px
- Raios: 999px, 22px, 18px, 10px, 8px, 6px, 4px 4px 7px 7px, 7px, 11px, 9px, 4px
- Transições: `width 0.18s ease`
- Animações: -
- Media queries: `@media (prefers-color-scheme: dark)`
- Classes: 76
- Cores literais: `#f5f5f7` `#ffffff` `#ececef` `#18181b` `#6b6b70` `#9b9ba0` `rgba(0, 0, 0, 0.08)` `rgba(0, 0, 0, 0.06)` `#d97757` `#c4684a` `#16803c` `rgba(22, 128, 60, 0.10)` `#2563eb` `rgba(37, 99, 235, 0.10)` `#b45309` `rgba(180, 83, 9, 0.11)` `#b4341d` `rgba(180, 52, 29, 0.10)` `#1c1c1f` `#232327` `#f4f4f5` `#a1a1aa` `#71717a` `rgba(255, 255, 255, 0.08)` `rgba(255, 255, 255, 0.06)` `#34d399` `rgba(52, 211, 153, 0.12)` `#60a5fa` `rgba(96, 165, 250, 0.12)` `#fbbf24` `rgba(251, 191, 36, 0.12)` `#f87171` `rgba(248, 113, 113, 0.12)` `rgba(217, 119, 87, 0.13)`

| Variável | Valor | Seletor |
|---|---|---|
| `--bg` | `#f5f5f7` | `:root` |
| `--surface` | `#ffffff` | `:root` |
| `--surface-alt` | `#ececef` | `:root` |
| `--text` | `#18181b` | `:root` |
| `--muted` | `#6b6b70` | `:root` |
| `--subtle` | `#9b9ba0` | `:root` |
| `--border` | `rgba(0, 0, 0, 0.08)` | `:root` |
| `--row-border` | `rgba(0, 0, 0, 0.06)` | `:root` |
| `--accent` | `#d97757` | `:root` |
| `--accent-hover` | `#c4684a` | `:root` |
| `--accent-text` | `#ffffff` | `:root` |
| `--ok` | `#16803c` | `:root` |
| `--ok-bg` | `rgba(22, 128, 60, 0.10)` | `:root` |
| `--info` | `#2563eb` | `:root` |
| `--info-bg` | `rgba(37, 99, 235, 0.10)` | `:root` |
| `--warn` | `#b45309` | `:root` |
| `--warn-bg` | `rgba(180, 83, 9, 0.11)` | `:root` |
| `--danger` | `#b4341d` | `:root` |
| `--danger-bg` | `rgba(180, 52, 29, 0.10)` | `:root` |
| `--bg` | `#1c1c1f` | `:root` |
| `--surface` | `#232327` | `:root` |
| `--surface-alt` | `#18181b` | `:root` |
| `--text` | `#f4f4f5` | `:root` |
| `--muted` | `#a1a1aa` | `:root` |
| `--subtle` | `#71717a` | `:root` |
| `--border` | `rgba(255, 255, 255, 0.08)` | `:root` |
| `--row-border` | `rgba(255, 255, 255, 0.06)` | `:root` |
| `--ok` | `#34d399` | `:root` |
| `--ok-bg` | `rgba(52, 211, 153, 0.12)` | `:root` |
| `--info` | `#60a5fa` | `:root` |
| `--info-bg` | `rgba(96, 165, 250, 0.12)` | `:root` |
| `--warn` | `#fbbf24` | `:root` |
| `--warn-bg` | `rgba(251, 191, 36, 0.12)` | `:root` |
| `--danger` | `#f87171` | `:root` |
| `--danger-bg` | `rgba(248, 113, 113, 0.12)` | `:root` |

## `src/update-bubble.html`

- Fontes: `-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif`; `"SF Mono", "ui-monospace", "Cascadia Code", "Fira Code", monospace`; `inherit`
- Tamanhos: 13px, 11px, 12px
- Raios: 16px, 6px, 10px, 2px, inherit, 3px, 8px
- Transições: `opacity 0.35s var(--ease-spring), transform 0.4s var(--ease-spring)`; `width 0.3s var(--ease-spring)`; `all 0.2s var(--ease-spring)`
- Animações: -
- Media queries: `@media (prefers-color-scheme: dark)`
- Classes: 17
- Cores literais: `#ffffff` `rgba(0, 0, 0, 0.08)` `rgba(0, 0, 0, 0.12)` `#18181b` `#71717a` `#374151` `#f4f4f5` `rgba(0, 0, 0, 0.06)` `rgba(0, 0, 0, 0.15)` `rgba(0, 0, 0, 0.25)` `#52525b` `#d1d5db` `#f9fafb` `#9ca3af` `#d97757` `#c4684a` `#dc2626` `#b91c1c` `rgba(255, 255, 255, 0.1)` `rgba(0, 0, 0, 0.3)` `rgba(255, 255, 255, 0.05)` `#a1a1aa` `#e4e4e7` `#09090b` `rgba(255, 255, 255, 0.06)` `rgba(0, 0, 0, 0.2)` `rgba(255, 255, 255, 0.2)` `rgba(255, 255, 255, 0.15)` `rgba(255, 255, 255, 0.14)` `#ef4444` `rgba(209, 90, 90, 0.72)` `rgba(153, 27, 27, 0.2)` `#d15a5a` `#fff` `#5a9eab` `#5b8dd9` `#5a9e6f`

| Variável | Valor | Seletor |
|---|---|---|
| `--ease-spring` | `cubic-bezier(0.22, 1, 0.36, 1)` | `:root` |
| `--card-bg` | `#ffffff` | `:root` |
| `--card-border` | `rgba(0, 0, 0, 0.08)` | `:root` |
| `--card-shadow` | `0 4px 16px rgba(0, 0, 0, 0.12), 0 1px 3px rgba(0, 0, 0, 0.08)` | `:root` |
| `--card-inset` | `none` | `:root` |
| `--text-main` | `#18181b` | `:root` |
| `--text-muted` | `#71717a` | `:root` |
| `--header-color` | `#374151` | `:root` |
| `--cmd-bg` | `#f4f4f5` | `:root` |
| `--cmd-border` | `rgba(0, 0, 0, 0.06)` | `:root` |
| `--cmd-color` | `#374151` | `:root` |
| `--cmd-shadow` | `inset 0 1px 2px rgba(0, 0, 0, 0.06)` | `:root` |
| `--scroll-thumb` | `rgba(0, 0, 0, 0.15)` | `:root` |
| `--scroll-thumb-hover` | `rgba(0, 0, 0, 0.25)` | `:root` |
| `--deny-bg` | `#ffffff` | `:root` |
| `--deny-color` | `#52525b` | `:root` |
| `--deny-border` | `#d1d5db` | `:root` |
| `--deny-hover-bg` | `#f9fafb` | `:root` |
| `--deny-hover-border` | `#9ca3af` | `:root` |
| `--primary-bg` | `#d97757` | `:root` |
| `--primary-hover-bg` | `#c4684a` | `:root` |
| `--progress-track` | `rgba(0, 0, 0, 0.08)` | `:root` |
| `--danger-bg` | `#dc2626` | `:root` |
| `--danger-hover-bg` | `#b91c1c` | `:root` |
| `--card-bg` | `#18181b` | `:root` |
| `--card-border` | `rgba(255, 255, 255, 0.1)` | `:root` |
| `--card-shadow` | `0 4px 16px rgba(0, 0, 0, 0.3)` | `:root` |
| `--card-inset` | `inset 0 1px 0 rgba(255, 255, 255, 0.05)` | `:root` |
| `--text-main` | `#f4f4f5` | `:root` |
| `--text-muted` | `#a1a1aa` | `:root` |
| `--header-color` | `#e4e4e7` | `:root` |
| `--cmd-bg` | `#09090b` | `:root` |
| `--cmd-border` | `rgba(255, 255, 255, 0.06)` | `:root` |
| `--cmd-color` | `#a1a1aa` | `:root` |
| `--cmd-shadow` | `inset 0 2px 4px rgba(0, 0, 0, 0.2)` | `:root` |
| `--scroll-thumb` | `rgba(255, 255, 255, 0.1)` | `:root` |
| `--scroll-thumb-hover` | `rgba(255, 255, 255, 0.2)` | `:root` |
| `--deny-bg` | `rgba(255, 255, 255, 0.05)` | `:root` |
| `--deny-color` | `#e4e4e7` | `:root` |
| `--deny-border` | `rgba(255, 255, 255, 0.1)` | `:root` |
| `--deny-hover-bg` | `rgba(255, 255, 255, 0.1)` | `:root` |
| `--deny-hover-border` | `rgba(255, 255, 255, 0.15)` | `:root` |
| `--primary-bg` | `#d97757` | `:root` |
| `--primary-hover-bg` | `#c4684a` | `:root` |
| `--progress-track` | `rgba(255, 255, 255, 0.14)` | `:root` |
| `--danger-bg` | `#ef4444` | `:root` |
| `--danger-hover-bg` | `#dc2626` | `:root` |

