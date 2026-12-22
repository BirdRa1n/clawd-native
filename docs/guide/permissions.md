# Permissions

<p align="center"><img src="../media/pet/needs-you.png" width="170" alt="Clawd raising a light bulb"></p>

When an agent wants to run something that needs your OK, a bubble opens beside the pet.

<picture><source media="(prefers-color-scheme: dark)" srcset="../media/screens/bubbles-dark.png"><img src="../media/screens/bubbles-light.png" width="100%" alt="A permission request, a question and a plan"></picture>

| Bubble | You can |
|---|---|
| **Permission Request** | *Allow*, *Deny*, or take one of the agent's own suggestions, such as *Always allow* |
| **Needs Input** | Choose an option or type another answer, then *Submit Answer* |
| **Plan Review** | *Approve*, or *Suggest changes* and say what |

*Go to Terminal* always takes you back to the session instead.

While a permission bubble is on screen, **⌘⇧Y** allows and **⌘⇧N** denies the newest one (Ctrl+Shift+Y and Ctrl+Shift+N on Windows).

## The rule that does not change

> [!IMPORTANT]
> **Doubt never answers.** If the time runs out, the app closes, a channel fails or a reply makes no sense, nothing is sent. The agent then asks in its own way, as if the pet were not there.

<picture><source media="(prefers-color-scheme: dark)" srcset="../media/art/permission-dark.svg"><img src="../media/art/permission-light.svg" width="100%" alt="How a request is decided: Do Not Disturb never answers, automation covers only what you chose, and anything in doubt comes back to you"></picture>

## Automation

*Settings › Permissions & approval* says who answers. It starts at *Ask every time*.

<picture><source media="(prefers-color-scheme: dark)" srcset="../media/screens/settings-permissions-dark.png"><img src="../media/screens/settings-permissions-light.png" width="100%" alt="The Permissions and approval tab"></picture>

| Mode | Tools | Questions | Plans | Afterwards |
|---|---|---|---|---|
| **Ask every time** | You | You | You | |
| **Question prompts only** | Allowed for you | You | You | Stays until you change it |
| **Auto-approve** | Allowed for you | Answered for you | Approved for you | Goes back to *Question prompts only* when the app starts again |

Unknown tools are never covered by *Question prompts only*.

> [!WARNING]
> With *Auto-approve* nobody looks at what your agent runs. Use it only where a mistake costs nothing.

### Two extra checks

**Ask me before auto-allowing destructive commands** stops an automatic answer and brings the bubble back when a command looks like one of these. It is off until you turn it on.

| Kind | Examples |
|---|---|
| Rewrites history | `git push --force`, `git reset --hard`, `git filter-repo` |
| Deletes in Git | `git push --delete`, `git branch -D`, `git clean -f` |
| Deletes files | `rm -r`, `rm -f` |
| Publishes | `npm publish`, `cargo publish`, `twine upload`, `gem push` |
| Changes GitHub | `gh repo delete`, `gh release delete`, making a repository public |
| Destroys infrastructure or data | `terraform destroy`, `kubectl delete`, `DROP TABLE`, `TRUNCATE TABLE` |

It reads the command; it is not a shell. A command that it cannot read is held too. It is a reminder, **not a protection**: a script can do any of this without showing it.

**Your own review command** decides whether an automatic answer may go on. It has no control on screen; set it in `~/.clawd-native/settings.json`:

```json
{
  "permissionReviewCommand": ["/usr/local/bin/my-review", "--strict"],
  "permissionReviewTimeoutMs": 5000
}
```

It runs without a shell and gets one JSON object, with `tool`, `toolInput`, `agent`, `sessionId` and `cwd`. Exit code **0** lets the automatic answer go on. Any other code, or more than the time (250 to 60,000 ms), leaves the bubble waiting for you. It can only make things stricter.

### Trusting one session

A Codex conversation started in a terminal on this computer can have its own rule: ask every time, or allow its ordinary tools. Set it on its card in the Dashboard, or with the last button of its bubble. Trust ends with the session or when the app restarts, and never covers questions or plans. Claude Code sessions follow the global rule.

---

<div align="center">

← [Pets and themes](pets-and-themes.md) · [**Documentation**](../README.md) · [Sessions](sessions.md) →

</div>
