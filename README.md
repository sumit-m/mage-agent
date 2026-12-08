# mage-agent

A Buzz custom harness with no LLM behind it. Mention it in a channel and it runs
the `mage` image CLI, posts the terminal output with the image and its `.json` sidecar attached, and can
commit the image and its `.json` sidecar to a repository bound to the channel.

```
@mage gen a red fox at dawn --aspect landscape --res 2K
@mage gen --preset logo acme rocket --repo assets/logos/
@mage gen a red fox --repo site:img/hero.jpg
@mage gen make the sky purple             (with an image attached to the message)
@mage gen the fox from @image1 on @image2  (with two images attached)
@mage gen make it night --image site:img/hero.jpg --repo site:img/
@mage jobs
```

- Every mage command and flag passes through unchanged, except `--output`, which
  mage-agent sets to a temp directory. `--image` takes only `<repo>:<path>`: a
  local path or URL is refused, since the agent can read every Folder of every
  channel it is in. Attach other files to the message.
- Every image attached to the message goes to mage as `--image`, in order (mage
  0.7 folded `edit` into `generate --image`): the first is the primary, the rest
  are `@image2`, `@image3`… in the prompt. A request with its own `--image` keeps
  it instead. An older `edit --src` message still works; it becomes
  `generate --image`.
- Only repositories and Folders bound to the request's channel are used, by id,
  name or `<owner-hex>/<repo>`. A DM has none; a solo channel has its own.
- `--image <repo>:<path>` takes the file from the default branch of a repository
  bound to the channel (by id or name).
- `--repo <path>` uses the channel's only bound repository; `--repo <repo>:<path>`
  picks one by id or name. A path ending in `/`, or without a file extension, is
  a directory that keeps mage's file names; a path with an extension names the
  image (the extension follows the real image) and its sidecar shares the stem.
- Commits go straight to the repository's default branch, using the agent's Git
  identity from the harness. A protected branch rejects the push and the reply
  says so; the image is still posted.
- The commit message is mage's reply without its `url:` line (the CDN link
  expires after 30 days), on one line: `model: …, 10s, history_id: …`.
- With an image, the reply (channel or DM) is only notes (a failed repo save
  among them), then the image: Buzz Desktop hides the attached sidecar's file
  card and shows its prompt, model, size, time and history id in a sidebar
  beside the image. Other clients still see the `.json` as a file. Without an
  image, the reply is mage's output.
- Each sidecar gets a `buzz` block: `mode` (`edit` with images, else
  `generate`), the attached images as `sources` (each upload's imeta `url`, `m`,
  `x`, `size`, `dim`, in order; `source` repeats the first for older Desktops)
  and the `repo` it was saved to (`<owner>/<repo>`, only once the save
  succeeded). The sources are never saved to the repo. Buzz's sidebar uses the
  block for the source images, Regenerate (the same request and images posted again by
  the viewer) and the repo button, which finds the image in the repo by file
  name and moves or copies it there. Desktop commits those moves as the Mage
  agent too (its key, name and email), so the history reads the same.
- Buzz's message-box panel (an Image toggle, model, aspect, resolution, preset,
  repo folder) sends the prompt as the message text and its settings in a hidden
  `buzz-composer` tag. mage-agent passes every setting to mage explicitly; only
  Auto aspect and resolution, offered while images are attached, leave the flag
  out so mage follows the primary image. `@name` words in the prompt are kept
  for mage. `install.ps1` writes the panel into `mage.json`.
- On Mango models an attached image can be put in the prompt with its Insert
  badge or `@` autocomplete: it shows as a small thumbnail and is sent as
  `@image1`, `@image2`…. Send is blocked above the model's `max_refs`. FLUX 2 and
  Z-Image use only the primary image, so they offer neither; a typed `@…` is
  sent as is.
  Each control's `sidecarKey` names the sidecar field it comes from, so Edit on
  a chat image starts from its settings.
- The Model, Aspect ratio and Resolution menus come from mage's `models.ini`,
  and the Preset menu from `presets.ini`. The panel's `refresh` entry makes
  Buzz run `mage-agent --refresh-panel` (with `BUZZ_HARNESS_FILE` naming
  `mage.json`) when one of those menus opens, so an ini edit shows up without
  a reinstall; mage-agent also refreshes when it starts as an agent. Each
  aspect and resolution is offered only for the models that list it, with the
  model's `aspect_size_<res>` pixel sizes. On a model switch an aspect or
  resolution the new model has is kept; one it lacks becomes the new model's
  `aspect_default` / `res_default`. Speed shows under each model. Resolutions
  are offered upper-case (mage accepts either case). mage-agent adds `--arch`
  from `models.ini` for the chosen model, since mage defaults it to mango.
  Presets whose names have spaces or quotes are left out, and a preset's
  setting for a menu the panel lacks is dropped, since Buzz would reject the
  whole panel.
