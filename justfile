# Amalgam — just frontend over the mise task runner.
#
# Policy: mise owns the toolchain and every task body.  This justfile is only
# the ergonomic front door (`just test`, `just demo`, `just check`).  Nothing
# here reimplements a task; each recipe delegates to `mise run <task>` so the
# two managers can never drift apart.  Without `just` installed, every command
# below also works directly as `mise run <task>`.

set shell := ["bash", "-uc"]

# Default: show what is available.
default:
    @just --list

# Host logic suites (fusion, forge, SMP, foreign grafts).
test:
    mise run test

# Format audit + full build + all host tests.
check:
    mise run check

# Build the library and the host-demo binary.
build:
    mise run build

# Run the one-command forge demo (personalities -> manifest -> SMP topology).
demo:
    mise run demo

# Full green gate before a release.
release-gate: check test demo
    @echo "release gate: PASS"

# Clean every build tree.
clean:
    mise run clean
