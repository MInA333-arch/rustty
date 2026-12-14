# Gentoo overlay for Rustty

This repository can be used directly as a small Gentoo overlay. It provides:

- `x11-terms/rustty/rustty-0.1.0.ebuild` — release ebuild pinned to the `v0.1.0` tag.
- `x11-terms/rustty/rustty-9999.ebuild` — live ebuild tracking the `main` branch.
- `x11-terms/rustty/metadata.xml` — package metadata.

## Using the repository as an overlay

Point Portage at your local checkout:

```sh
mkdir -p /etc/portage/repos.conf
cat > /etc/portage/repos.conf/rustty.conf <<'EOF'
[rustty]
location = /home/mina/Проекти/Rustty
auto-sync = no
EOF
```

Then install the release version:

```sh
emerge --sync rustty
emerge -av x11-terms/rustty
```

Or install the live version:

```sh
emerge -av "=x11-terms/rustty-9999"
```

If you prefer a standalone overlay, copy only `x11-terms/` into an empty
repository directory and point `location` at that directory instead.

The release ebuild vendors every crate listed in `Cargo.lock` through
`cargo.eclass`, so once Portage has fetched the sources the build is offline
and reproducible. The live ebuild fetches and vendors crates during
`src_unpack`.