- The panel's Character and Reference menus (shown only for models with
  `assets=yes` in `models.ini`) list your mage assets (`mage
  assets --json`, written into `mage.json` by `mage-agent --refresh-assets`,
  which Buzz runs each time a menu opens and once per mention when you type
  `@`; `install.ps1` fills them once). A pick puts `@handle` in the prompt,
  which mage resolves itself. Buzz shows known handles in bold yellow and
  unknown ones in bold grey, with chips above the prompt, and lists the
  assets an image's prompt names in its info sidebar.
- Overlapping requests each run the CLI, which queues them and runs one at a time.
- Repositories are reached through a temporary blobless clone (`--depth 1
  --filter=blob:none`) deleted with the job: a save uploads only the new files
  and `--image` fetches only that file. A relay that doesn't serve partial clones
  sends every file of the latest commit instead.
- Each job works in `%TEMP%\mage-agent\<message id>`, deleted once the reply is
  posted. A folder left by an agent stopped mid-job is removed the next time
  mage-agent starts, once it's more than a day old.

## Install

```powershell
.\install.ps1 -MageSource ..\buzz\.scratch\mage
```

This builds the release binary, puts `mage-agent.exe` (and, with
`-MageSource`, `mage.exe`, `config.ini`, `presets.ini`, `models.ini`, replacing any installed
copies) in `%LOCALAPPDATA%\Programs\mage`, and writes
`%APPDATA%\xyz.block.buzz.app.dev\custom_harnesses\mage.json`. `just reset`
deletes that file; run the script again afterwards. Use `-App prod` for the
installed app.

Then create an agent named `mage` in Buzz Desktop with the **Mage** harness and
add it to the channels it should serve.

## Environment

| Variable | Default |
|---|---|
| `MAGE_CLI` | `mage.exe` next to `mage-agent.exe`, else `mage` on `PATH` |
| `BUZZ_CLI` | `buzz` on `PATH` (Buzz puts its sidecars there) |
| `MAGE_HOME` | where mage keeps `config.ini` and its ini files; also where mage-agent reads them |
| `MAGE_AGENT_PUBLISH_MENU` | `1`; `0` stops publishing the panel to the relay |

Buzz supplies `BUZZ_RELAY_URL`, `BUZZ_PRIVATE_KEY`, the Git credential helper and
the commit identity. `mage.exe` runs without the Buzz keys in its environment.

## The panel on the relay

When it runs as an agent, mage-agent also publishes its panel to the relay, for
clients that can't read Buzz Desktop's `custom_harnesses` folder (the web
client). The event:

- kind `30078` (NIP-78 application data), signed with the agent's own key
  through `buzz raw publish`, so each agent identity has one current panel;
- tags `["d", "buzz-composer"]`, `["harness", "mage"]` and an `alt` text;
- content `{"v": 1, "harness": "mage", "label": "Mage", "composer": {…}}`,
  where `composer` is the block `install.ps1` writes into `mage.json`, built
  from `models.ini`, `presets.ini` (in `MAGE_HOME` when set) and
  `mage assets --json`, minus the `refresh` commands only Desktop can run.

It is rebuilt every 30 seconds (assets every 15 minutes) and published again only when it
changes. A client reads it with
`{"kinds": [30078], "authors": [<agent pubkey>], "#d": ["buzz-composer"]}`
and sends requests the same way the Desktop panel does: the prompt as the text
and the settings in the hidden `["buzz-composer", "mage", json]` tag.
`MAGE_AGENT_PUBLISH_MENU=0` turns publishing off.

## How it talks to Buzz

buzz-acp sends each mention as an ACP `session/prompt`. mage-agent reads the
event blocks (`Event ID`, `Channel`, `Content`, `Tags`) and the `--reply-to`
anchor from `<context>`, and ignores context sections and events from an earlier
turn. Each new event runs on its own thread; the prompt is answered when its
jobs finish. On `session/cancel` (Buzz's steer path when a second mention arrives
mid-job) it answers `cancelled` at once and lets the job finish and post. While a
prompt is open it sends a `keepalive` session update every 5 minutes, so a job
waiting in mage's queue doesn't trip buzz-acp's idle timeout.

Every command a turn runs (the mage CLI, `buzz`, `git`) is reported as an
ACP tool call: its command line and stdin, then its output and exit code, each
cut at 16 KB. buzz-acp passes them to the owner, encrypted, and the web app's
Activity tab shows them. Commands outside a turn (the panel refresh) aren't
reported.

The prompt layout is written for models, not as an API: if Buzz changes it,
`src/prompt.rs` and its tests are the place to update.

## Test

```
cargo test
MAGE_AGENT_SAMPLE_JPEG=<a mage jpeg> cargo test -- --ignored
```
