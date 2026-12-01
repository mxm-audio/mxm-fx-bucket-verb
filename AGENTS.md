# AGENTS.md — mxm-fx-bucket-verb

DOX rail for this repository. Project-wide instructions, durable workflow rules, and the
top-level Child DOX Index.

---

# DOX framework

- DOX is a highly performant AGENTS.md hierarchy installed here
- Agents must follow DOX instructions across any edits

## Core Contract

- AGENTS.md files are binding work contracts for their subtrees
- Work products, source materials, instructions, records, assets, and durable docs must stay
  understandable from the nearest applicable AGENTS.md plus every parent AGENTS.md above it

## Read Before Editing

1. Read the root AGENTS.md
2. Identify every file or folder you expect to touch
3. Walk from the repository root to each target path
4. Read every AGENTS.md found along each route
5. If a parent AGENTS.md lists a child AGENTS.md whose scope contains the path, read that child and
   continue from there
6. Use the nearest AGENTS.md as the local contract and parent docs for repo-wide rules
7. If docs conflict, the closer doc controls local work details, but no child doc may weaken DOX

Do not rely on memory. Re-read the applicable DOX chain in the current session before editing.

## Update After Editing

Every meaningful change requires a DOX pass before the task is done.

Update the closest owning AGENTS.md when a change affects:

- purpose, scope, ownership, or responsibilities
- durable structure, contracts, workflows, or operating rules
- required inputs, outputs, permissions, constraints, side effects, or artifacts
- user preferences about behavior, communication, process, organization, or quality
- AGENTS.md creation, deletion, move, rename, or index contents

Update parent docs when parent-level structure, ownership, workflow, or child index changes. Update
child docs when parent changes alter local rules. Correct stale or contradictory text immediately, and move its history to `NOTES.md` rather than deleting it; a discarded idea or replaced design is deleted outright, not archived: git keeps it (the owner, 2026-10-08).
Small edits that do not change behavior or contracts may leave docs unchanged, but the DOX pass
still must happen.

## Hierarchy

- Root AGENTS.md is the DOX rail
- Child AGENTS.md files own domain-specific instructions and their own Child DOX Index
- Each parent explains what its direct children cover and what stays owned by the parent
- The closer a doc is to the work, the more specific and practical it must be

## Child Doc Shape

- Create a child AGENTS.md when a folder becomes a durable boundary with its own purpose, rules,
  responsibilities, workflow, materials, or quality standards
- Work Guidance must reflect current project standards or user instructions; leave it empty if
  there are none yet
- Verification must reflect an existing check; leave it empty until one exists

Default section order: Purpose · Ownership · Local Contracts · Work Guidance · Verification ·
Child DOX Index

## Style

