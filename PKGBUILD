# Maintainer: arcat0v0 <https://github.com/arcat0v0>
pkgname=banagreet-git
pkgver=r1.0000000
pkgrel=1
pkgdesc="GTK4 + Libadwaita greetd greeter inspired by macOS Sonoma's login screen"
arch=('x86_64')
url="https://github.com/arcat0v0/BanaGreet"
license=('MIT')
depends=('gtk4' 'libadwaita' 'greetd' 'sway')
makedepends=('rust' 'git')
optdepends=('accountsservice: user avatar and display name support')
provides=('banagreet')
conflicts=('banagreet')
source=("$pkgname::git+https://github.com/arcat0v0/BanaGreet.git")
sha256sums=('SKIP')

pkgver() {
	cd "$pkgname"
	printf "r%s.%s" "$(git rev-list --count HEAD)" "$(git rev-parse --short HEAD)"
}

prepare() {
	cd "$pkgname"
	export RUSTUP_TOOLCHAIN=stable
	cargo fetch --locked --target "$(rustc -vV | sed -n 's/host: //p')"
}

build() {
	cd "$pkgname"
	export RUSTUP_TOOLCHAIN=stable
	export CARGO_TARGET_DIR=target
	cargo build --frozen --release
}

package() {
	cd "$pkgname"

	# Binary
	install -Dm755 "target/release/banagreet" "$pkgdir/usr/bin/banagreet"

	# Example sway config for greetd
	install -Dm644 "contrib/sway-config" \
		"$pkgdir/usr/share/doc/$pkgname/sway-config.example"

	# License and docs
	install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
	install -Dm644 README.md "$pkgdir/usr/share/doc/$pkgname/README.md"
}
