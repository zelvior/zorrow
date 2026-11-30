class Zorrow < Formula
  desc "AI-native headless browser runtime for agent automation"
  homepage "https://github.com/zelvior/zorrow"
  license "GPL-3.0-or-later"

  on_linux do
    if Hardware::CPU.intel?
      url "https://github.com/zelvior/zorrow/releases/download/v#{version}/zorrow-#{version}-x86_64-unknown-linux-musl.tar.gz"
      sha256 "REPLACE_X86_64_SHA256"
    elsif Hardware::CPU.arm? && Hardware::CPU.is_64_bit?
      url "https://github.com/zelvior/zorrow/releases/download/v#{version}/zorrow-#{version}-aarch64-unknown-linux-musl.tar.gz"
      sha256 "REPLACE_AARCH64_SHA256"
    end
  end

  on_macos do
    if Hardware::CPU.intel?
      url "https://github.com/zelvior/zorrow/releases/download/v#{version}/zorrow-#{version}-x86_64-apple-darwin.tar.gz"
      sha256 "REPLACE_MACOS_X86_64_SHA256"
    elsif Hardware::CPU.arm? && Hardware::CPU.is_64_bit?
      url "https://github.com/zelvior/zorrow/releases/download/v#{version}/zorrow-#{version}-aarch64-apple-darwin.tar.gz"
      sha256 "REPLACE_MACOS_AARCH64_SHA256"
    end
  end

  def install
    bin.install "zorrow"
  end

  test do
    system "#{bin}/zorrow", "--version"
  end
end