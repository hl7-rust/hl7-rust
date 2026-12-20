# CLAUDE.md

See [AGENTS.md](AGENTS.md) — that file holds the canonical agent
instructions for this workspace (layout, conventions, local CI tiers,
and how spec-affecting changes flow through `spec/`). Keeping the
guidance in one file avoids the two drifting apart.

Workspace-wide policy lives under [`spec/`](spec/); each crate's own
normative behavior is in `<crate>/spec/index.md`. Agent Skills live at
[`hl7-skill/SKILL.md`](hl7-skill/SKILL.md) (end users) and
[`hl7-rust-maintainer-skill/SKILL.md`](hl7-rust-maintainer-skill/SKILL.md)
(maintainers).
