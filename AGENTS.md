# Standalone mod development

Read README.md, DEVELOPMENT.md, DISTRIBUTION.json and dependencies.lock.json.
This folder owns source, recipes, tests, dependency snapshots and export lists.
No sibling mod, personal path, installed game/emulator or parent history is a
build dependency. Use build.sh and copied inputs from build.local.json; fetch
only explicitly. Validate dependency/input fingerprints and preserve originals.

Comments state the current contract: native offsets/units, data flow, lifetimes,
ownership and unsafe caller rules. Run IDs, run narratives and refuted
approaches stay out of source. DEVELOPMENT.md holds current state and a short
Do not list, never run logs; EVIDENCE.json and Git keep the record. Preserve NZCVQ and
all live state; audit GE and never require APSR_g/APSR_nzcvqg writes. Keep
native ownership/rollback.
Use Forge facilities before private substitutes; document any verified gap.

Hooks take no locks and do no file I/O. They use the atomics and mailboxes in
`src/native.rs`; `forge_onUpdate` owns the list and the file.

Settings use closed compact unframed Plugin UI tree rows, stable IDs and paired
TreePop. Primary-only INI on the counted mount; never create/read/recover/delete
`_backup` configs. Keep session state on errors.

Runtime changes require new versions. DISTRIBUTION.json is authoritative.
Ready ZIPs contain only README.md beside the named runtime folder. Keep HTML,
notices, manifests and checksums outside ZIPs. Use PurplefinNeptuna for
project-owned copyright; preserve upstream holders and legal text.
Static/host/build results are separate from exact binary gameplay acceptance.
Commit validated work locally; never install, activate, launch, edit saves,
publish or push implicitly.

Target upstream Forge 1.5.1, native ARM32 Hook 24 and the actual 70-byte metadata
record. Tester steps belong in TESTING.md, never in README.md.
