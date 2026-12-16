# Security

If you find a vulnerability, **do not open a public issue**. Use GitHub's private reporting: the **Security → Report a vulnerability** tab of this repository.

Include what happens, how to reproduce it, and the commit (`git rev-parse HEAD`) or the published version. This is a personal project: reports are answered as soon as possible, with no guaranteed timelines.

## What matters most

- The private Unix socket used by the spells (directory permissions and who can write to it).
- The Fresh download (pinned version and SHA-256) and, once it exists, the PotterDeck self-update.
- What a terminal program can trigger with escape sequences (clipboard, OSC 8 links, notifications).

## Supported versions

Only the latest published version is supported.
