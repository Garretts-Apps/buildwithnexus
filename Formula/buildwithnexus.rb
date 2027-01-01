class Buildwithnexus < Formula
  desc "Agentic AI coding CLI"
  homepage "https://buildwithnexus.dev"
  version "0.24.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Garretts-Apps/buildwithnexus/releases/download/v0.24.0/buildwithnexus-aarch64-apple-darwin"
      sha256 "d2f7aaa77d0345af1fa2ad2217803fc2c5af2b0ea21b55ceb17d35b5a9b56f5e"
    end
    on_intel do
      url "https://github.com/Garretts-Apps/buildwithnexus/releases/download/v0.24.0/buildwithnexus-x86_64-apple-darwin"
      sha256 "e295c0b1bec569efb0605be19d301f13ff434f046be4ba0cae3630378536057b"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/Garretts-Apps/buildwithnexus/releases/download/v0.24.0/buildwithnexus-aarch64-unknown-linux-gnu"
      sha256 "26fd58db963556c717751d265f954ae3fb4db1fe813f0349d35e4c2415388d89"
    end
    on_intel do
      url "https://github.com/Garretts-Apps/buildwithnexus/releases/download/v0.24.0/buildwithnexus-x86_64-unknown-linux-gnu"
      sha256 "d873960dd2d253ceda0a4d8e3113786390afa39ee34dd439bf7ea39cfb9273fc"
    end
  end

  def install
    if OS.mac?
      src = Hardware::CPU.arm? ? "buildwithnexus-aarch64-apple-darwin" : "buildwithnexus-x86_64-apple-darwin"
    else
      src = Hardware::CPU.arm? ? "buildwithnexus-aarch64-unknown-linux-gnu" : "buildwithnexus-x86_64-unknown-linux-gnu"
    end
    bin.install src => "bwn"
    chmod 0755, bin/"bwn"
    bin.install_symlink "bwn" => "buildwithnexus"
  end

  test do
    assert_match "buildwithnexus #{version}", shell_output("#{bin}/bwn version")
  end
end
