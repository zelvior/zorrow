class Zorrow < Formula
  desc "AI-native headless browser runtime for agent automation"
  homepage "https://github.com/zelvior/zorrow"
  url "https://github.com/zelvior/zorrow/releases/download/v#{version}/zorrow-#{version}-x86_64-linux-gnu.tar.gz"
  sha256 "REPLACE_WITH_ACTUAL_SHA256"
  license "GPL-3.0-or-later"

  def install
    bin.install "zorrow"
  end

  test do
    system "#{bin}/zorrow", "--version"
  end
end