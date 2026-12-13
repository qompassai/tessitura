# CLAUDE.md — tessitura

Read `AGENTS.md` first: it is the primary instruction file for this
repo. Do not assume another instruction file was auto-loaded. If
anything here conflicts with `AGENTS.md`, surface the conflict
instead of silently weakening the repo rules in `AGENTS.md`.

## Claude Code notes

- Skills discovery: `.claude/skills/` if present. The evidence pack
  for this repo lists no skills entries, so do not assume a skill
  exists until you have checked that directory.
- Memory: repo memory, if present, lives under `.agents/memory/`.
- Verification: prefer the gates the README names — the CLI's
  `census` and `battery` commands and the pin verification on
  `build <spec> --pin <sha256>` — over ad-hoc checks, because the
  clean-room claim rests on gate verdicts in `docs/DESIGN.md`.
- Keep the core/binary split: geometry and gate logic belong in
  `tessitura-core` (no Blender, no subprocess); the CLI orchestrates.
