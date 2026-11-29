class Buildwithnexus < Formula
  desc "Agentic AI coding CLI"
  homepage "https://buildwithnexus.dev"
  version "0.22.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Garretts-Apps/buildwithnexus/releases/download/v0.22.0/buildwithnexus-aarch64-apple-darwin"
      sha256 "ba749463abaaf4bdcb53c9a7fc2a705a77b6e87ced6d6cc16231d9681a3be5e6"
    end
    on_intel do
      url "https://github.com/Garretts-Apps/buildwithnexus/releases/download/v0.22.0/buildwithnexus-x86_64-apple-darwin"
      sha256 "0916145b925bc7eb572f02811d6b7a1f02e30965da5b0c54831a4ac4cb87690f"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/Garretts-Apps/buildwithnexus/releases/download/v0.22.0/buildwithnexus-aarch64-unknown-linux-gnu"
      sha256 "2ce4c2427e6d61f716bdcd32cf6a25d5afc9c336bea9a5f1408717650c2783fa"
    end
    on_intel do
      url "https://github.com/Garretts-Apps/buildwithnexus/releases/download/v0.22.0/buildwithnexus-x86_64-unknown-linux-gnu"
      sha256 "d1b37e15045c445e5171d3bd0b0c89f52cb9533438a05ddf74d86b370cfa15db"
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
