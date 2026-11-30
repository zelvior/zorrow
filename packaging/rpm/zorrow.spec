Name:           zorrow
Version:        0.1.0
Release:        1%{?dist}
Summary:        AI-native headless browser runtime for agent automation

License:        GPL-3.0-or-later
URL:            https://github.com/zelvior/zorrow
Source0:        https://github.com/zelvior/zorrow/releases/download/v%{version}/zorrow-%{version}-x86_64-unknown-linux-musl.tar.gz

BuildRequires:  cargo, rust
Requires:       glibc >= 2.17

%description
Zorrow fetches pages, parses HTML5, and emits compact, byte-budgeted,
machine-readable observations that AI agents consume over MCP, JSON-RPC,
the CLI, or the Python/TypeScript SDKs.

%prep
%autosetup -n zorrow-%{version}

%build
cargo build --release --bin zorrow --target x86_64-unknown-linux-musl

%install
mkdir -p %{buildroot}/usr/bin
install -m 755 target/x86_64-unknown-linux-musl/release/zorrow %{buildroot}/usr/bin/zorrow

%files
/usr/bin/zorrow

%changelog
* Thu Nov 30 2026 Zorrow Team <team@zorrow.dev> - 0.1.0-1
- Initial package