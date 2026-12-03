# key-boy

key-boy (`kb`) reads the keybinds from your apps' own configs and shows them all in one place: a live keyboard diagram that lights up as you hold keys, plus a search view. It can also write binds you define back into each app's config.

## How it works

On startup kb reads every `*.conf` file under `~/.config/key-boy/` (or `$KB_CONFIG_DIR`), including files in subfolders. Each file can hold adapter settings, keybinds, or both. A file applies to the app named by its file name (`kitty.conf` is kitty), until an `app <name>` line switches to another app.

### Adapters

An adapter tells kb how to read and write one app's keybinds. kb ships with adapters for kitty, rift, nvim and fish. Any setting you write replaces the built-in one.

```conf
# ~/.config/key-boy/kitty.conf
config   ~/.config/kitty/kitty.conf
line     map {keys} {action}
get      some-command
reload   pkill -USR1 -x kitty
sym      ctrl+shift kitty_mod
```

- `config` is the app's config file.
- `line` is the shape of one bind line. kb uses it both to read binds and to write them.
- `get` is optional. It's a command that prints the app's live binds.
- `reload` runs after kb writes to the config.
- `sym` gives kb's name for a key or modifier, then the app's name for it.
- `section` limits reading to certain headers, such as `[keys]`.
- `notation vim` reads `<C-x>`-style keys.
- `mods` and `seq` set the app's separators.
- `write`, `anchor` and `comment` control where kb writes its block.

A `get` command can be any shell command that prints one bind per line as `keys<TAB>action[<TAB>mode[<TAB>description]]`. kb reruns it every time it reloads.

### Keybinds

Keys are written as mods and a key joined by `+`, with `>` between steps of a sequence: `cmd+shift+enter`, `ctrl+enter>s`, `space>f>f`.

```conf
map cmd+shift+n   new_os_window   # New OS window
map ctrl+c                        # Copy or interrupt

[n]
map space>f>f   <cmd>Telescope find_files<cr>   # Find files
```

- A `map` line with an action is a bind you want in the app. `kb apply` writes it there.
- A `map` line with only a `# nickname` gives a friendly name to a bind the app already has.
- A `[mode]` header sets the mode for the lines below it.

`kb apply` checks each bind against the app's existing binds first. It skips any that would clash (`--force` overrides this) and shows a diff before writing. It writes only between `>>> key-boy >>>` and `<<< key-boy <<<` marker lines, never anywhere else in the file.

## Usage

```
kb                          keyboard view (hold keys to see what they do)
kb search [query]           search view
kb list [query]             print matching binds
kb apply [app...] [--yes] [--force]
kb check                    report config problems
```

Queries take free text plus `app:<name>` and `mode:<mode>`. Watching held keys live needs a terminal that supports the kitty keyboard protocol, such as kitty. Elsewhere kb shows the last key combination you pressed.

## Installation

### Prebuilt binary (macOS, Apple silicon)

Download `kb` from the [latest release](https://github.com/Axelph237/key-boy/releases/latest) and put it on your `PATH`:

```sh
curl -L https://github.com/Axelph237/key-boy/releases/latest/download/kb-aarch64-apple-darwin.tar.gz | tar -xz
mkdir -p ~/.local/bin && mv kb ~/.local/bin/
```

If you downloaded the archive in a browser instead, macOS may block the binary. Clear the block with `xattr -d com.apple.quarantine ~/.local/bin/kb`.

### From source

You need a Rust toolchain ([rustup.rs](https://rustup.rs)).

```sh
git clone https://github.com/Axelph237/key-boy.git
cd key-boy
cargo install --path .
```

Or install without cloning: `cargo install --git https://github.com/Axelph237/key-boy`. Either way, this puts `kb` in `~/.cargo/bin`.

Run `kb check` to see what it found.

---

This project was generated using Claude Opus 5.5 (`claude-opus-5-5`).
