class Paperproof < Formula
  desc "Deterministic, offline verifier for agent work reports and evidence bundles"
  homepage "https://david-engelmann.github.io/paperproof/"
  version "0.2.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/paperproof/releases/download/v0.2.0/paperproof-v0.2.0-aarch64-apple-darwin.tar.gz"
      sha256 "bf74e366890cb5afd93d94684f55318db817ee59d54ce01b789e50984b3c49e2"
    else
      url "https://github.com/david-engelmann/paperproof/releases/download/v0.2.0/paperproof-v0.2.0-x86_64-apple-darwin.tar.gz"
      sha256 "82a4f99d025e78e24f6f5a112c4ff118a3a23ba3be8830bd2a4f88c55a616051"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/david-engelmann/paperproof/releases/download/v0.2.0/paperproof-v0.2.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "614f9406a4ef2165a96e69403b930aa4d6d912baf76141e73e77e6db003684ca"
    else
      url "https://github.com/david-engelmann/paperproof/releases/download/v0.2.0/paperproof-v0.2.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "d21de0a393742e29b2c412fd0e4e8beb571bbaffb55aad6911779708085af85e"
    end
  end

  def install
    bin.install "paperproof"
  end

  test do
    assert_match "paperproof #{version}", shell_output("#{bin}/paperproof --version")
  end
end
