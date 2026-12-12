# Capability doc — tessitura

- **Server:** tessitura 0.1.0 (`ai.qompass/tessitura`)
- **Implementation:** CLI (Rust; `tessitura` binary over the `tessitura-core` library) — **not an MCP server**
- **Protocol era:** 2026-07-28 (the era the card claims; no MCP face exists to speak it)
- **Transport:** none — the card's `stdio` transport claim is not backed (see §6 gap 1)
- **Surface of record:**
  - The installed binaries at `/opt/tessitura/bin/tessitura` and `/opt/tessitura/bin/bab-measure` (built 2026-12-08)
  - The specs at `/opt/tessitura/specs/` (`server.json`, `agent-card.json`, three JSON schemas; generated-from `sourceCommit` `e144e5d`, which is main's tip)
  - This repo's source at main (`e144e5d`)
- **Probe basis: SOURCE-DERIVED — the live probe failed, and the failure is the finding.**
  - A live stdio probe on 2026-12-11 sent `server/discover`, `tools/list`, `prompts/list`, `resources/list`, and `resources/templates/list` (era 2026-07-28 `_meta`) to the card invocation `/opt/tessitura/bin/tessitura`.
  - The process answered nothing on stdout, printed its CLI usage line to stderr, and exited rc=2.
  - Both the card and `server.json` say so in their own prose: "tessitura's surface is a CLI builder, not an MCP stdio server; the card is a discovery record."
  - Every claim below therefore traces to source or specs, named per claim — never to an MCP response, because there is none.
- **Evidence rule:** every claim traces to the probe above, to `/opt/tessitura/specs/`, or to source in this tree — file named where it matters.
- **Scope:** this doc is descriptive and prescriptive only; it changes no code.

---

## Format spec — the fixed section set for every fleet capability doc

- Every fleet MCP server carries one capability doc in its repo's docs, following this exact section set, in this order:
  - **0. Header**
    - Server name, version, registry name, implementation, protocol era, transport
    - The surface of record (installed binary / card / specs) and the date of the probe the doc rests on
    - Example:
    ```markdown
    # Capability doc — tessitura

    - **Server:** tessitura 0.1.0 (`ai.qompass/tessitura`)
    - **Implementation:** CLI (Rust) — not an MCP server
    - **Protocol era:** 2026-07-28 (claimed by the card; no MCP face exists)
    - **Transport:** none (the card's stdio claim is unbacked)
    - **Surface of record:** the installed binary at `/opt/tessitura/bin/tessitura` (probe attempted 2026-12-11; rc=2, usage line — source-derived doc)
    ```
  - **1. Instructions**
    - The server's `instructions` string, drafted to the surveyed pattern (see the fleet instructions survey)
    - First line ≤ 250 chars carrying the key rule (some clients show only the first 250 chars of a deferred server's first line)
    - Call rules paired with skip rules
    - Failure behaviour stated
    - Total ≤ 2,048 chars (the known client truncation ceiling)
    - The doc prints the string verbatim and its two counts
    - Example (excerpt — the string as entered, first and last lines shown):
    ```json
    "instructions": "Drive tessitura only through its pin: validate a foundry spec and verify its sha256 pin before any build work, and never build from an unverified or unpinned spec.\n…\nBuild, census, battery, derive-rig, and springs are named in the README but are not landed in the installed binary; do not invoke them."
    ```
  - **2. Capability declarations**
    - Field by field, alphabetical (completions, experimental, extensions, logging, prompts, resources, tools)
    - Current declaration (from a live discover/probe or the code)
    - Recommended declaration
    - The behaviour that backs it — or why it stays undeclared
    - No recommended declaration without the behaviour that backs it
    - Example (one field, entered as tessitura enters it — nothing, because no discover result exists):
    ```json
    "tools": {}
    ```
    - Example (the field's doc entry):
    ```markdown
    - **Current:** undeclared — no `server/discover` result exists to carry a declaration
    - **Recommended:** stay undeclared until an MCP face exists
    - **Why:** the binary answers a discover frame with its CLI usage line and rc=2; there is no handler a declaration could describe.
    ```
  - **3. Per-tool annotations**
    - A table over *every* tool from a live `tools/list`
    - The four hints (readOnly, destructive, idempotent, openWorld)
    - Current value (or "unset → spec default") and recommended value
    - Each justified by what the tool does in code
    - The meaning of each hint, with its spec citation
    - Example (one row — here the CLI verb that would become the tool, and the profile it would carry):
    ```markdown
    | validate | T | F | T | F | Pin verification then fail-closed spec validation; writes nothing. |
    ```
    ```json
    "annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false }
    ```
  - **4. Completions candidates**
    - Which prompt arguments / resource-template variables should complete, and from which server-held set
    - If no surface exists where completions apply, the doc says so plainly, with the evidence
    - Example (the exchange a candidate would serve, if a prompt surface ever existed):
    ```json
    → { "method": "completion/complete",
        "params": {
          "ref": { "type": "ref/prompt", "name": "build" },
          "argument": { "name": "density", "value": "ca" } } }

    ← { "result": { "completion": {
          "values": ["cage"],
          "total": 1, "hasMore": false } } }
    ```
    - Example (the no-surface verdict, as this doc states it):
    ```markdown
    - **Verdict: none.** There are no prompts and no resource templates — there is not even a process that answers `prompts/list`; the probe exited rc=2 with a usage line.
    ```
  - **5. Structured-output candidates**
    - Which tools should declare `outputSchema` and return `structuredContent` (schema shape sketched for the top candidates)
    - Which stay text, and why
    - Example (one candidate's declaration — the seat gate report, whose JSON shape already exists in `bab_seat`'s report):
    ```json
    "outputSchema": { "type": "object", "properties": { "gates": { "type": "array", "items": { "type": "object", "properties": { "gate": { "type": "string" }, "pass": { "type": "boolean" }, "measured": {} } } } }, "required": ["gates"] }
    ```
  - **6. Gaps summary**
    - The delta between current and recommended, ordered by value
    - The implementation backlog this doc creates
    - Example (one gap entry):
    ```markdown
    - **1. Tessitura is not an MCP server, but its enrolment advertises one.**
      - `server.json` declares a cargo package with a stdio transport; a client wiring from the card spawns a CLI and gets rc=2 on every frame.
      - Fix: an Owner decision — correct the enrolment to a CLI discovery record, or commission an MCP face over `tessitura-core`.
    ```

---

## 1. Instructions

- **Current state: none — and no field exists to carry one.**
  - No `server/discover` or initialize result is ever produced: the probe process exited rc=2 with a usage line on stderr.
  - In source, there is no `get_info`, no `ServerHandler`, and no rmcp dependency anywhere in the tree (`crates/tessitura/src/main.rs` is an argv dispatch over CLI verbs; the workspace `Cargo.toml` carries no MCP crate).
  - The drafted string below is therefore **contingent**: it is the string an MCP face over `tessitura-core` should carry if one is commissioned (gap 1), and until then it is the accurate one-paragraph brief for any agent driving the CLI by hand.
- **Counts:** 1,213 chars total; first line 163 chars.
- **Cite:** [MCP schema — `instructions` on the discover/initialize result](https://modelcontextprotocol.io/specification/2026-07-28/schema)
- **What you enter:**

```json
"instructions": "Drive tessitura only through its pin: validate a foundry spec and verify its sha256 pin before any build work, and never build from an unverified or unpinned spec.\nTessitura is a CLI parametric character builder, not an MCP server: it has no tools/list — call it as /opt/tessitura/bin/tessitura <verb> with a JSON spec, or through the tessitura-core library in code; do not attempt MCP discover, tools/list, or tools/call against it.\nVerbs of record on the installed binary: validate, validate-bab, and validate-bab-head check specs fail-closed; bab-spec writes the neutral bab-spec/1 document; bab-dump, bab-build, bab-landmarks, bab-seat, and oracle-verify produce gated artefacts and reports.\nIf the task is not spec validation or a gated character build, do not call tessitura at all; answer from the working tree or the caller's own pipeline.\nRead every REFUSED line by name and stop: a pin mismatch, a spec defect, or a failed gate is the gate working, not an error to route around — never rewrite a spec's pin to match, and never use --plant controls outside a gate run.\nBuild, census, battery, derive-rig, and springs are named in the README but are not landed in the installed binary; do not invoke them."
```

- **Drafting notes** — each forced by the installed surface, not the README:
  - The README's headline CLI (`build <spec> --pin <sha256>`, `census`, `battery`, `derive-rig`, `springs`) does not exist in the installed binary; its own usage line says those verbs "(build, census, battery, derive-rig, springs land per tranche)". The string names only verbs the installed binary dispatches.
  - The string's first duty is the not-a-server fact itself: a client that believes the card's stdio claim will otherwise loop on rc=2 forever.
  - **DRAFT ONLY** — nothing in this section is entered anywhere; there is no `get_info` to enter it in.

## 2. Capability declarations

- **Source:** the live probe (no discover result exists) and the card/specs prose.
- **Current declarations, as returned:**
  - There is no discover result. The probe returned no JSON at all — rc=2, empty stdout, usage line on stderr.
  - What exists instead is enrolment metadata: `server.json` declares a cargo package (`tessitura` 0.1.0) with `"transport": { "type": "stdio" }`, and the agent card's extension params claim `"interface": "mcp"`, `"transport": "stdio"`, `"protocolEra": "2026-07-28"` — while both files' prose states the surface is a CLI, not an MCP stdio server.
- **Net:**
  - Every capability field below is undeclared in the only sense available: no process speaks the protocol that would declare it.
  - The capability-class gap is not a missing field — it is the enrolment claiming a transport no binary backs (§6 gap 1).

### completions

- **Current:** undeclared (no discover result exists)
- **Recommended:** stay undeclared
- **Why:**
  - No surface exists for completions to attach to: there are no prompts and no resource templates, and no process that could answer `completion/complete` (see §4).
  - Declaring it would promise a handler behind a protocol the binary does not speak.
- **Cite:** [MCP — Completion](https://modelcontextprotocol.io/specification/2026-07-28/server/utilities/completion)
- **What you enter** (only if an MCP face existed — tessitura enters nothing):

```json
"completions": {}
```

### experimental

- **Current:** undeclared (no discover result exists)
- **Recommended:** stay undeclared
- **Why:**
  - The binary offers no experimental, non-standard MCP capability; it offers no MCP capability at all.
  - Its non-standard surface is its CLI verb set and its `tessitura-job/1` / `tessitura-result/1` shim contract (`crates/tessitura-core/src/contract.rs`), neither of which is an MCP experimental capability.
- **Cite:** [MCP schema — `experimental` capability map](https://modelcontextprotocol.io/specification/2026-07-28/schema)
- **What you enter** (tessitura enters nothing):

```json
"experimental": {}
```

### extensions

- **Current:** undeclared in any discover result; the agent card (an A2A-shaped discovery record, not an MCP result) carries one extension entry, `https://qompass.ai/extensions/mcp-interface/v1`, whose own description states the interface claim is a manifest, not an endpoint
- **Recommended:** no MCP extensions declaration; correct the card-side claim under §6 gap 1
- **Why:**
  - No MCP Apps surface exists: no `ui://` resource, no `_meta.ui` link, no `src/app.rs` — the tree has no app module at all.
  - The card extension is discovery metadata for client-config generators; it is not backed by a serving process.
- **Cite:** [MCP — Extensions overview](https://modelcontextprotocol.io/extensions/overview)
- **What you enter** (tessitura enters nothing):

```json
"extensions": { "io.modelcontextprotocol/ui": { "mimeTypes": ["text/html;profile=mcp-app"] } }
```

### logging

- **Current:** undeclared (no discover result exists)
- **Recommended:** stay undeclared
- **Why:**
  - The binary emits no `notifications/message`; its diagnostics go to stderr as plain lines (`REFUSED: …`, usage text) and its exit code carries the verdict (0 / 1 / 2).
  - Logging is also deprecated in the 2026-07-28 era.
- **Cite:** [MCP — Logging](https://modelcontextprotocol.io/specification/2026-07-28/server/utilities/logging)
- **What you enter** (tessitura enters nothing):

```json
"logging": {}
```

### prompts

- **Current:** undeclared (no discover result exists)
- **Recommended:** stay undeclared
- **Why:**
  - The binary defines no prompts; the probe's `prompts/list` frame was never answered — the process had already exited on the first frame.
  - Caller guidance belongs in the §1 string (contingent on an MCP face), not in prompt templates that do not exist.
- **Cite:** [MCP — Prompts](https://modelcontextprotocol.io/specification/2026-07-28/server/prompts)
- **What you enter** (tessitura enters nothing):

```json
"prompts": { "listChanged": false }
```

### resources

- **Current:** undeclared (no discover result exists)
- **Recommended:** stay undeclared
- **Why:**
  - No `list_resources` / `read_resource` handler exists; the probe's `resources/list` and `resources/templates/list` frames were never answered.
  - The server's file-shaped outputs (spec documents, dumps, reports) are CLI file arguments, not MCP resources — conflating them would misdescribe both.
- **Cite:** [MCP — Resources](https://modelcontextprotocol.io/specification/2026-07-28/server/resources)
- **What you enter** (tessitura enters nothing):

```json
"resources": {}
```

### tools

- **Current:** undeclared (no discover result exists)
- **Recommended:** stay undeclared until an MCP face exists
- **Why:**
  - No `tools/list` handler exists. The callable surface is the CLI verb dispatch in `crates/tessitura/src/main.rs` (§3 gives its full installed list and the annotation profile each verb would carry if wrapped).
  - A `tools` declaration today would be a claim about a process that answers argv, not JSON-RPC.
- **Cite:** [MCP — Tools](https://modelcontextprotocol.io/specification/2026-07-28/server/tools)
- **What you enter** (tessitura enters nothing):

```json
"tools": {}
```

## 3. Per-tool annotations

- **Source:** the live `tools/list` — **there is none.** The probe's `tools/list` frame was never answered; the process exited rc=2 on the first frame.
  - The table below therefore covers the full callable surface that does exist — every verb the **installed** binary dispatches (`crates/tessitura/src/main.rs`, harvest-line build of 2026-12-08) — with the annotation profile each verb **would** carry if an MCP face wrapped it 1:1. Current values are "no tool exists" for every row; the values shown are the recommended wrap-time values, justified from what each verb does in code.
  - Main (`e144e5d`) additionally dispatches eight `fieldcheck-*` verbs the installed binary does not (verified live: `fieldcheck-split` against the installed binary returns the usage fallback) — they are listed after the table, not in it, because this doc's surface of record is the installed binary.
- **Cite:** [MCP — Tools (annotations)](https://modelcontextprotocol.io/specification/2026-07-28/server/tools)
- **What you enter — the read profile** (the validators and `oracle-verify`, at wrap time):

```json
"annotations": { "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false }
```

- **What you enter — the artefact-write profile** (the `bab-*` writers, at wrap time):

```json
"annotations": { "readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": false }
```

- **What each hint means** (spec wording, [MCP schema — `ToolAnnotations`](https://modelcontextprotocol.io/specification/2026-07-28/schema)):
  - **`readOnlyHint`** — if true, the tool does not modify its environment.
    - Default when omitted: **false**.
    - Cite: [MCP schema — `ToolAnnotations`](https://modelcontextprotocol.io/specification/2026-07-28/schema)
  - **`destructiveHint`** — if true, the tool may perform destructive updates to its environment; if false, the tool performs only additive updates.
    - Meaningful only when `readOnlyHint` is false.
    - Default when omitted: **true**.
    - Cite: [MCP schema — `ToolAnnotations`](https://modelcontextprotocol.io/specification/2026-07-28/schema)
  - **`idempotentHint`** — if true, calling the tool repeatedly with the same arguments will have no additional effect on its environment.
    - Meaningful only when `readOnlyHint` is false.
    - Default when omitted: **false**.
    - Cite: [MCP schema — `ToolAnnotations`](https://modelcontextprotocol.io/specification/2026-07-28/schema)
  - **`openWorldHint`** — if true, the tool may interact with an "open world" of external entities; if false, the tool's domain of interaction is closed.
    - The schema's own example: the world of a web search tool is open, whereas that of a memory tool is not.
    - Default when omitted: **true**.
    - Cite: [MCP schema — `ToolAnnotations`](https://modelcontextprotocol.io/specification/2026-07-28/schema)
  - **Standing caveat (the schema's own note):** all annotation properties are *hints* — they are not guaranteed to faithfully describe tool behaviour, and clients should never make tool-use decisions based on annotations received from untrusted servers.
    - Cite: [MCP — Tools](https://modelcontextprotocol.io/specification/2026-07-28/server/tools)

### The installed verb surface (recommended wrap-time profiles)

| Verb (would-be tool) | readOnly | destructive | idempotent | openWorld | Justification (from `crates/tessitura/src/main.rs`) |
|---|---|---|---|---|---|
| validate | T | F | T | F | Verifies the `--pin` sha256 before validation, then validates fail-closed; reads one file, writes nothing. A repeat with the same arguments is the same verdict. |
| validate-bab | T | F | T | F | Validation only, against the frozen `bab-spec/1` dialect, including the document's own census pin; writes nothing. |
| validate-bab-head | T | F | T | F | Parses a `bab-head-spec/1` document fail-closed, every defect named; writes nothing. |
| oracle-verify | T | F | T | F | Verifies manifest entries for one host by hash (`OracleManifest::verify_entry`); prints verdicts, writes nothing. |
| version | T | F | T | F | Prints the crate version; nothing else. |
| bab-spec | F | T | T | F | Writes the neutral `bab-spec/1` document to the caller's path with `fs::write` — an existing file at that path is overwritten, so destructive T; the same density profile regenerates byte-identical content, so idempotent T. |
| bab-dump | F | T | T | F | Builds the neutral body and `fs::write`s the measurement dump over any existing file; deterministic from the tables of record (or the planted-perturbation tables under `--perturb`). |
| bab-build | F | T | T | F | Writes the build dump (and optionally a gains file) over existing paths; with `--gains` it applies frozen gains and never reads the census, so the same inputs rebuild identically. |
| bab-landmarks | F | T | T | F | Reads a BABMEAS1 dump and writes the report JSON over any existing file; the report is a pure function of the dump. |
| bab-seat | F | T | T | F | Writes the seat report (and optionally a bones artefact) over existing paths; the report — gates plus census — is a pure function of the head spec, factory spec, density, and `--plant` mode. |

- **openWorld F is correct for every verb:** each interacts only with caller-named local files and server-held tables of record, never with an external or open set of entities.
- **Not in the table, by design:**
  - **`t1-build`** — a hidden eleventh dispatch in `main.rs`, absent from the usage line. It takes a spec and output path positionally and `expect()`-panics on missing arguments (verified live: a bare `t1-build` call panics at `crates/tessitura/src/main.rs:14` instead of refusing with usage). No annotation profile is recommended for it; §6 gap 4 covers it.
  - **The eight `fieldcheck-*` verbs on main** (`fieldcheck-split`, `fieldcheck-report`, `fieldcheck-controls`, `fieldcheck-pilots`, `fieldcheck-eye`, `fieldcheck-mouth`, `fieldcheck-zones`, `fieldcheck-integrated`) — present in main's dispatch and usage line, absent from the installed binary. If the installed build is ever cut from main, they enter this table as the harness verbs they are (reads and report writes over gate evidence), and the divergence in §6 gap 3 closes.
  - **`bab-measure`** — a second installed binary (`/opt/tessitura/bin/bab-measure`, verbs `definition|measure|validate|check`) that appears in neither the card invocation nor `server.json`. It is a separate CLI, not a tessitura verb; §6 gap 6 records it.

## 4. Completions candidates

- **Verdict: none — plainly, with the evidence.**
- **Why:**
  - Completions attach to prompt arguments and resource-template variables.
  - There are no prompts and no resource templates — there is not even a process that answers `prompts/list`; the probe exited rc=2 with a usage line.
  - There is no argument surface a `completion/complete` handler could serve, so the `completions` capability stays undeclared (§2).
- **The near-misses worth recording:**
  - Three CLI argument positions are chosen from small server-held sets, which *look* like completions candidates: `--density` (profiles of record: `cage`, `d22k` — an unknown name is refused by name in `density_sampling`), `--plant` (`z-offset`, `radii`, `no-blend`), and `oracle-verify --host` (host names in the oracle manifest).
  - But completions do not apply to CLI flags or tool arguments — only to prompt arguments and resource-template variables.
  - If an MCP face ever grows a prompt (e.g. a "build" prompt taking a density argument), that argument becomes the first real candidate, completing from the density-profile set of record.
  - Until then: nothing to build.
- **Cite:** [MCP — Completion](https://modelcontextprotocol.io/specification/2026-07-28/server/utilities/completion)
- **What you enter** (the exchange shape, for when a surface exists — tessitura serves none today):

```json
→ { "method": "completion/complete",
    "params": {
      "ref": { "type": "ref/prompt", "name": "build" },
      "argument": { "name": "density", "value": "ca" } } }

← { "result": { "completion": {
      "values": ["cage"],
      "total": 1, "hasMore": false } } }
```

## 5. Structured-output candidates

- **The finding is the CLI analogue of the usual gap:**
  - Tessitura's machine-shaped outputs already exist — as files and stdout lines, under three published JSON schemas (`schemas/bab-spec-1.schema.json`, `schemas/tessitura-job-1.schema.json`, `schemas/tessitura-result-1.schema.json`, mirrored in `/opt/tessitura/specs/`).
  - No `outputSchema` or `structuredContent` exists anywhere, because no tool result exists: the MCP concepts have no carrier until an MCP face is built.
  - The internal contract is already schema-shaped: `tessitura-job/1` goes to the Blender shim and `tessitura-result/1` comes back (`crates/tessitura-core/src/contract.rs`; the shim refuses an unknown op by name and refuses a plan whose sha256 does not match the job's declared pin).
- **Recommendation (contingent on §6 gap 1's MCP-face option):** when verbs are wrapped as tools, declare `outputSchema` from the shapes the verbs already emit — the pinning work is done; only the declaration would be new.
- **Cite:** [MCP — Tools (`outputSchema` / `structuredContent`)](https://modelcontextprotocol.io/specification/2026-07-28/server/tools)

- **Candidate 1 — bab-seat** (the gate report is the verdict callers act on)
  - Shape per the report `bab_seat` already writes (gates array with per-gate pass + measured, plus census).
  - **What you enter:**

```json
"outputSchema": { "type": "object", "properties": { "gates": { "type": "array", "items": { "type": "object", "properties": { "gate": { "type": "string" }, "pass": { "type": "boolean" }, "measured": {} }, "required": ["gate", "pass"] } } }, "required": ["gates"] }
```

- **Candidate 2 — validate / validate-bab / validate-bab-head** (the pin + verdict pair)
  - Today the verdict is a stdout line (`spec OK: <character> (pin <sha256>)`) and the exit code; the structured form is the same two fields.
  - **What you enter:**

```json
"outputSchema": { "type": "object", "properties": { "ok": { "type": "boolean" }, "character": { "type": "string" }, "pin": { "type": "string", "pattern": "^[0-9a-f]{64}$" } }, "required": ["ok", "pin"] }
```

- **Candidate 3 — oracle-verify** (per-entry hash verdicts)
  - Today printed one line per entry (`<oracle> <role> VERIFIED <path>`); the structured form is the same rows.
  - **What you enter:**

```json
"outputSchema": { "type": "object", "properties": { "entries": { "type": "array", "items": { "type": "object", "properties": { "oracle": { "type": "string" }, "role": { "type": "string" }, "status": { "type": "string" }, "path": { "type": "string" } }, "required": ["oracle", "status", "path"] } }, "failed": { "type": "integer" } }, "required": ["entries", "failed"] }
```

- **Candidate 4 — bab-build** (the build receipt)
  - Today printed as prefixed stdout lines (`RUST_BUILDER_HASH`, `RUST_BUILDER_GAINS`, `RUST_BUILDER_COUNTS`, `RUST_BUILDER_GAINS_HASH`); the structured form names the same fields.
  - **What you enter:**

```json
"outputSchema": { "type": "object", "properties": { "content_hash": { "type": "string" }, "gains_hash": { "type": "string" }, "verts": { "type": "integer" }, "faces": { "type": "integer" }, "params": { "type": "integer" } }, "required": ["content_hash", "gains_hash"] }
```

- **What stays text: refusals and usage errors, deliberately.**
  - A refusal is a sentence with a name (`REFUSED: spec defect at …`, `unknown density profile "…"`, `bab-build refused: …`) on stderr, with exit code 1 (refusal) or 2 (usage / I/O) carrying the machine-readable part.
  - That split is already the CLI's contract; forcing refusals into a schema before any MCP face exists would spend schema budget where no client consumes machine shape.

## 6. Gaps summary — the backlog this doc creates, ordered by value

- **1. Tessitura is not an MCP server, but its enrolment advertises one.**
  - `server.json` declares a cargo package with a stdio transport and the agent card claims `"interface": "mcp"` / `"transport": "stdio"` / `"protocolEra": "2026-07-28"`, while both files' prose admits the surface is a CLI.
  - A client or config generator wiring from the structured fields — the fields machines read — spawns `/opt/tessitura/bin/tessitura` and gets rc=2 and a usage line on every frame, forever.
  - Fix (an Owner decision, two honest shapes): either correct the enrolment so the structured fields say what the prose says (a CLI discovery record, no stdio transport claim), or commission an MCP face over `tessitura-core` — the library-first shape (README: "everything the CLI does is a library call first") makes the wrap mechanical, and §§1–5 of this doc are drafted against that option.
  - Until one shape is chosen, every other gap in this section is contingent on it.
- **2. No `instructions`.**
  - Contingent on gap 1's MCP-face option: there is no `get_info` to carry a string.
  - The §1 draft (1,213 chars, first line 163) already encodes the rules a caller most needs — pin-first, the not-a-server fact, the landed verb set, refusal semantics.
  - Fix: set the §1 string in the MCP face's `get_info` when it is built. One string, no surface change.
- **3. The installed binary, main, and the README describe three different verb sets.**
  - Installed (2026-12-08): 10 named verbs + hidden `t1-build`; its usage line says `build`, `census`, `battery`, `derive-rig`, `springs` "land per tranche" — yet the README presents exactly those verbs as the CLI a human drives today.
  - Main (`e144e5d`, the specs' own `sourceCommit`): the same 10 verbs plus eight `fieldcheck-*` verbs the installed binary answers with the usage fallback (verified live on `fieldcheck-split`).
  - Fix: cut an installed build from main (closing the fieldcheck divergence), and reword the README's CLI paragraph to the landed set until the tranche verbs land. No code change is needed for either.
- **4. Hidden `t1-build` panics instead of refusing.**
  - The verb is absent from the usage line, takes positional arguments with `expect()`, and panics on a bare call (verified live, panic at `crates/tessitura/src/main.rs:14`) — the one place the CLI breaks its own fail-closed, refuse-by-name discipline.
  - Fix: either document it in the usage line with named argument refusals like every other verb, or remove the dispatch.
- **5. No declared output shape on any verb, though three schemas already exist.**
  - `bab-spec-1`, `tessitura-job/1`, and `tessitura-result/1` are published as schema files, but no verb declares which shape it emits; report and receipt outputs (bab-seat, bab-landmarks, bab-build) are structured JSON / prefixed lines with no schema at all.
  - Fix: at wrap time, declare the §5 `outputSchema` set; before any wrap, the cheaper half is a schema file for the seat report, the artefact with gate consumers.
- **6. `bab-measure` is installed but enrolled nowhere.**
  - `/opt/tessitura/bin/bab-measure` (verbs `definition|measure|validate|check`) sits beside the main binary, but the card invocation and `server.json` name only `tessitura`.
  - A discoverer working from the card cannot know it exists.
  - Fix: name it in the enrolment (under whichever shape gap 1 takes) or record why it is deliberately unenrolled.
- **Everything else probed needs no work:**
  - The pin discipline (verify before any build work, refusals named, exit codes 0/1/2 used consistently)
  - The job/result shim contract and its three published schemas
  - The absence of completions and prompts — honest, because no surface exists for either
