# Rootless Podman OCI image for the `hl7` CLI (`hl7-cli`).
#
# Follows spec/containerization-with-podman/index.md:
# - Uses only non-Docker, non-Google sources pinned by SHA-256 digest.
# - Builds a fully static musl executable verified with `readelf`.
# - Ships a `FROM scratch` runtime with no shell, compiler, or package manager.
# - Runs as explicit non-root UID:GID 65532:65532 with an exec-form entrypoint.
#
# Builder base: quay.io/almalinuxorg/10-minimal 10.1 (multi-arch manifest list:
# amd64, arm64, ppc64le, s390x; GPG-signed RPM packages; Trivy [alma] scanner support).
# Override BUILDER_BASE with a locally cached toolchain image during `--network=none`
# offline rebuilds (`bin/container build --offline`).
ARG BUILDER_BASE=toolchain

FROM quay.io/almalinuxorg/10-minimal:10.1@sha256:4bd49a0d1882d84e9f5009e67d235cbfd8da473c4285c2fc833a440a28409633 AS toolchain

ARG TARGETARCH
ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

# Pinned Rust toolchain (matches rust-toolchain.toml) and rustup-init 1.29.4 SHA-256 digests.
ARG RUST_VERSION=1.100.1
ARG RUSTUP_VERSION=1.29.4
ARG RUSTUP_SHA256_X86_64=dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13
ARG RUSTUP_SHA256_AARCH64=62688ed6e38d7331725d3d7d6029811188350be85d74f07f6edf22929a8a9125

RUN set -eux; \
    if grep -rnE '^[[:space:]]*gpgcheck[[:space:]]*=[[:space:]]*0' /etc/yum.repos.d/; then \
        echo "error: RPM repo has gpgcheck=0" >&2; \
        exit 1; \
    fi; \
    microdnf install -y ca-certificates gcc binutils tzdata; \
    if ! command -v curl >/dev/null 2>&1; then \
        microdnf install -y curl-minimal; \
    fi; \
    microdnf clean all; \
    arch="${TARGETARCH:-$(uname -m)}"; \
    case "$arch" in \
        amd64|x86_64) \
            gnu_target="x86_64-unknown-linux-gnu"; \
            musl_target="x86_64-unknown-linux-musl"; \
            rustup_sha="$RUSTUP_SHA256_X86_64" \
            ;; \
        arm64|aarch64) \
            gnu_target="aarch64-unknown-linux-gnu"; \
            musl_target="aarch64-unknown-linux-musl"; \
            rustup_sha="$RUSTUP_SHA256_AARCH64" \
            ;; \
        *) \
            echo "unsupported architecture: $arch" >&2; \
            exit 1 \
            ;; \
    esac; \
    curl -fsSL "https://static.rust-lang.org/rustup/archive/${RUSTUP_VERSION}/${gnu_target}/rustup-init" -o /tmp/rustup-init; \
    printf '%s  /tmp/rustup-init\n' "$rustup_sha" | sha256sum -c -; \
    chmod 0755 /tmp/rustup-init; \
    /tmp/rustup-init -y --no-modify-path --profile minimal --default-toolchain "${RUST_VERSION}" --target "${musl_target}"; \
    rm -f /tmp/rustup-init; \
    rustc --version; \
    cargo --version

FROM ${BUILDER_BASE} AS builder

ARG TARGETARCH
ARG CARGO_OFFLINE=false
ARG RUST_VERSION=1.100.1
ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    RUSTUP_TOOLCHAIN=${RUST_VERSION} \
    PATH=/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

WORKDIR /src
COPY . /src