- Keep docs concise, current, and operational
- Document stable contracts, not diary entries
- **A value the code holds is named, not copied** (the owner, 2026-09-24: *"Why are you writing the
  opening pages size in such detail. Is that not already described in the code?"*). A size a test
  derives — an opening size, a minimum, a card floor — or a constant the code declares is stated in
  DOX as its rule, its constant and the test that holds it, never its number: a copied number goes
  stale the day the code moves. Two exceptions: the design system states its own tokens and
  rules, because it is the normative source the code implements; and a plan's revision history
  records what was measured when — a dated record, not the current value
- Put broad rules in parent docs and concrete details in child docs
- Prefer direct bullets with explicit names
- Do not duplicate rules across many files unless each scope needs a local version
- Keep AGENTS.md current: correct a stale note and move its history to `NOTES.md` instead of explaining it here;
  a discarded idea is deleted, never kept as history
- Trim obvious statements, repeated rules, misplaced detail, and warnings for risks that no longer
  exist

## Closeout

1. Re-check changed paths against the DOX chain
2. Update nearest owning docs and any affected parents or children
3. Refresh every affected Child DOX Index
4. Correct stale or contradictory text; move the reasoning still in force to `NOTES.md`, and delete a
   discarded idea outright
5. Run existing verification when relevant
6. Report any docs intentionally left unchanged and why

---

---

# Purpose

**mxm-fx-bucket-verb** is an MXM effect: an experimental stereo reverb made of two bucket brigade
lines. Each line is one of mxm-bucket-delay's chips, clocked at a locked ratio to the other; each
chip's six taps are individual delays on their own faders; and the two lines are joined through an
orthogonal matrix whose Couple runs from two separate feedback delays to one room. Every idea that
makes the room is a control, so the user can walk from one echo to a joined room and on into the
metallic and the warbling; two LFOs reach its continuous controls through the collection's shared
modulation, a tap motion moves each of the twelve taps on a sequence of its own, and chip allpasses
diffuse each line's input and its loop.

It is one of the MXM products, each in its own repository under
[github.com/mxm-audio](https://github.com/mxm-audio), built on the MIT-licensed
[mxm-kit](https://github.com/mxm-audio/mxm-kit). **Public since 2026-11-28** (the owner: "push it
and make it a public part of the collection"), after version 1.0, and **out to the beta testers since
2026-12-01** (the owner: "yes") through MXM Portal: 0.1.0, then 0.1.1 the same day, Room whole on a
laptop's screen. The plan is ops'
`plans/plan-mxm-fx-bucket-verb.md`, which is private; this repository holds the brief and the product.

Reference-quality open source: clarity beats cleverness, and every nontrivial algorithm names the
technique or paper it comes from.

# Ownership

Root owns `Cargo.toml`, `Cargo.lock`, `LICENSE`, `NOTICE.md`, `TRADEMARKS.md`, `README.md`,
`CONTRIBUTING.md`, `.cargo/`, `.github/`, `bundler.toml`, `test-bundles.txt`, `xtask/`, `docs/` and
`tools/`. Each folder with an `AGENTS.md` owns its contents; the index is below.

- **`docs/briefs/mxm-fx-bucket-verb.md` is the gating document** for the plugin and its editor
  (design system §14): its parameters, ids, ranges, Init, presets and control map. Implement it, do not
  re-decide it; approved by the owner (2026-11-25).

- **Where it stands** (2026-12-01, in the beta): P1 passed, P2's brief approved, P3 built (the DSP crate complete,
  its verification in `tests/verification.rs`), P4 built (the CLAP and VST3 shell, its host tests
  through MXM Player), P5 built (the editor: four cards and the room display), P6 the bank's tests
  and renders, P7 built (the brief's §12, approved: two LFOs on
  mxm-kit's standard LFO and the shared routing, the tap motion; the owner played it in newDAWn), P8's fifty presets,
  diffuse first, P9 built (the brief's §13, approved: Diffusion and Density, chip allpasses at the
  input and in the loop; the owner played it: "It works"), P10 the fifty re-tuned with them, the rooms and the
  chips' own spaces then raised to the onset target (2026-12-01: "raise diffusion"); 0.1.0 out to
  the beta testers from `1bcf488` (MXM Portal's index 27), the platform check passing on Linux,
  Windows and macOS. Next, the owner's call: four lines, for density.
- **Dependencies follow each repository's `main`, and `Cargo.lock` pins the exact commit.** The kit
  and MXM Player from their `main`, nice-plug, egui-baseview and nice-plug-egui from their MXM
  forks (`[patch.crates-io]`). The movement is the kit's: `mxm-lfo` the LFOs, `mxm-modulation` and
  `mxm-modulation-params` the routes. The two lines and the ten diffusers are **mxm-bucket-delay's device, as it is**
  (`mxm-bucket-delay-dsp`), so a change there changes this room too; its `test-hooks` feature (a
  noiseless twin) is taken through `[dev-dependencies]` alone.
- **Two tiers of tests.** The fast tier builds the DSP crate and the plugin only, the loop for a
  change. `plugins/mxm-fx-bucket-verb/host-tests` loads the release bundle through MXM Player: a
  separate package, so the fast tier never builds the player.
- `tools/` holds the listening page's driver (`make_page.py`) and the measuring scripts
  (`echo_density.py` and its check `test_echo_density.py`, `diffusion_estimate.py`,
  `fit_density_decay.py`); their data goes to `tools/data/`, which git ignores.

## Windows, Linux and macOS — all three, always

**An absolute requirement.** Everything here runs on all three; a change that works on one and breaks
another is a broken change. CI builds and tests on all three, only when started by hand (the owner,
2026-10-07). Work and checks are on Linux; the other platforms are checked later, together.

## MSRV is per crate

| Crate | MSRV | Why |
|---|---|---|
| `crates/mxm-fx-bucket-verb-dsp` | **1.87** | Its runtime dependencies are `mxm-bucket-delay-dsp` (1.87), `mxm-dsp`, `mxm-lfo` and `mxm-modulation` (1.87); no GUI floor |
| `plugins/mxm-fx-bucket-verb` | **1.95** | Its editor pulls in egui; depends on `mxm-fx-bucket-verb-dsp`, which stays at 1.87 |

## Licensing

**GPL-3.0-or-later** (`LICENSE`). `NOTICE.md` lists the third-party code in its builds. The MXM name
and logo are not covered by the licence: see `TRADEMARKS.md`. Check the licence before porting any
algorithm, and record source and licence in a comment at the top of the file.

## Research citations

A citation written `` `research:<path>` `` names a page in MXM's private research repository. It is
plain text in a code span, never a link, and nothing here depends on it at build or test time.
Facts, numbers, our own measurements and short quotations cross into this repository; third-party
files, images and verbatim text never do.

# Verification

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test                                   # the fast tier: the DSP crate and the plugin
cargo xtask bundle mxm-fx-bucket-verb --release
clap-validator validate "$CARGO_TARGET_DIR/bundled/mxm-fx-bucket-verb.clap"
cargo xtask fetch                            # plugins from other repositories its tests load
cargo test -p mxm-fx-bucket-verb-host-tests  # the slow tier: through MXM Player
```

On Linux, builds go under `MXM_BUILD_ROOT` (`$MXM_BUILD_ROOT/effects/mxm-fx-bucket-verb/target`).

# Child DOX Index

| Doc | Scope |
|---|---|
| [`crates/mxm-fx-bucket-verb-dsp/AGENTS.md`](crates/mxm-fx-bucket-verb-dsp/AGENTS.md) | The room: two of the delay's lines, the clocks, the matrix, the decay law, the taps, the movement (the LFOs' routes and the tap motion), the diffusion, and the examples |
| [`plugins/AGENTS.md`](plugins/AGENTS.md) | Shared plugin conventions: nice-plug, the init patch, presets, `process()` rules, the editor contract, and installing a bundle in a DAW |
| [`plugins/mxm-fx-bucket-verb/AGENTS.md`](plugins/mxm-fx-bucket-verb/AGENTS.md) | Identity, the brief's thirty-two parameters, §12's fifty for the movement and §13's ten for the diffusion, the room's targets and activity, layouts, presets, telemetry, the editor and the host tests |
