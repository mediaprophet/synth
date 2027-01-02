# Install Webizen AI Synth

Tagged, CNSA 2.0 hybrid post-quantum signed builds live at <https://github.com/mediaprophet/synth/releases>.

Prefer the signed installer for first install:

- **Windows (`x86_64`):** `WebizenAI-Synth-Setup-windows-x86_64.exe` (Start Menu + desktop shortcut, user-local, no admin required)
- **macOS Apple Silicon (`aarch64`):** `WebizenAI-Synth-macos-aarch64.dmg` (`Webizen AI Synth.app`)
- **Debian Bookworm / Ubuntu Linux (`amd64` & `arm64`, `glibc <= 2.36`, pure `aether-native`, zero WebKit2GTK):** `webizen-ai-synth_*_amd64.deb` and `webizen-ai-synth_*_arm64.deb`

Portable CLI binaries remain in the same release (`synth-windows-x86_64.exe`, `synth-macos-aarch64`, `synth-linux-x86_64`, `synth-linux-aarch64`) with `.sig` and `.sha256` sidecars.

## First install

Run the installer for your OS. On Windows the shortcut launches `synth operator`. On macOS open `Webizen AI Synth.app`. On Debian/Ubuntu (`amd64` or `arm64`):

```bash
sudo dpkg -i webizen-ai-synth_0.0.41.38_amd64.deb
synth operator
```

The operator workbench is `http://127.0.0.1:8787/operator`. `synth serve` launches the Studio HTTP workbench.

## Verify and apply a later portable binary

The operator workbench and tray have an **Upgrade** button. It downloads the latest signed portable binary from GitHub Releases, verifies the QualiaDB `QECP-87` (`Ed25519 + ML-DSA-87`) hybrid post-quantum signature bundle, and writes `synth.new.exe` (or the platform equivalent) next to the running process. The live `synth.exe` is never overwritten.

```text
synth update check
synth update upgrade
synth update verify --artifact synth-windows-x86_64.exe
synth update apply --artifact synth-windows-x86_64.exe
```

Apply / Upgrade copy to a sibling path and never overwrite a locked `synth.exe` (such as a live MCP stdio child). Exit Webizen AI Synth, replace the locked executable with the `.new` file (or run the signed installer), then point MCP at the updated sidecar and `/mcps` reload.

Installers (Windows NSIS, macOS `.dmg`, Debian `.deb`) and both updaters (`synth update upgrade` and `scripts/agent-update-synth.py`) automatically keep `synth`, `synth-mcp`, and `synth-audit` in sync (`synth-audit` dispatches via multicall `argv[0]`) and prune stale unlocked `.prev*` / `.new*` updater leftovers and `updates/` cache files. `synth --version` reports SHA-256 drift for both `synth-mcp` and `synth-audit`.

Signatures use QualiaDB `QECP-87` (`Ed25519 + ML-DSA-87`, `7,321`-byte `QECP\x01\x87` wire bundle) over the SHA-256 of the artifact under domain-separation context `synth.release.sha256.v1`. The Ed25519 public key (`.synth/update-public.hex`) and 32-byte QECP hybrid fingerprint (`.synth/update-qecp-fingerprint.hex`) are compiled into the binary; the private seed resides solely in GitHub Actions secret `SYNTH_UPDATE_SEED` or local gitignored `.synth/update-seed.hex`.
