# mdame

A markdown viewer and editor in your browser, beside your terminal, lighter
than VS Code.

Run `mdame` in a folder, and its markdown opens in a browser tab: rendered,
with Mermaid diagrams, and updated as the files change on disk. It is made for
work in the terminal, with a coding agent that writes its plans and specs in
markdown. You read them as they change, and fix a line in place. mdame is one
Rust binary, and with its tab it takes 64 MB of memory on a small folder, where
VS Code takes 1 GB.

I was looking for a markdown editor, and I tried
[mdlive](https://github.com/bearded-giant/mdlive) for a short time. Then I built
my own, as a learning project: a way to practise software engineering with a
coding agent.

![An agent rewrites its plan, and mdame updates the page: a bar marks each
changed block, and the status bar lists another file that changed. Then diff
mode shows the text that you last saw.](docs/demo.gif)

0.3.0 is an early release. I have used it on Linux only. The tests pass on
macOS too, except one that needs a Linux feature. mdame does not run on Windows.

## Install

With Homebrew, on macOS or Linux:

```sh
brew install KamalF/tap/mdame
```

With mise, from the release archives:

```sh
mise use -g github:KamalF/mdame
```

With Cargo, from the source, with Rust 1.91 or later:

```sh
cargo install --locked mdame
```

On Linux, you can also download the archive for your system from the
[latest release](https://github.com/KamalF/mdame/releases/latest), and put
`mdame` in a folder of your `PATH`, such as `~/.local/bin`. The binaries are
static, so they run on any distribution. On macOS, use Homebrew or mise: the
binaries are not notarized, so macOS blocks one that a browser downloaded.

From 0.1.1, each archive has an attestation: a record, signed by GitHub, that
the release workflow of this repository built it. To check an archive:

```sh
gh attestation verify mdame-x86_64-unknown-linux-musl.tar.xz --repo KamalF/mdame
```

## With a coding agent

mdame shows the markdown files in hidden folders too, where agents keep their
plans. To see the plans of Claude Code, set `plansDirectory` in
`.claude/settings.json`, so that it writes them in the project:

```json
{
  "plansDirectory": ".claude/plans"
}
```

If your `.gitignore` lists `.claude/`, mdame does not show it. To show it, but
not the git worktrees that Claude Code keeps there, add these lines to a
`.ignore` file at the root of the project:

```gitignore
!.claude/
.claude/worktrees/
```

Then run `mdame` at the root of the project, and ask Claude Code for a plan.

1. The plan shows in the status bar, which lists the files that changed. A
   click opens it.
2. Press `e` to edit it, for example to drop a step, and save with Ctrl+S (⌘S
   on macOS). The editor opens at the part that the view showed. Press Esc to
   go back to the view, at the part that the editor showed, and tell the agent
   to read the plan again.
3. When the agent rewrites the plan, a bar marks each block that changed. `h`
   opens diff mode, where "Last seen" shows the text that you last saw, and
   its Restore button brings it back.

An agent can also show you a file: `mdame --reuse docs/plan.md` opens it in a
new tab of the mdame that serves the project, then exits. If no mdame serves
the file, the command fails, instead of starting a server that would outlive
the agent's command. To tell Claude Code, add a line such as this one to your
`CLAUDE.md`: "To show me a markdown file, run `mdame --reuse <file>`." Add it
only for an agent that runs without a sandbox: in a sandbox set up as below,
`--reuse` fails, and the agent must not run `mdame` outside that sandbox.

Each request to mdame needs a token, so that other programs on your machine
cannot change your files through it. An agent that can read the token can use
it too. If your agent runs in a sandbox, deny it reads and writes of
`~/.local/state/mdame/` (or `$XDG_STATE_HOME/mdame/`), which holds the token,
and writes of the folders that lead to it, such as `~/.local`. An agent that
can write there can get the token: a socket of its own in the state folder gets
it from your next `mdame PATH`, and a token file of its own becomes the token
at the next start. Also deny it reads of your browser's profile, whose cookies
hold the token too, and give it a PID namespace of its own: the URL that mdame
opens is on the command line of your browser for a moment, with a code that
stands for the token. The sockets that `--reuse` uses are in the state folder,
and a socket gives a code only to a command that sends the token: an agent in
such a sandbox cannot use `--reuse`. Keep its `mdame` in the sandbox all the
same, and do not approve a retry outside it: a `mdame` command that can read
the token gives its caller a code in any URL that it prints, such as with
`--no-open`, and the code gives the token. Only you may write in the folders
that lead to the state folder: another account that can write in one can get
the token, as for OpenSSH keys.

## Usage

```sh
mdame [PATH]
```

mdame opens the folder or file at `PATH` in your browser. Without `PATH`, it
opens the current folder. By default, it listens on 127.0.0.1. `mdame --help`
lists the options.

If a mdame runs already and serves `PATH`, `mdame PATH` opens a new tab on that
mdame, then exits: no second server starts. A mdame serves its folder and each
file in it, at any depth. A subfolder still gets a mdame of its own. With `-p`,
`-H` or `--read-only`, mdame always starts a new server. A command hands off
only to a mdame of the same user, and a mdame answers only the commands of
that user: the system tells each one who runs the other. The command must
also send the token: if it cannot read it, it starts a new mdame, and with
`--reuse` it fails. If the token file no longer holds the token of a running
mdame, such as after you deleted the file, that mdame refuses the command too:
restart it.

- It renders GitHub-flavoured markdown, with alerts, footnotes and Mermaid
  diagrams, and updates the page when a file changes on disk. Wide tables,
  code blocks, diagrams and images grow past the text column, which keeps
  its width. Ctrl+P prints the file alone, in the Light theme, or saves it as
  a PDF. A diagram prints in the theme of the screen: for light diagrams on
  paper, pick a light theme first. The status bar gives the words of the file
  and its reading time.
- It shows and edits the markdown files in hidden folders too, such as the
  plans of a coding agent in `.claude/plans/`. Other files there stay out,
  also when mdame opens a hidden folder, or a folder in one, such as a
  worktree in `.claude/worktrees/`. `.git` and `.mdame` stay out.
- When a file changes on disk, a bar at the left marks each block that changed
  since you last saw the file. The status bar lists the other markdown files
  that changed, and a click opens one.
- `s` searches the contents of the files.
- `q` copies the lines that you select as a markdown quote, with the path and
  the line numbers, such as `docs/plan.md:3-4`, to paste into an agent.
- It edits files in the browser, with CodeMirror. `n` creates a file. Paste
  or drop an image into a markdown file: mdame saves it beside the file, and
  links it at the cursor.
- It keeps revisions of each file that it saves (the last 20 by default), and
  restores them. Its diff mode shows them inline or side by side. It also
  shows the version that you last saw, and restores it. The revisions live in
  a `.mdame` folder at the root, which holds its own `.gitignore`.
- With `--read-only`, mdame refuses every change to the files, and offers no
  editor: for a folder that you only watch, or that you share on your network
  with `-H 0.0.0.0`. An open tab reloads when mdame restarts with or without
  it, or with other keys. On a share, anyone with the link can read every file
  of the folder, also the files that the tree hides, such as `.env` or
  `.git/config`. mdame serves plain HTTP, so a device that watches the network
  can get the link too. Share only a folder that holds nothing secret, on a
  network that you trust.

Files that `.gitignore` hides stay out of the tree and the search, but anyone
who has the link to mdame can still open them. Changes in the folders that it
hides stay out of the list of changes. To hide more, such as the git worktrees
that an agent keeps in `.claude/worktrees/`, list them in a `.ignore` file at
the root of the folder, or in `.git/info/exclude`. Both use the syntax of
`.gitignore`.

mdame leaves out a folder whose ignore file it cannot read safely: a file over
16 KiB, one that is not a regular file, such as a link to `/dev/zero`, or one
in `/proc`. Past 1 MiB of ignore files in all, it also leaves out the folders
that hold more. The terminal names each file or folder that it leaves out. If
such a file is in the folder that mdame opens, or in a folder above it, the
tree is empty, and the page names the file too.

For the keyboard shortcuts, press `?` or click the keyboard button in the status bar.
To change the keys of the page, such as `e` to edit, add a `[keys]` table to
`~/.config/mdame/config.toml`, and restart mdame:

```toml
[keys]
edit = "i"
revisions = ["h", "r"]
```

The actions are `edit`, `revisions`, `new_file`, `quote`, `search`, `filter`,
`sidebar` and `help`. If two actions have the same key, mdame stops at start
and says which.

## Compared with VS Code

VS Code previews markdown and edits it, but it is a whole IDE. With the preview
open, it takes 16 times the memory of mdame and its tab on a small folder, and
8 times on a large one.

Measured on Linux on 7 November 2026, with
[scripts/memory.sh](scripts/memory.sh), as PSS: a memory page that several
processes share counts once, split between them. For mdame, the server and the
process of its tab in Chromium count; your browser is open anyway. For VS Code,
every process counts. It ran with no extension, and with the preview of the file
open beside the text.

| Folder and file | mdame 0.1.0-rc.2 | VS Code 1.145.2 |
| --- | --- | --- |
| This repository, `README.md`, after one minute | 64 MB | 1,003 MB |
| [mdn/content](https://github.com/mdn/content) (14,751 folders), the page of `Array`, after two minutes | 144 MB | 1,138 MB |

## Similar projects

- [mdserve](https://github.com/jfernandez/mdserve) shows the markdown that an
  agent writes, live in the browser. mdlive, and then mdame, come from it. It
  has no editor. In a folder, it lists only the files at the top level, so
  `.claude/plans/` stays out. It was archived in September 2026.
- [mdlive](https://github.com/bearded-giant/mdlive), a fork of mdserve, adds an
  editor, revisions, file operations and a macOS app. When a file changes, each
  tab reloads the whole page. mdame updates only the blocks that changed, keeps
  the scroll position, and marks what changed since you last saw the file.
- [grip](https://github.com/joeyespo/grip) shows a README as GitHub will show
  it. It sends the file to GitHub's markdown API, which limits the requests per
  hour. mdame renders on your machine.
- [glow](https://github.com/charmbracelet/glow) renders markdown in the
  terminal, where a Mermaid diagram stays code.
- [Obsidian](https://obsidian.md) is a notes app built on Electron, as VS Code
  is, and it is not open source.
- [SilverBullet](https://silverbullet.md) is a notes app in the browser, on
  markdown files too, with wiki links, queries, and Lua to program it. To me it
  is a great project: comprehensive, and a good fit if you like to tinker.
  mdame aims to be simpler.

mdame does not repeat what the browser and the terminal already do. Browser
tabs are its tabs, and browser zoom sets the text size. You rename, move and
delete files in the terminal, and mdame follows. For a documentation site, use
a generator such as [mdBook](https://rust-lang.github.io/mdBook/) or
[MkDocs](https://www.mkdocs.org).

## Themes

The palette button at the right of the status bar opens View options. There,
pick the theme: System, Light, Dark, the four flavours of Catppuccin, Minimal
Light and Minimal Dark, or one of yours. System follows the light or dark mode
of your OS. In each built-in theme, text, links and code colours have a
contrast of 4.5:1 at least on the backgrounds of the theme: where the
original colour is fainter, mdame darkens or lightens it. A theme of yours is a CSS file in
`~/.config/mdame/themes/`. [web/themes/README.md](web/themes/README.md) lists
its variables, with a template.

View options also sets the font of the text: Default, or Mono for a monospace
font. It sets the width of the text too: Default (the theme's width, 60
characters in the built-in themes, 72 with Mono), Wide (80 characters) or Full
(the whole pane).

At the right of the text, an outline lists the h2 and h3 headings of the file.
View options hides it.

View options also turns on Vim keys in the editor. Then `:w` saves, `:q`
closes the editor, and Esc goes back to normal mode.

The editor underlines spelling mistakes, with your browser's dictionary. View
options turns this off. If your browser checks spelling online, as Chrome does
with Enhanced spell check, it sends the text that you edit to its vendor.

## Design, tests and reviews

I made the design decisions, and Claude Code wrote most of the code. mdame was
built in 10 milestones.

### Design

Each job goes to one well-tested library: comrak renders the markdown, ammonia
sanitizes the HTML, CodeMirror edits, and Mermaid draws the diagrams. The
server owns the files, and the browser owns the presentation. When a file
changes, the page updates only what changed. A feature that needs a new
subsystem goes to a list for later. The aim is a codebase that you can read in
an afternoon.

### Tests

Each test checks one rule, and its name states that rule. Each rule has its
tests at one layer: the lowest one that sees it. The tests use the real parts,
with no mocks: real files in a temporary folder, and the real HTTP router.
Rendering has snapshot tests, and paths and URLs have property tests. From
milestone 6, at the end of each milestone, `cargo mutants` changes the code to
find the rules that no test checks. CI runs the tests on Linux and macOS. On
macOS, it skips one test of saving, which needs a Linux feature. After each
release, CI installs mdame with Homebrew, and checks that it starts.

### Reviews

Before each commit, I read its code and checked that I understood it. At the
end of each milestone, fresh Claude Code sessions reviewed the whole milestone,
in rounds. The fixes got their own commits. The loop stopped when
a round found nothing that needed a fix, after 2 to 29 rounds. From milestone
5, a manual checklist in the browser then closed each milestone.

## Credits

mdame is a rebuild of [mdlive](https://github.com/bearded-giant/mdlive), itself
a fork of Jose Fernandez's [mdserve](https://github.com/jfernandez/mdserve).
Both are MIT licensed. The icons come from [Lucide](https://lucide.dev) (ISC),
and some of them derive from [Feather](https://github.com/feathericons/feather)
(MIT). The built-in themes take their colours from GitHub's
[Primer](https://primer.style) (`@primer/primitives`, MIT),
[Catppuccin](https://catppuccin.com) (MIT) and
[Minimal](https://github.com/kepano/obsidian-minimal) (MIT). `NOTICE` carries
their notices, and `LICENSE` the copyright lines of mdlive. The fonts are IBM
Plex Sans and IBM Plex Mono,
under the SIL Open Font License 1.1. The page bundles them and other npm
packages, such as CodeMirror and Mermaid:
`web/dist/assets/THIRD-PARTY-LICENSES.txt` carries their licence texts. Each
release archive carries those of the Rust crates in the binary, in
`THIRD-PARTY-LICENSES-RUST.txt`.

## License

MIT. See `LICENSE`.