# Build static musl binary, verify no PT_INTERP / DT_NEEDED via readelf,
# stage minimal rootfs (binary, CA bundle, zoneinfo, passwd/group, nsswitch, license, SBOM, /tmp).
RUN set -eux; \
    arch="${TARGETARCH:-$(uname -m)}"; \
    case "$arch" in \
        amd64|x86_64) musl_target="x86_64-unknown-linux-musl" ;; \
        arm64|aarch64) musl_target="aarch64-unknown-linux-musl" ;; \
        *) echo "unsupported architecture: $arch" >&2; exit 1 ;; \
    esac; \
    cargo_args="--locked"; \
    if [ "$CARGO_OFFLINE" = "true" ]; then \
        if [ -f /src/.container-vendor/config.toml ]; then \
            cargo_args="--offline --locked --config /src/.container-vendor/config.toml"; \
        else \
            cargo_args="--offline --locked"; \
        fi; \
    fi; \
    RUSTFLAGS="-C target-feature=+crt-static --remap-path-prefix=/src=." \
        cargo build $cargo_args --release -p hl7-cli --target "${musl_target}"; \
    bin="/src/target/${musl_target}/release/hl7"; \
    if readelf -l "$bin" | grep -q 'INTERP'; then \
        echo "error: binary is dynamically linked (PT_INTERP present)" >&2; \
        exit 1; \
    fi; \
    if readelf -d "$bin" | grep -q 'NEEDED'; then \
        echo "error: binary has dynamic library dependencies (DT_NEEDED present)" >&2; \
        exit 1; \
    fi; \
    "$bin" --version; \
    mkdir -p /rootfs/usr/bin \
             /rootfs/etc/ssl/certs \
             /rootfs/usr/share/zoneinfo \
             /rootfs/usr/share/licenses/hl7 \
             /rootfs/usr/share/sbom \
             /rootfs/tmp; \
    chmod 1777 /rootfs/tmp; \
    install -m 0555 "$bin" /rootfs/usr/bin/hl7; \
    ca_src=""; \
    for candidate in /etc/pki/tls/certs/ca-bundle.crt /etc/ssl/certs/ca-bundle.crt /etc/ssl/certs/ca-certificates.crt; do \
        if [ -f "$candidate" ]; then ca_src="$candidate"; break; fi; \
    done; \
    test -n "$ca_src"; \
    cp -L "$ca_src" /rootfs/etc/ssl/certs/ca-certificates.crt; \
    chmod 0444 /rootfs/etc/ssl/certs/ca-certificates.crt; \
    cp -a /usr/share/zoneinfo/. /rootfs/usr/share/zoneinfo/; \
    printf 'hl7:x:65532:65532:hl7 non-root user:/nonexistent:/sbin/nologin\n' > /rootfs/etc/passwd; \
    printf 'hl7:x:65532:\n' > /rootfs/etc/group; \
    printf 'hosts: files dns\n' > /rootfs/etc/nsswitch.conf; \
    chmod 0444 /rootfs/etc/passwd /rootfs/etc/group /rootfs/etc/nsswitch.conf; \
    install -m 0444 /src/LICENSE.md /rootfs/usr/share/licenses/hl7/LICENSE.md; \
    os_ver="$(. /etc/os-release && printf '%s' "$VERSION_ID")"; \
    hl7_ver="$("$bin" --version | awk '{print $2}')"; \
    rpm -q --qf '%{NAME}\t%{EPOCHNUM}\t%{VERSION}\t%{RELEASE}\t%{ARCH}\n' ca-certificates tzdata > /tmp/os-pkgs.tsv; \
    cargo tree $cargo_args -p hl7-cli --prefix none > /tmp/cargo-tree.txt; \
    awk -F' ' '{v=$2; sub(/^v/, "", v); print $1 "\t" v}' /tmp/cargo-tree.txt \
        | LC_ALL=C sort -u > /tmp/cargo-pkgs.tsv; \
    rm -f /tmp/cargo-tree.txt; \
    awk -v os_ver="$os_ver" -v hl7_ver="$hl7_ver" ' \
        function esc(s) { gsub(/\\/, "\\\\", s); gsub(/"/, "\\\"", s); return s } \
        BEGIN { \
            print "{"; \
            print "  \"bomFormat\": \"CycloneDX\","; \
            print "  \"specVersion\": \"1.5\","; \
            print "  \"version\": 1,"; \
            print "  \"metadata\": {"; \
            print "    \"component\": {"; \
            print "      \"type\": \"container\","; \
            print "      \"name\": \"hl7\","; \
            print "      \"version\": \"" esc(hl7_ver) "\""; \
            print "    }"; \
            print "  },"; \
            print "  \"components\": ["; \
            printf "    {\"type\": \"operating-system\", \"name\": \"alma\", \"version\": \"%s\"}", esc(os_ver); \
        } \
        FILENAME == "/tmp/os-pkgs.tsv" && NF >= 5 { \
            name=$1; epoch=$2; ver=$3; rel=$4; arch=$5; \
            ev=ver "-" rel; \
            purl="pkg:rpm/alma/" name "@" ev "?arch=" arch; \
            if (epoch != "" && epoch != "0") purl=purl "&epoch=" epoch; \
            purl=purl "&distro=alma-" os_ver; \
            printf ",\n    {\"type\": \"library\", \"name\": \"%s\", \"version\": \"%s\", \"purl\": \"%s\"}", esc(name), esc(ev), esc(purl); \
        } \
        FILENAME == "/tmp/cargo-pkgs.tsv" && NF >= 2 { \
            name=$1; ver=$2; \
            purl="pkg:cargo/" name "@" ver; \
            printf ",\n    {\"type\": \"library\", \"name\": \"%s\", \"version\": \"%s\", \"purl\": \"%s\"}", esc(name), esc(ver), esc(purl); \
        } \
        END { \
            print ""; \
            print "  ]"; \
            print "}"; \
        }' /tmp/os-pkgs.tsv /tmp/cargo-pkgs.tsv > /rootfs/usr/share/sbom/hl7.cdx.json; \
    chmod 0444 /rootfs/usr/share/sbom/hl7.cdx.json; \
    rm -f /tmp/os-pkgs.tsv /tmp/cargo-pkgs.tsv

FROM scratch AS runtime

LABEL org.opencontainers.image.title="hl7" \
      org.opencontainers.image.description="HL7® v2 command-line tool (hl7-cli) built as a static musl binary in a scratch OCI image." \
      org.opencontainers.image.source="https://github.com/hl7-rust/hl7-rust" \
      org.opencontainers.image.licenses="MIT OR Apache-2.0 OR BSD-3-Clause OR GPL-2.0-only OR GPL-3.0-only OR OGL-UK-3.0 OR CC-BY-SA-4.0"

COPY --from=builder /rootfs/ /

USER 65532:65532
ENTRYPOINT ["/usr/bin/hl7"]
CMD ["--help"]
