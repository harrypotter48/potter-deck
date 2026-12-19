# The Wand: PotterDeck's local protocol (v1)

The Wand lets a program running **inside a PotterDeck pane** ask PotterDeck about its tabs and panes, and
move around the window, with the same actions the spells (`geminio`, `accio`, `pensieve`…) already offer.

It is deliberately small:

- **Read and move only.** No command writes to a pane: there is no way to send text or keys, paste, or change
  `config.toml` through the Wand. The command list is closed and `hello` publishes it.
- **Only from PotterDeck's own panes.** The socket lives in a private directory (`0700`) and its path is handed
  to the shells through the `POTTERDECK_SOCKET` environment variable. There is no network port and no fixed path.
- **Spec:** `specs/archive/017-wand-protocol/spec.md` (Spanish).

## Quick start

Inside a PotterDeck pane:

```sh
legilimens hello            # the spell; the plain form is `term api hello`
legilimens panes
legilimens pane id=12
legilimens split direction=right
```

`legilimens` prints the JSON reply and exits with status 1 when the reply has `"ok": false`.

## Wire format

One request per connection, one JSON line each way.

1. Connect to the Unix socket named by `POTTERDECK_SOCKET`.
2. Send a 13-byte header followed by the request line (UTF-8, at most 16 KiB):
   - 8 bytes: your pane id (`POTTERDECK_PANE`), big-endian `u64`;
   - 4 bytes: zero, big-endian `u32`;
   - 1 byte: the value `3` (a Wand request).
3. Shut down the write side of the connection.
4. Read the reply until the connection closes. It is one JSON line (up to 1 MiB).

A request that gets no answer in 4 seconds fails. A line that does not start with `{` never reaches the Wand: the
older text protocol used by the spells keeps working unchanged.

### Request

```json
{"v":1,"id":7,"cmd":"pane","args":{"id":12}}
```

| Field  | Meaning |
|--------|---------|
| `v`    | Protocol version. Must be `1`. |
| `id`   | Optional number or string; echoed back unchanged. |
| `cmd`  | Command name (see below). |
| `args` | Optional object. Unknown arguments are rejected. |

Any other field in the request is rejected. Nesting deeper than 8 levels is rejected.

### Reply

```json
{"v":1,"id":7,"ok":true,"data":{}}
{"v":1,"id":7,"ok":false,"error":"no existe el panel 99"}
```

Errors are never fatal: the window keeps running and nothing changes. Messages are in Spanish, like the spells.

## Commands

### Queries (read-only)

| Command | Arguments | `data` |
|---------|-----------|--------|
| `hello` | none | `{potterdeck, protocol, commands}` |
| `tabs`  | none | list of `{id, title, space, selected, panes}` in tab-bar order |
| `panes` | none | list of panes (below) |
| `pane`  | `id` (optional, default: the calling pane) | one pane |

A tab `id` is its 1-based position in the tab bar, so it changes when tabs move. `space` is the saved workspace
name or `null`.

A pane is:

| Field | Meaning |
|-------|---------|
| `id` | Pane id (the value of `POTTERDECK_PANE` inside it). |
| `tab` | Id of the tab that holds it. |
| `cwd` | Current directory of its shell. |
| `alive` | Whether its process is running. |
| `focused` | Whether it has the keyboard focus. |
| `cols`, `rows` | Size of its grid. |
| `ide` | `true` for an IDE-mode editor pane. |
| `running` | Text of the command being run, or `null`. |
| `last_exit` | Exit code of the last finished command, or `null`. |

`running` and `last_exit` come from the shell's command marks (OSC 133), which PotterDeck installs in new `zsh`
panes. Where there are no marks (for example inside `ssh`), both are `null`: they are never guessed.

### Movements

They act on **the calling pane**, with the same rules and errors as the spells.

| Command | Arguments | Spell |
|---------|-----------|-------|
| `split` | `direction`: `right`, `left`, `up`, `down` | `geminio` |
| `close` | none | `evanesco` |
| `tab`   | none | `portus` |
| `focus` | `direction`: a direction, `next` or `prev` | `accio` |
| `space` | `action`: `save`, `open` or `close`; `name` (required for `open`) | `pensieve` |

## Examples

Every example below is run by the test suite.

```jsonl request
{"v":1,"id":1,"cmd":"hello"}
{"v":1,"id":"a","cmd":"tabs"}
{"v":1,"cmd":"panes"}
{"v":1,"cmd":"pane","args":{"id":11}}
{"v":1,"cmd":"split","args":{"direction":"down"}}
{"v":1,"cmd":"focus","args":{"direction":"next"}}
{"v":1,"cmd":"space","args":{"action":"open","name":"work"}}
```

These are refused:

```jsonl error
{"v":2,"cmd":"hello"}
{"v":1,"cmd":"send-text","args":{"text":"ls"}}
{"v":1,"cmd":"split"}
{"v":1,"cmd":"pane","args":{"id":99}}
```

A client in another language only needs a Unix socket. This one uses nothing but the Python standard library:

```python
import os, socket, struct, sys

request = b'{"v":1,"id":1,"cmd":"panes"}'
with socket.socket(socket.AF_UNIX) as s:
    s.connect(os.environ["POTTERDECK_SOCKET"])
    s.sendall(struct.pack(">QIB", int(os.environ["POTTERDECK_PANE"]), 0, 3) + request)
    s.shutdown(socket.SHUT_WR)
    reply = b""
    while chunk := s.recv(65536):
        reply += chunk
sys.stdout.write(reply.decode())
```
