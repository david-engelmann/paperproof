class Paperproof < Formula
  desc "Deterministic, offline verifier for agent work reports and evidence bundles"
  homepage "https://david-engelmann.github.io/paperproof/"
  version "0.2.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/paperproof/releases/download/v0.2.0/paperproof-v0.2.0-aarch64-apple-darwin.tar.gz"
      sha256 "PENDING_RELEASE_SHA256"
    else
      url "https://github.com/david-engelmann/paperproof/releases/download/v0.2.0/paperproof-v0.2.0-x86_64-apple-darwin.tar.gz"
      sha256 "PENDING_RELEASE_SHA256"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/paperproof/releases/download/v0.2.0/paperproof-v0.2.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "PENDING_RELEASE_SHA256"
    else
      url "https://github.com/david-engelmann/paperproof/releases/download/v0.2.0/paperproof-v0.2.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "PENDING_RELEASE_SHA256"
    end
  end

  def install
    bin.install "paperproof"
  end

  test do
    assert_match "paperproof #{version}", shell_output("#{bin}/paperproof --version")
  end
end
