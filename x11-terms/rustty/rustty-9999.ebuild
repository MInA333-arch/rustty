# Copyright 2026 MInA333-arch
# Distributed under the terms of the MIT License.

EAPI=8

RUST_MIN_VER="1.80"

EGIT_REPO_URI="https://github.com/MInA333-arch/rustty.git"

inherit cargo git-r3

DESCRIPTION="A small, GPU-accelerated terminal emulator inspired by Ghostty"
HOMEPAGE="https://github.com/MInA333-arch/rustty"
LICENSE="MIT"
SLOT="0"
KEYWORDS="~amd64 ~arm64"
QA_FLAGS_IGNORED="usr/bin/${PN}"

src_unpack() {
	git-r3_src_unpack
	cargo_live_src_unpack
}

src_install() {
	cargo_src_install

	insinto /usr/share/applications
	doins assets/rustty.desktop
	insinto /usr/share/icons/hicolor/scalable/apps
	doins assets/rustty.svg

	insinto "/usr/share/doc/${PF}"
	doins -r docs/.
	doins README.md README.ru.md README.uk.md
	doins config.example.toml config.ghostty.toml
}
