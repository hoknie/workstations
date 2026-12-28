class Workstations < Formula
  desc "Manage local processes and Docker Compose services in dependency order"
  homepage "https://github.com/hoknie/workstations"
  version "@VERSION@"

  on_macos do
    url "https://github.com/hoknie/workstations/releases/download/v@VERSION@/workstation-@VERSION@-macos-arm64.tar.gz"
    sha256 "@MACOS_ARM64@"

    depends_on arch: :arm64
  end

  on_linux do
    on_arm do
      url "https://github.com/hoknie/workstations/releases/download/v@VERSION@/workstation-@VERSION@-linux-arm64.tar.gz"
      sha256 "@LINUX_ARM64@"
    end
    on_intel do
      url "https://github.com/hoknie/workstations/releases/download/v@VERSION@/workstation-@VERSION@-linux-amd64.tar.gz"
      sha256 "@LINUX_AMD64@"
    end
  end

  def install
    bin.install "ws"
  end

  test do
    assert_equal "ws #{version}", shell_output("#{bin}/ws --version").strip
  end
end
