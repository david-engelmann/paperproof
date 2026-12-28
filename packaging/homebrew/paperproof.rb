class Paperproof < Formula
  desc "Deterministic, offline verifier for agent work reports and evidence bundles"
  homepage "https://david-engelmann.github.io/paperproof/"
  version "0.3.0"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/david-engelmann/paperproof/releases/download/v0.3.0/paperproof-v0.3.0-aarch64-apple-darwin.tar.gz"
      sha256 "a3d3ca80c4afe237ba01da3fa419997f9c55f04dcd2c60e8de3d1b14406d0fea"
    end
    on_intel do
      url "https://github.com/david-engelmann/paperproof/releases/download/v0.3.0/paperproof-v0.3.0-x86_64-apple-darwin.tar.gz"
      sha256 "17b4155ba599119274a71f93d3af814d7e5a9d75c127e2abdb415fd2361472a9"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/david-engelmann/paperproof/releases/download/v0.3.0/paperproof-v0.3.0-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "cd6853628a1f3d59fb9d25b5e4c23d654db3de301bff8a16abc7d9af2ba57942"
    end
    on_intel do
      url "https://github.com/david-engelmann/paperproof/releases/download/v0.3.0/paperproof-v0.3.0-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "8ae342498116e5614c0e7bcd73434c3591777c532cb84deea730725b00fd7c9f"
    end
  end

  def install
    bin.install "paperproof"
  end

  test do
    assert_match "paperproof #{version}", shell_output("#{bin}/paperproof --version")
  end
end
