# SwitchDeck

Save several accounts and switch between them in one click. Works with the Riot Client on macOS and Windows.

> SwitchDeck is an independent project. It is not made, endorsed or supported by Riot Games. Game names are trademarks of their owners.

## What it does
- One click: signs out, signs in to the account you pick, and starts its game.
- Comes to the front when you sign out of the Riot Client.
- LoL, TFT and Valorant ranks, ban warnings, and a League rank decay countdown.
- Passwords are kept in macOS Keychain or Windows Credential Manager, never in a file.
- Optional PIN lock.

## Install
Download the installer for your system from this repository's **Releases** page.

**macOS** (`.dmg`): drag SwitchDeck to Applications. The app is not notarized by Apple, so the first time macOS blocks it: open **System Settings → Privacy & Security** and press **Open Anyway**. When asked about your keychain, enter your Mac password and choose **Always Allow**.

**Windows** (`-setup.exe` or `.msi`): if SmartScreen appears, press **More info → Run anyway**. Windows support is new and has had little testing.

You need the Riot Client installed.

## First use
1. Press **+ Add account** and enter a name, Riot username, password and main game.
2. Select the account and press **Play**. The Riot Client restarts and signs in.
3. If Riot asks for a captcha or 2FA code, finish it in the Riot window.

The Riot ID and region fill in after the first sign-in. For Valorant ranks, add your own free key from [api.henrikdev.xyz](https://api.henrikdev.xyz) in **Settings**.

## Ranks, bans and decay
| What | Source | When it updates |
|---|---|---|
| LoL rank | OP.GG's public MCP server | On launch, every 30 minutes, or with Refresh |
| TFT rank | OP.GG's public profile page | Same |
| Valorant rank | HenrikDev API with your key | Same |
| Bans | Your Riot Client | While the account is signed in |
| LoL decay (Diamond+) | Your League client | While League is open on that account |

The decay countdown is an estimate between readings. TFT and Valorant decay are not tracked.

## Privacy and risks
- No server of our own. Rank lookups send the Riot ID and region to op.gg and api.henrikdev.xyz. Passwords and usernames are never sent there.
- Anonymous usage stats: when you install SwitchDeck and each time it starts, it sends an event to [Aptabase](https://aptabase.com) (privacy-first analytics, EU-hosted). The event holds only the OS and its version, the app version, the language setting and a random ID that changes every session. Aptabase does not store IP addresses. Usernames, passwords, Riot IDs, regions, ranks and your accounts are never sent. Turn it off in **Settings → Send anonymous usage stats**.
- To sign in, the app opens the Riot Client's login page with a debugging connection on `127.0.0.1` and fills the form. While it is open, another program on your computer could connect to it. It is closed after success, error, Cancel or Quit.
- Riot does not support third-party sign-in tools, and sharing accounts may break its Terms of Service. Use at your own risk.
- A Riot update can break sign-in. Captcha and 2FA are never automated.

## Code signing policy
Windows installers are built by GitHub Actions from the public source in this repository and are not built or signed on anyone's personal computer. Only releases built from a version tag by the workflow in `.github/workflows/release.yml` are submitted for signing.

- Free code signing is provided by [SignPath.io](https://signpath.io), with a certificate from the [SignPath Foundation](https://signpath.org).
- Author, reviewer and approver: the repository owner, [mH8am](https://github.com/mH8am).
- Privacy: SwitchDeck sends only anonymous, opt-out usage stats (install and app start). See *Privacy and risks* above for every network request it makes.

## Build from source
Requires [Node.js](https://nodejs.org) 20+ and [Rust](https://rustup.rs). On Windows also install the Microsoft C++ Build Tools.
```bash
npm install
npm run tauri dev
```
Installer: `npm run tauri build` (output in `src-tauri/target/release/bundle`).

Tests: `cd src-tauri && cargo test`. Tests marked `ignored` talk to a real Riot Client or real rank services.

## Publish a release
Push a version tag. GitHub Actions tests and builds macOS and Windows installers into a draft release for you to review and publish.
```bash
git tag v0.1.0 && git push origin v0.1.0
```
Keep the version in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml` in step with the tag.

## License
[MIT](LICENSE). The sign-in approach is adapted from another MIT project: see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
