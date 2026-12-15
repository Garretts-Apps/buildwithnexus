class Buildwithnexus < Formula
  desc "Agentic AI coding CLI"
  homepage "https://buildwithnexus.dev"
  version "0.23.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/Garretts-Apps/buildwithnexus/releases/download/v0.23.0/buildwithnexus-aarch64-apple-darwin"
      sha256 "630277f55ca19f85be6b993048cb8f083503d4276159eec07123821776907f9f"
    end
    on_intel do
      url "https://github.com/Garretts-Apps/buildwithnexus/releases/download/v0.23.0/buildwithnexus-x86_64-apple-darwin"
      sha256 "4790817b448dea64be22373c0008613c59afe2fdc67b6d8be609e9f53892b41e"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/Garretts-Apps/buildwithnexus/releases/download/v0.23.0/buildwithnexus-aarch64-unknown-linux-gnu"
      sha256 "2092cc79219b2ba6a1d986fdd5e041428c14a3b36f37839b0fbf8c624e3c9e6b"
    end
    on_intel do
      url "https://github.com/Garretts-Apps/buildwithnexus/releases/download/v0.23.0/buildwithnexus-x86_64-unknown-linux-gnu"
      sha256 "600376f7859530841fca718177b2ca1c7c35a2bb42220941c4f8da353445990e"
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
