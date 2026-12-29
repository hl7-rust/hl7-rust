# Publishing the website.
#
# https://hl7-rust.github.io is an *organization* GitHub Pages site, which
# GitHub only ever serves from a repository named `hl7-rust.github.io`. So the
# site cannot be published from this workspace directly, even though
# `hl7-rust.github.io/` here is where its source belongs.
#
# `make publish` closes that gap: it splits that directory out of this
# workspace's history and pushes the result to the `hl7-rust.github.io`
# repository, where that directory's own `.github/workflows/deploy.yml` —
# arriving at the repository root — builds it and deploys it to Pages.
#
# Building and testing the crates is cargo's job; helper targets at the end
# invoke the workspace's own verification scripts (`bin/*`):
#
#     cargo build       cargo test       cargo build -p hl7-core

WEBSITE_PREFIX := hl7-rust.github.io
WEBSITE_REMOTE := website
WEBSITE_URL    := git@github.com:hl7-rust/hl7-rust.github.io.git
WEBSITE_BRANCH := main

# Same destination, a second name: spec/monorepo-github-pages/index.md names
# this the family's shared convention for the sibling repos in this posture
# (er7-rust, fhir-rust, snomed-rust, openehr-rust), so `make github-pages`
# exists there too, pointed at each repo's own <name>.github.io. Kept as its
# own remote name rather than reusing $(WEBSITE_REMOTE) so a clone that only
# knows the family convention (`git remote -v` showing `github-pages`, not
# `website`) still finds the right command.
GITHUB_PAGES_REMOTE := github-pages

.DEFAULT_GOAL := help
.PHONY: help publish website-remote github-pages github-pages-remote

help:
	@echo 'make smoke                               Run cheap-first fail-fast local CI smoke gate'
	@echo 'make test-changed                        Run local CI only for changed crates/docs/site'
	@echo 'make ci-fast                             Run full local clippy, nextest, doctests, rustdoc'
	@echo 'make test-ci-local                       Run self-tests for local CI scripts and hooks'
	@echo 'make install-hooks                       Configure git core.hooksPath to .githooks'
	@echo 'make publish                             Push $(WEBSITE_PREFIX)/ to $(WEBSITE_URL), forced'
	@echo 'make github-pages                        The same push, via git subtree push, not forced'
	@echo 'make ci-minimum-supported-rust-version   Run workspace MSRV (1.99) and N-1 checks'
	@echo 'make test-coverage                       Run 100% distinct line coverage gate'
	@echo 'make test-mutants                        Run cargo-mutants across workspace crates'
	@echo 'make test-benchmarks                     Run Criterion benchmarks across workspace'
	@echo 'make container-check                     Check Containerfile policy and run offline self-tests'
	@echo 'make container-build                     Build FROM scratch OCI image via rootless Podman'
	@echo 'make container-test                      Run hardened smoke tests on the OCI image'
	@echo 'make container-scan                      Scan OCI archive and SBOM with Trivy (non-GCR DB)'
	@echo 'make container-independence              Run 4-step Docker/Google independence test'
	@echo 'make apt-check                           Check Debian APT metadata, signatures, and self-tests'

# Add the remote if this clone does not have it yet, so a fresh clone can
# publish without a separate setup step.
website-remote:
	@git remote get-url $(WEBSITE_REMOTE) >/dev/null 2>&1 \
	  || git remote add $(WEBSITE_REMOTE) $(WEBSITE_URL)

github-pages-remote:
	@git remote get-url $(GITHUB_PAGES_REMOTE) >/dev/null 2>&1 \
	  || git remote add $(GITHUB_PAGES_REMOTE) $(WEBSITE_URL)

# The push is forced because the two histories are unrelated: the website
# repository grew on its own before this directory existed, and its history
# before that point is kept on its `archive/standalone` branch. Forcing is
# also what makes a rewrite of this workspace's history publishable at all.
# The cost is that a commit made directly in the website repository is
# overwritten rather than reported — so do not make one.
publish: website-remote
	git push $(WEBSITE_REMOTE) \
	  "$$(git subtree split --prefix=$(WEBSITE_PREFIX))":refs/heads/$(WEBSITE_BRANCH) \
	  --force

# `git subtree push` is `split` plus a plain (non-forced) push in one step,
# reusing its own cached split mapping so a second run only ships what
# changed since the last one. It only fast-forwards, which after the first,
# force-pushed `publish` is normally true here too — subtree split extends
# its own prior rewritten history, and nothing else ever commits to the far
# branch (see the `publish` comment above) — but unlike `publish`, it
# refuses outright rather than silently overwriting if that ever stops
# being true, so prefer this once a repository's history is established.
#
# The command itself lives in bin/make-github-pages (a POSIX shell script,
# not inlined here) — the same three-argument script is the version of this
# target the sibling repos in the family run too, each with its own prefix.
github-pages: github-pages-remote
	bin/make-github-pages $(WEBSITE_PREFIX) $(GITHUB_PAGES_REMOTE) $(WEBSITE_BRANCH)

# Check and test on the minimum supported Rust version (N-2) and on N-1.
.PHONY: ci-minimum-supported-rust-version
ci-minimum-supported-rust-version:
	bin/make-ci-minimum-supported-rust-version

# Enforce the workspace coverage floor with cargo-llvm-cov.
.PHONY: test-coverage
test-coverage:
	bin/test-coverage

# Mutation-test every crate with cargo-mutants (spec/mutation-testing).
.PHONY: test-mutants
test-mutants:
	bin/test-mutants

# Run every criterion benchmark in the workspace.
.PHONY: test-benchmarks
test-benchmarks:
	bin/test-benchmarks

# Fast, tiered local CI and git-hook helpers (spec/tests/optimizations/index.md).
.PHONY: smoke test-changed ci-fast test-ci-local install-hooks
smoke:
	bin/ci-local --smoke

test-changed:
	bin/ci-local --changed

ci-fast:
	bin/ci-local --fast

test-ci-local:
	bin/test-ci-local

install-hooks:
	bin/install-hooks

# Rootless Podman OCI container helpers (spec/containerization-with-podman/index.md).
.PHONY: container-check container-build container-test container-scan container-independence
container-check:
	bin/check-container

container-build:
	bin/container build

container-test:
	bin/container test

container-scan:
	bin/container scan

container-independence:
	bin/container test-independence

# Debian APT repository and cargo-dist-apt self-tests (spec/debian-apt-package/index.md).
.PHONY: apt-check
apt-check:
	bin/check-apt
	bin/apt-selftest
