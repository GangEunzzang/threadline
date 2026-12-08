# Homebrew cask for Threadline. Copy into a tap (e.g. GangEunzzang/homebrew-tap as Casks/threadline.rb)
# after a release, and fill in the version and sha256 of each DMG from the release page.
cask "threadline" do
  arch arm: "aarch64", intel: "x64"

  version "0.1.0"
  sha256 arm:   "REPLACE_WITH_SHA256_OF_THE_AARCH64_DMG",
         intel: "REPLACE_WITH_SHA256_OF_THE_X64_DMG"

  url "https://github.com/GangEunzzang/threadline/releases/download/v#{version}/Threadline_#{version}_#{arch}.dmg"
  name "Threadline"
  desc "Trace each feature from spec to shipped code with AI coding agents"
  homepage "https://github.com/GangEunzzang/threadline"

  depends_on macos: ">= :monterey"

  app "Threadline.app"

  zap trash: [
    "~/Library/Application Support/dev.threadline",
    "~/Library/Application Support/dev.threadline.app",
  ]
end
